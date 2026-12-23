/* css-contain-2 §4's content-visibility and css-sizing-4 §5.1.1's last remembered size. See display_lock.h. */
#include <stdbool.h>

#include "check.h"
#include "core/agent_state.h"
#include "core/css/css_cascade_pass.h"
#include "core/css/css_computed_value.h"
#include "core/css/top_layer.h"
#include "core/display_lock/content_visibility_auto_state_change_event.h"
#include "core/display_lock/display_lock.h"
#include "core/dom/document.h"
#include "core/dom/element_table.h"
#include "core/dom/element_view.h"
#include "core/dom/flat_tree.h"
#include "core/dom/node.h"
#include "core/dom/selection.h"
#include "core/events/event_target.h"
#include "core/html/focus.h"
#include "core/intersection_observer/intersection_observer.h"
#include "core/layout/containment.h"
#include "core/layout/layout_job.h"
#include "core/layout/used_value.h"
#include "core/timing/task_source.h"
#include "core/timing/thread_work.h"
#include "quickjs-step.h"

/* What is kept on an element, one integer on its internal slot `displayLock`. */
enum {
    DL_LISTED     = 1 << 0,   /* it is in its Document's list */
    DL_AUTO       = 1 << 1,   /* its computed value is `auto`, as the last style change event found */
    DL_REMEMBERS  = 1 << 2,   /* a contain-intrinsic-* of it holds `auto`, by the same */
    DL_DETERMINED = 1 << 3,   /* its proximity to the viewport is determined */
    DL_INITIAL    = 1 << 4,   /* the determination under way is its first */
    DL_WANTED     = 1 << 5,   /* it is relevant to the user, as the last determination found */
    DL_RELEVANT   = 1 << 6,   /* the currently relevant to the user flag */
    DL_SKIPS      = 1 << 7,   /* it skips its contents, as the last style change event found */
    DL_QUEUED     = 1 << 8,   /* its event's task is queued */
    DL_NOTIFIED   = 1 << 9,   /* an event was fired, `skipped` as below */
    DL_NOTIFIED_SKIPS = 1 << 10,
};

/* The user agent's margin around the viewport, of its extents: Chrome 159.0.8154.112's, measured (an element 1.5 viewports past
   the edge is not near, one a pixel closer is), where css-contain-2 suggests half of one. */
#define DL_VIEWPORT_MARGIN 1.5

static JSAtom g_atom_lock = JS_ATOM_NULL, g_atom_list = JS_ATOM_NULL;   /* an element's bits; a Document's list */
static JSAtom g_atom_remembered[2] = { JS_ATOM_NULL, JS_ATOM_NULL };   /* the remembered width and height */
static int g_task_stepid = -1;

/* ---- what is kept ------------------------------------------------------------------------------------------------ */

static JSValue dl_slot(const lxb_dom_node_t *n, JSAtom slot)
{
    const JSValueConst slots = node_internal_slots_peek(n);
    JSValue v;

    if (!JS_IsObject(slots) || JS_GetOwnSlot(document_realm_of(n), &v, slots, slot) <= 0) return JS_UNDEFINED;
    return v;
}

static void dl_slot_set(lxb_dom_node_t *n, JSAtom slot, JSValue v)
{
    JSContext *ctx = document_realm_of(n);

    CHECK(JS_DefinePropertyValue(ctx, node_internal_slots(n), slot, v, JS_PROP_C_W_E) >= 0, "a display lock could not be kept");
}

static int dl_bits(const lxb_dom_element_t *el)
{
    const JSValue v = dl_slot(lxb_dom_interface_node(el), g_atom_lock);

    DCHECK(JS_IsUndefined(v) || JS_VALUE_GET_TAG(v) == JS_TAG_INT, "an element's display lock is no integer");
    return JS_IsUndefined(v) ? 0 : JS_VALUE_GET_INT(v);
}

static void dl_bits_set(lxb_dom_element_t *el, int bits)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(el);

    if (bits != dl_bits(el)) dl_slot_set(n, g_atom_lock, JS_NewInt32(document_realm_of(n), bits));
}

/* The Document's list, an Array of element wrappers, or undefined. OWNED. */
static JSValue dl_list(JSContext *docctx, uint32_t *n)
{
    const JSValue list = dl_slot(lxb_dom_interface_node(document_associated(docctx)), g_atom_list);

    *n = 0;
    if (!JS_IsUndefined(list)) {
        JSValue len = JS_GetPropertyStr(docctx, list, "length");

        JS_ToUint32(docctx, n, len);
        JS_FreeValue(docctx, len);
    }
    return list;
}

static lxb_dom_element_t *dl_at(JSContext *docctx, JSValueConst list, uint32_t i)
{
    JSValue w = JS_GetPropertyUint32(docctx, list, i);
    lxb_dom_node_t *n = node_of(w);

    DCHECK(n != NULL && n->type == LXB_DOM_NODE_TYPE_ELEMENT, "a Document's display locks hold something that is no element");
    JS_FreeValue(docctx, w);   /* the list holds it */
    return lxb_dom_interface_element(n);
}

static void dl_list_put(JSContext *docctx, JSValueConst list, uint32_t i, lxb_dom_element_t *el)
{
    CHECK(JS_DefinePropertyValueUint32(docctx, list, i, node_wrap(docctx, lxb_dom_interface_node(el)), JS_PROP_C_W_E) >= 0,
          "a Document's display locks could not be written");
}

static void dl_list_add(lxb_dom_element_t *el)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(el);
    JSContext *docctx = document_realm_of(n);
    uint32_t len;
    JSValue list = dl_list(docctx, &len);

    if (JS_IsUndefined(list)) {
        list = JS_NewArray(docctx);
        CHECK(!JS_IsException(list), "a Document's display locks could not be allocated");
        dl_slot_set(lxb_dom_interface_node(n->owner_document), g_atom_list, JS_DupValue(docctx, list));
    }
    dl_list_put(docctx, list, len, el);
    JS_FreeValue(docctx, list);
}

/* ---- what a reader asks ------------------------------------------------------------------------------------------- */

bool display_lock_contains(lxb_dom_element_t *el)
{
    return !css_computed_keyword_is(el, "content-visibility", CSS_KEYWORD_VISIBLE) && containment_lock_applies(el);
}

static bool dl_skips_by(lxb_dom_element_t *el, CssKeyword value)
{
    if (value == CSS_KEYWORD_VISIBLE || !containment_lock_applies(el)) return false;
    return value == CSS_KEYWORD_HIDDEN || !(dl_bits(el) & DL_RELEVANT);
}

bool display_lock_skips(lxb_dom_element_t *el) { return dl_skips_by(el, css_computed_keyword(el, "content-visibility")); }

lxb_dom_element_t *display_lock_over(const lxb_dom_node_t *n, bool hidden)
{
    lxb_dom_node_t *p;

    for (p = flat_tree_parent(n); p != NULL; p = flat_tree_parent(p)) {
        CssKeyword value;

        if (p->type != LXB_DOM_NODE_TYPE_ELEMENT) continue;
        value = css_computed_keyword(lxb_dom_interface_element(p), "content-visibility");
        if ((!hidden || value == CSS_KEYWORD_HIDDEN) && dl_skips_by(lxb_dom_interface_element(p), value))
            return lxb_dom_interface_element(p);
    }
    return NULL;
}

/* Named residual. Not covered: a remembered size is its number, without the facts of the environment it derives from. Next diff
   builds: the size kept as core/frame/viewport.h mints a length for a page. Absence shows as: a page's comparison of a skipping
   element's height, remembered from a viewport's, taking one arm. */
bool display_lock_intrinsic_size(lxb_dom_element_t *el, bool vertical, CssPx *out)
{
    const CssContainIntrinsic v = css_computed_contain_intrinsic(el, vertical);

    if (v.remembers && display_lock_skips(el)) {
        const lxb_dom_node_t *n = lxb_dom_interface_node(el);
        JSValue kept = dl_slot(n, g_atom_remembered[vertical]);
        double px;

        if (!JS_IsUndefined(kept)) {
            JS_ToFloat64(document_realm_of(n), &px, kept);
            JS_FreeValue(document_realm_of(n), kept);
            *out = css_px(px);
            return true;
        }
    }
    *out = v.size;
    return !v.none;
}

/* ---- §4.4's event --------------------------------------------------------------------------------------------------- */

typedef struct {
    JSStepHdr   hdr;
    uint8_t     fphase;
    JSValue     ev;       /* owned */
    EventFireCb cb;
} LockEventTask;

#define LOCK_EVENT_STAGES(X) \
    X(LE_ENTER, "css-contain-2 §4.4 Detecting content-visibility: auto state changes (what the element was last told)") \
    X(LE_FIRE,  "css-contain-2 §4.4 (fire contentvisibilityautostatechange at the element)")
enum { LOCK_EVENT_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const LOCK_EVENT_STEPS[] = { LOCK_EVENT_STAGES(JS_STEP_STAGE_LABEL) NULL };

/* Argument: the element. */
static int lock_event_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    LockEventTask *s = st;
    JSValueConst element = step_arg(&s->hdr, 0);

    if (s->hdr.stage == LE_ENTER) {
        lxb_dom_element_t *el = lxb_dom_interface_element(node_of(element));
        const bool connected = node_is_connected(lxb_dom_interface_node(el));
        int bits = dl_bits(el) & ~DL_QUEUED, k;
        const bool skips = (bits & DL_SKIPS) != 0;

        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        s->ev = JS_UNDEFINED;
        STEP_CB_FOREACH(s->cb, k) s->cb[k] = JS_UNDEFINED;
        /* As Blink's DispatchStateChangeEventIfNeeded: what is reported is what holds now, once, and an element that left its
           document is told again when it comes back. */
        if (!connected) bits &= ~DL_NOTIFIED;
        if (!(bits & DL_AUTO) || !connected || ((bits & DL_NOTIFIED) && skips == ((bits & DL_NOTIFIED_SKIPS) != 0))) {
            dl_bits_set(el, bits);
            return JS_STEP_DONE;
        }
        dl_bits_set(el, (bits & ~DL_NOTIFIED_SKIPS) | DL_NOTIFIED | (skips ? DL_NOTIFIED_SKIPS : 0));
        s->ev = content_visibility_auto_state_change_event_new(ctx, skips);
        STEP_GOTO(s->hdr.stage, LE_FIRE, &s->fphase, NULL);
    }
    return event_target_fire_run(ctx, &s->fphase, STEP_CB(s->cb), element, s->ev, JS_UNDEFINED, cb_result, NULL, out_cb, out_argc);
}

static void lock_event_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    LockEventTask *s = st;
    int k;

    v->val(ctx, &s->ev);
    STEP_CB_FOREACH(s->cb, k) v->val(ctx, &s->cb[k]);
}

static const JSTrampStepDef lock_event_def = {
    sizeof(LockEventTask), lock_event_step, NULL, 0, .visit = lock_event_visit,
    .algorithm = "css-contain-2 §4.4 the contentvisibilityautostatechange event task",
    .steps = LOCK_EVENT_STEPS,
    .host_steps = 1   /* only a queued task's callee */
};

static void dl_event_queue(lxb_dom_element_t *el)
{
    JSContext *ctx = document_realm_of(lxb_dom_interface_node(el));
    JSValue fn = JS_NewCFunction2(ctx, NULL, "contentVisibilityAutoStateChangeTask", 1, JS_CFUNC_step, g_task_stepid);
    JSValue w = node_wrap(ctx, lxb_dom_interface_node(el));

    CHECK(!JS_IsException(fn), "a contentvisibilityautostatechange task could not be allocated");
    JS_EnqueueCallTask(ctx, fn, 1, (JSValueConst *)&w, TASK_SOURCE_DOM_MANIPULATION);
    JS_FreeValue(ctx, w);
    JS_FreeValue(ctx, fn);
}

/* ---- what writes it ------------------------------------------------------------------------------------------------- */

void display_lock_styled(lxb_dom_element_t *el)
{
    const CssKeyword value = css_computed_keyword(el, "content-visibility");
    const bool remembers = css_computed_contain_intrinsic(el, false).remembers || css_computed_contain_intrinsic(el, true).remembers;
    const int was = dl_bits(el);
    int bits = was;

    if (value != CSS_KEYWORD_AUTO && !remembers && was == 0) return;
    if (value == CSS_KEYWORD_AUTO) bits |= DL_AUTO;
    else bits &= DL_LISTED | DL_QUEUED | DL_NOTIFIED | DL_NOTIFIED_SKIPS;
    bits = remembers ? bits | DL_REMEMBERS : bits & ~DL_REMEMBERS;
    if ((bits & (DL_AUTO | DL_REMEMBERS)) && !(bits & DL_LISTED)) {
        dl_list_add(el);
        bits |= DL_LISTED;
    }
    if (bits & DL_AUTO) {
        const bool skips = display_lock_skips(el);

        bits = skips ? bits | DL_SKIPS : bits & ~DL_SKIPS;
        if (!(bits & DL_QUEUED) && (!(bits & DL_NOTIFIED) || skips != ((bits & DL_NOTIFIED_SKIPS) != 0))) {
            layout_job_told_page();
            dl_event_queue(el);
            bits |= DL_QUEUED;
        }
    }
    dl_bits_set(el, bits);
}

/* Each of `elements` skips its contents or shows them, otherwise than it did: their styles and boxes are asked anew. */
static void dl_flags_moved(lxb_dom_node_t *n, ElementTable *elements)
{
    if (elements->n != 0) css_cascade_element_reach_written(n, elements, CSS_REACH_LAYOUT);
    element_table_release(elements);
}

void display_lock_reveal(lxb_dom_node_t *n)
{
    lxb_dom_node_t *p;
    ElementTable moved = { 0 };

    for (p = n; p != NULL; p = flat_tree_parent(p)) {
        lxb_dom_element_t *el;
        int bits;

        if (p->type != LXB_DOM_NODE_TYPE_ELEMENT) continue;
        el = lxb_dom_interface_element(p);
        bits = dl_bits(el);
        if (!(bits & DL_AUTO) || (bits & DL_RELEVANT)) continue;
        dl_bits_set(el, bits | DL_RELEVANT | DL_WANTED);
        element_table_put(&moved, el);
    }
    dl_flags_moved(n, &moved);
}

/* ---- §4's update content relevancy for a document --------------------------------------------------------------------- */

/* Whether the flag of an element with these bits is not what its last determination found. */
static bool dl_flag_is_due(int bits)
{
    return (bits & DL_DETERMINED) && ((bits & DL_WANTED) != 0) != ((bits & DL_RELEVANT) != 0);
}

void display_lock_relevancy_apply(JSContext *docctx)
{
    uint32_t n, i;
    JSValue list = dl_list(docctx, &n);
    ElementTable moved = { 0 };

    for (i = 0; i < n; i++) {
        lxb_dom_element_t *el = dl_at(docctx, list, i);
        int bits = dl_bits(el);

        if (!dl_flag_is_due(bits)) continue;
        bits ^= DL_RELEVANT;
        /* One that was told is told before one whose style this frame gives it a flag at first, as in Blink. */
        if ((bits & DL_NOTIFIED) && !(bits & DL_QUEUED) && ((bits & DL_RELEVANT) == 0) != ((bits & DL_NOTIFIED_SKIPS) != 0)) {
            dl_event_queue(el);
            bits |= DL_QUEUED;
        }
        dl_bits_set(el, bits);
        element_table_put(&moved, el);
    }
    thread_work_charge(THREAD_WORK_DOM_WALK, n);
    JS_FreeValue(docctx, list);
    dl_flags_moved(lxb_dom_interface_node(document_associated(docctx)), &moved);
}

bool display_lock_pending(JSContext *docctx)
{
    uint32_t n, i;
    JSValue list = dl_list(docctx, &n);
    bool pending = false;

    for (i = 0; i < n && !pending; i++) pending = dl_flag_is_due(dl_bits(dl_at(docctx, list, i)));
    JS_FreeValue(docctx, list);
    return pending;
}

bool display_lock_any(JSContext *docctx)
{
    uint32_t n;

    JS_FreeValue(docctx, dl_list(docctx, &n));
    return n != 0;
}

/* What makes an element relevant wherever it is: "Either the element or its contents are" focused, selected or placed in the top
   layer. */
typedef struct {
    JSValue         focused;   /* the focused area's DOM anchor */
    JSValue         top;       /* the top layer, an Array */
    uint32_t        top_n;
    bool            selected;
    SelectionPoints at;
} DlAnchors;

static bool dl_any(JSContext *ctx, JSValueConst el, void *opaque)
{
    (void)ctx; (void)el; (void)opaque;
    return true;
}

static DlAnchors dl_anchors(JSContext *docctx)
{
    lxb_dom_node_t *doc = lxb_dom_interface_node(document_associated(docctx));
    JSValue w = node_wrap(docctx, doc), len;
    DlAnchors a = { .focused = focus_focused_area_dom_anchor(docctx), .top = top_layer_collect(docctx, w, dl_any, NULL) };

    len = JS_GetPropertyStr(docctx, a.top, "length");
    JS_ToUint32(docctx, &a.top_n, len);
    JS_FreeValue(docctx, len);
    JS_FreeValue(docctx, w);
    a.selected = selection_points(docctx, doc, &a.at);
    return a;
}

static bool dl_holds(const lxb_dom_node_t *el, const lxb_dom_node_t *n)
{
    return n != NULL && n->type != LXB_DOM_NODE_TYPE_DOCUMENT && (n == el || flat_tree_is_descendant(n, el));
}

/* Whether the boundary point (`node`, `offset`) comes before `el`, which does not hold it. */
static bool dl_point_before(const lxb_dom_node_t *node, uint32_t offset, const lxb_dom_node_t *el)
{
    const lxb_dom_node_t *child = el, *n;
    uint32_t index = 0;

    while (child != NULL && child->parent != node) child = flat_tree_covering_parent(child);
    if (child == NULL) return flat_tree_covering_precedes(node, el);
    for (n = child->prev; n != NULL; n = n->prev) index++;
    thread_work_charge(THREAD_WORK_DOM_WALK, index);
    return index >= offset;
}

static bool dl_anchored(JSContext *docctx, const DlAnchors *a, const lxb_dom_node_t *el)
{
    uint32_t i;

    if (dl_holds(el, node_of(a->focused))) return true;
    for (i = 0; i < a->top_n; i++) {
        JSValue w = JS_GetPropertyUint32(docctx, a->top, i);
        const bool holds = dl_holds(el, node_of(w));

        JS_FreeValue(docctx, w);
        if (holds) return true;
    }
    return a->selected && (dl_holds(el, a->at.start_node) || dl_holds(el, a->at.end_node) ||
                           (dl_point_before(a->at.start_node, a->at.start, el) && !dl_point_before(a->at.end_node, a->at.end, el)));
}

static void dl_forget(lxb_dom_node_t *n)
{
    int axis;

    if (!JS_IsObject(node_internal_slots_peek(n))) return;
    for (axis = 0; axis < 2; axis++) JS_DeleteProperty(document_realm_of(n), node_internal_slots(n), g_atom_remembered[axis], 0);
}

/* css-sizing-4 §5.1.1: an element with the `auto` keyword that "does not have size containment" has "the current inner dimensions
   of its principal box" recorded, and one without it has them removed. */
static bool dl_remember(lxb_dom_element_t *el, bool remembers)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(el);
    CssPx size[2];
    int axis;

    if (!remembers) {
        dl_forget(n);
        return true;
    }
    if (!element_view_has_box(n) || !containment_size_applies(el) || containment_size(el)) return true;
    if (!used_value_content_ask(el, false, &size[0]) || !used_value_content_ask(el, true, &size[1])) return false;
    for (axis = 0; axis < 2; axis++) {
        JSValue kept = dl_slot(n, g_atom_remembered[axis]);
        double was = -1;

        if (!JS_IsUndefined(kept)) JS_ToFloat64(document_realm_of(n), &was, kept);
        if (was != size[axis].px) dl_slot_set(n, g_atom_remembered[axis], JS_NewFloat64(document_realm_of(n), size[axis].px));
    }
    return true;
}

/* One listed element's determination; false is "not yet". */
static bool dl_determine(JSContext *docctx, const DlAnchors *a, lxb_dom_element_t *el, LayoutJobDrive *d)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(el);
    int bits = dl_bits(el);
    bool near = false;

    if (!node_is_connected(n)) return true;
    if (!element_view_box_tests_ask(n)) return false;
    if (bits & DL_AUTO) {
        /* What is in skipped contents never intersects the viewport (css-contain-2 §4.5, 1). */
        if (display_lock_over(n, false) == NULL && !intersection_observer_near_ask(docctx, el, DL_VIEWPORT_MARGIN, d, &near))
            return false;
        if (!(bits & DL_DETERMINED)) bits |= DL_DETERMINED | DL_INITIAL;
        bits = near || dl_anchored(docctx, a, n) ? bits | DL_WANTED : bits & ~DL_WANTED;
        if (dl_flag_is_due(bits)) layout_job_told_page();   /* its event is queued once the flag stands */
    }
    if (!dl_remember(el, (bits & DL_REMEMBERS) != 0)) return false;
    dl_bits_set(el, bits);
    return true;
}

/* The determination's one activation, a LayoutJobRun. */
static bool dl_determine_run(JSContext *docctx, void *arg, LayoutJobDrive *d)
{
    DisplayLockWalk *w = arg;
    uint32_t n;
    JSValue list = dl_list(docctx, &n);
    DlAnchors a = dl_anchors(docctx);
    bool done = true;

    while (done && w->at < n) {
        thread_work_charge(THREAD_WORK_DOM_WALK, 1);
        done = dl_determine(docctx, &a, dl_at(docctx, list, w->at), d);
        if (!done) break;
        w->at++;
        done = w->at == n || !layout_job_drive_spent(d);
    }
    JS_FreeValue(docctx, a.focused);
    JS_FreeValue(docctx, a.top);
    JS_FreeValue(docctx, list);
    return done;
}

/* The list as the determination leaves it: what is out of the Document, or has nothing to keep, is let go, and what is
   determined for the first time takes its flag. Whether one of those moved. */
static bool dl_settle(JSContext *docctx)
{
    lxb_dom_node_t *doc = lxb_dom_interface_node(document_associated(docctx));
    uint32_t n, i, kept = 0;
    JSValue list = dl_list(docctx, &n);
    ElementTable moved = { 0 };
    bool any;

    for (i = 0; i < n; i++) {
        lxb_dom_element_t *el = dl_at(docctx, list, i);
        lxb_dom_node_t *of = lxb_dom_interface_node(el);
        int bits = dl_bits(el);

        if (!node_is_connected(of) || lxb_dom_interface_node(of->owner_document) != doc || !(bits & (DL_AUTO | DL_REMEMBERS))) {
            dl_forget(of);
            dl_bits_set(el, bits & (DL_QUEUED | DL_NOTIFIED | DL_NOTIFIED_SKIPS));
            continue;
        }
        if ((bits & DL_INITIAL) && dl_flag_is_due(bits)) {
            bits ^= DL_RELEVANT;
            element_table_put(&moved, el);
        }
        dl_bits_set(el, bits & ~DL_INITIAL);
        if (kept != i) dl_list_put(docctx, list, kept, el);
        kept++;
    }
    if (kept != n) JS_SetPropertyStr(docctx, list, "length", JS_NewUint32(docctx, kept));
    JS_FreeValue(docctx, list);
    any = moved.n != 0;
    dl_flags_moved(doc, &moved);
    return any;
}

void display_lock_walk_visit(JSContext *ctx, DisplayLockWalk *w, JSStepVisit *v)
{
    v->tree(ctx, (void **)&w->job, NULL, 0, &layout_job_step_ops);
}

int display_lock_relevancy_run(JSContext *docctx, JSStepHdr *hdr, DisplayLockWalk *w, bool *changed)
{
    int rc;

    *changed = false;
    if (w->job == NULL) {
        uint32_t n;

        JS_FreeValue(docctx, dl_list(docctx, &n));
        if (n == 0) return 0;
        w->job = layout_job_take_for_picture();
        w->at = 0;
    }
    rc = layout_job_activate(docctx, hdr, w->job, dl_determine_run, w);
    if (rc) return rc;
    layout_job_release(w->job);
    w->job = NULL;
    *changed = dl_settle(docctx);
    return 0;
}

/* ---- the agent's half --------------------------------------------------------------------------------------------------- */

void display_lock_init(JSContext *ctx)
{
    DCHECK(g_task_stepid < 0, "display_lock_init ran twice in one agent");
    g_atom_lock = JS_NewAtom(ctx, "displayLock");
    g_atom_list = JS_NewAtom(ctx, "displayLocks");
    g_atom_remembered[0] = JS_NewAtom(ctx, "lastRememberedWidth");
    g_atom_remembered[1] = JS_NewAtom(ctx, "lastRememberedHeight");
    CHECK(g_atom_lock != JS_ATOM_NULL && g_atom_list != JS_ATOM_NULL && g_atom_remembered[0] != JS_ATOM_NULL &&
              g_atom_remembered[1] != JS_ATOM_NULL, "the names of a display lock's slots could not be interned");
    g_task_stepid = JS_RegisterStepDef(JS_GetRuntime(ctx), &lock_event_def);
    CHECK(g_task_stepid >= 0, "the contentvisibilityautostatechange task's machine could not be registered with this runtime");
    agent_state_atom("display_lock", &g_atom_lock, "the slot an element's display lock is kept in");
    agent_state_atom("display_lock", &g_atom_list, "the slot a Document's list of them is kept in");
    agent_state_atom("display_lock", &g_atom_remembered[0], "the slot a remembered width is kept in");
    agent_state_atom("display_lock", &g_atom_remembered[1], "the slot a remembered height is kept in");
    agent_state_id("display_lock", &g_task_stepid, "the contentvisibilityautostatechange task's machine");
    content_visibility_auto_state_change_event_init(ctx);
}

void display_lock_install(JSContext *ctx, JSValueConst global) { content_visibility_auto_state_change_event_install(ctx, global); }

void display_lock_free(JSRuntime *rt)
{
    content_visibility_auto_state_change_event_free(rt);
    JS_FreeAtomRT(rt, g_atom_lock);
    JS_FreeAtomRT(rt, g_atom_list);
    JS_FreeAtomRT(rt, g_atom_remembered[0]);
    JS_FreeAtomRT(rt, g_atom_remembered[1]);
    agent_state_undo("display_lock");
}
