/* HTML §7.4.6.4 "Scrolling to a fragment": see core/frame/fragment_scroll.h. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "quickjs.h"
#include "quickjs-step.h"
#include "core/agent_state.h"
#include "core/css/css_cascade_pass.h"
#include "core/dom/attr_list.h"
#include "core/dom/document.h"
#include "core/dom/element_view.h"
#include "core/dom/node.h"
#include "core/frame/fragment_scroll.h"
#include "core/frame/session_history.h"
#include "core/frame/viewport.h"
#include "core/html/focus.h"
#include "core/html/html_details.h"
#include "core/idl_args.h"
#include "core/layout/layout_job.h"
#include "core/timing/task_source.h"
#include "core/timing/thread_work.h"
#include "core/url/url.h"
#include "solver/concolic.h"

/* The document's target element, absent for null; and the scroll position the last scroll to it left, a string. */
#define SLOT_TARGET "targetElement"
#define SLOT_SCROLL "fragmentScroll"

/* Whether the scroll is asked by a navigation, by the end of the parse or by the end of the load. */
typedef enum { FS_NAVIGATED, FS_PARSED, FS_LOADED } FragmentAsk;

typedef enum { FS_PART_NONE, FS_PART_TOP, FS_PART_ELEMENT } FragmentPart;

static int g_door_id = -1;

static lxb_dom_node_t *fs_document(JSContext *ctx) { return node_of(document_object(ctx)); }

/* Both hold strings of UTF-8. */
static bool fs_attr_is(lxb_dom_node_t *n, const char *attr, const char *s, size_t len)
{
    const lxb_dom_attr_t *a = dom_attr_get_ns(lxb_dom_interface_element(n), NULL, attr);

    return a != NULL && a->value != NULL && a->value->length == len && memcmp(a->value->data, s, len) == 0;
}

/* "Find a potential indicated element". */
static lxb_dom_node_t *fs_find(JSContext *ctx, const char *s, size_t len)
{
    lxb_dom_node_t *doc = fs_document(ctx), *named = NULL, *n;
    uint32_t walked = 0;

    for (n = doc; n != NULL; n = node_next_in(n, doc)) {
        walked++;
        if (n->type != LXB_DOM_NODE_TYPE_ELEMENT) continue;
        if (fs_attr_is(n, "id", s, len)) break;
        if (named == NULL && n->ns == LXB_NS_HTML && n->local_name == LXB_TAG_A && fs_attr_is(n, "name", s, len)) named = n;
    }
    thread_work_charge(THREAD_WORK_DOM_WALK, walked);
    return n != NULL ? n : named;
}

/* "Select the indicated part" for the document's own address. */
static FragmentPart fs_indicated_part(JSContext *ctx, lxb_dom_node_t **pelement)
{
    const char *url = document_url(ctx), *f = url != NULL ? strchr(url, '#') : NULL, *text;
    size_t n = 0;
    char *bytes;
    JSValue decoded;
    bool top;

    *pelement = NULL;
    if (f == NULL) return FS_PART_NONE;
    f++;
    if (*f == '\0') return FS_PART_TOP;
    if ((*pelement = fs_find(ctx, f, strlen(f))) != NULL) return FS_PART_ELEMENT;
    /* "UTF-8 decode without BOM on fragmentBytes", which a string made of the bytes does. */
    bytes = url_percent_decode(f, strlen(f), &n);
    decoded = JS_NewStringLen(ctx, bytes, n);
    free(bytes);
    text = JS_ToCStringLen(ctx, &n, decoded);
    CHECK(text != NULL, "OOM decoding a document's fragment");
    *pelement = fs_find(ctx, text, n);
    top = n == 3 && (text[0] | 0x20) == 't' && (text[1] | 0x20) == 'o' && (text[2] | 0x20) == 'p';
    JS_FreeCString(ctx, text);
    JS_FreeValue(ctx, decoded);
    return *pelement != NULL ? FS_PART_ELEMENT : top ? FS_PART_TOP : FS_PART_NONE;
}

lxb_dom_node_t *fragment_scroll_target(JSContext *ctx)
{
    lxb_dom_node_t *doc = fs_document(ctx), *n;
    JSValue v = doc != NULL ? node_internal_slot(doc, SLOT_TARGET) : JS_UNINITIALIZED;

    if (JS_IsUninitialized(v)) return NULL;
    n = node_of(v);
    JS_FreeValue(ctx, v);
    return n;
}

static void fs_set_target(JSContext *ctx, lxb_dom_node_t *target)
{
    lxb_dom_node_t *doc = fs_document(ctx), *was = fragment_scroll_target(ctx);

    if (target == was) return;
    css_cascade_element_state_written(target != NULL ? target : was);   /* `:target` */
    if (target != NULL) {
        JSValue w = node_wrap(ctx, target);

        node_internal_slot_set(ctx, doc, SLOT_TARGET, w);
        JS_FreeValue(ctx, w);
    } else {
        node_internal_slot_clear(ctx, doc, SLOT_TARGET);
    }
}

void fragment_scroll_traversed(JSContext *ctx)
{
    lxb_dom_node_t *target;

    fs_indicated_part(ctx, &target);
    fs_set_target(ctx, target);
}

/* The viewport's scroll position as SLOT_SCROLL holds it. OWNED. */
static JSValue fs_position(JSContext *ctx)
{
    char s[64];

    snprintf(s, sizeof s, "%.17g,%.17g", viewport_scroll_x(ctx), viewport_scroll_y(ctx));
    return JS_NewString(ctx, s);
}

/* Whether the viewport is where the last scroll to the fragment left it. */
static bool fs_unmoved(JSContext *ctx)
{
    JSValue was = node_internal_slot(fs_document(ctx), SLOT_SCROLL), now;
    bool same;

    if (JS_IsUninitialized(was)) return false;
    now = fs_position(ctx);
    same = JS_IsStrictEqual(ctx, was, now);
    JS_FreeValue(ctx, was);
    JS_FreeValue(ctx, now);
    return same;
}

/* The ancestor revealing algorithm's details half: each details whose contents, past its summary, hold the target is opened.
   Named residual. Not covered: an ancestor whose `hidden` attribute is `until-found` (core/display_lock/display_lock.h). Next diff
   builds: a stage here that fires `beforematch` at each and removes the attribute, and the attribute's own IDL type, whose getter
   answers "until-found". Absence shows as: a link to a fragment in such an element scrolling nowhere. */
static void fs_reveal(lxb_dom_node_t *target)
{
    for (lxb_dom_node_t *n = target; n->parent != NULL; n = n->parent) {
        lxb_dom_node_t *p = n->parent;

        if (p->type == LXB_DOM_NODE_TYPE_ELEMENT && p->ns == LXB_NS_HTML && p->local_name == LXB_TAG_DETAILS &&
            !html_summary_is_for_parent_details(n))
            html_details_reveal(lxb_dom_interface_element(p));
    }
}

/* ---- the door, "scroll to the fragment" ------------------------------------------------------------------- */

#define FS_STAGES(X)                                                                                                        \
    X(FS_SELECT, "HTML §7.4.6.4 Scrolling to a fragment, scroll to the fragment steps 1-3.4 (the indicated part, the target " \
                 "element and its ancestors revealed)")                                                                     \
    X(FS_SCROLL, "HTML §7.4.6.4 Scrolling to a fragment, scroll to the fragment step 2.2 or 3.5 (scroll to the beginning of " \
                 "the document, or the target into view)")                                                                  \
    X(FS_FOCUS, "HTML §7.4.6.4 Scrolling to a fragment, scroll to the fragment step 3.6 (run the focusing steps for target)")
enum { IDL_STEP_STAGE_BASE(FS_STAGES) FS_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const FS_STEPS[] = { FS_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    JSValue cb[4];      /* the request's [this, func, arguments] */
    uint8_t phase;
    bool    started;
    bool    focuses;    /* the target is or holds a focusable area */
    bool    keeps;      /* the scroll is to the position the history entry kept, (x, y) */
    double  x, y;
} FragmentScroll;

static void fs_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    FragmentScroll *s = st;
    int i;

    if (!s->started) return;
    STEP_CB_FOREACH(s->cb, i) v->val(ctx, &s->cb[i]);
}

static int fs_step(JSContext *ctx, JSStepHdr *hdr, void *state, int argc, JSValueConst *argv, JSValue cb_result,
                   JSValue *presult, JSValue **out_cb, int *out_argc)
{
    FragmentScroll *s = state;
    lxb_dom_node_t *target;
    JSValue w, out = JS_UNDEFINED;
    int r, i, ask = FS_NAVIGATED;

    *presult = JS_UNDEFINED;
    if (argc > 0) JS_ToInt32(ctx, &ask, argv[0]);
    STEP_DISPATCH(FS_STAGES, hdr->stage, hdr->def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(FS_SELECT);
    {
        FragmentPart part;

        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        s->started = true;
        STEP_CB_FOREACH(s->cb, i) s->cb[i] = JS_UNDEFINED;
        s->keeps = ask != FS_NAVIGATED && session_history_kept_scroll(ctx, &s->x, &s->y);
        if (ask == FS_LOADED && s->keeps) session_history_drop_kept_scroll(ctx);
        if (ask == FS_LOADED && !s->keeps && fragment_scroll_target(ctx) != NULL && !fs_unmoved(ctx)) return JS_STEP_DONE;
        part = fs_indicated_part(ctx, &target);
        fs_set_target(ctx, target);
        if (s->keeps) {
            hdr->stage = FS_SCROLL;
            STEP_JUMP(FS_SCROLL);
        }
        if (part == FS_PART_NONE || (part == FS_PART_TOP && ask != FS_NAVIGATED)) return JS_STEP_DONE;
        if (target != NULL) fs_reveal(target);
        hdr->stage = FS_SCROLL;
    }

    STEP_ARM(FS_SCROLL);
    /* The target is read again and not held: a request's listeners may have navigated in between. */
    target = s->keeps ? NULL : fragment_scroll_target(ctx);
    if (s->phase == 0) {
        JSValue fn = target != NULL ? element_view_scroll_into_view_function(ctx) : viewport_scroll_function(ctx);
        JSValueConst origin[2] = { JS_NewFloat64(ctx, s->keeps ? s->x : 0.0), JS_NewFloat64(ctx, s->keeps ? s->y : 0.0) };

        CHECK(!JS_IsException(fn), "OOM scrolling to a fragment");
        w = target != NULL ? node_wrap(ctx, target) : JS_GetGlobalObject(ctx);
        r = step_call_run(ctx, &s->phase, STEP_CB(s->cb), fn, w, target != NULL ? 0 : 2, origin, cb_result, &out, out_cb,
                          out_argc);
        JS_FreeValue(ctx, fn);
        JS_FreeValue(ctx, w);
    } else {
        r = step_call_run(ctx, &s->phase, STEP_CB(s->cb), JS_UNDEFINED, JS_UNDEFINED, 0, NULL, cb_result, &out, out_cb,
                          out_argc);
    }
    if (r != 0) return r;
    JS_FreeValue(ctx, out);   /* scrollIntoView's promise */
    cb_result = JS_UNDEFINED;
    w = fs_position(ctx);
    node_internal_slot_set(ctx, fs_document(ctx), SLOT_SCROLL, w);
    JS_FreeValue(ctx, w);
    if (target == NULL || s->keeps || ask == FS_LOADED) return JS_STEP_DONE;
    {
        LayoutJob *job = layout_job_take();

        w = node_wrap(ctx, target);
        layout_job_enter(job);
        s->focuses = focus_focusable_area_exists(ctx, w);
        layout_job_leave(job);
        layout_job_release(job);
        JS_FreeValue(ctx, w);
    }
    hdr->stage = FS_FOCUS;

    STEP_ARM(FS_FOCUS);
    target = fragment_scroll_target(ctx);
    if (s->focuses && (s->phase != 0 || target != NULL)) {
        w = target != NULL ? node_wrap(ctx, target) : JS_UNDEFINED;
        r = focus_element_run(ctx, w, &s->phase, STEP_CB(s->cb), cb_result, out_cb, out_argc);
        JS_FreeValue(ctx, w);
    } else {
        r = focus_viewport_run(ctx, &s->phase, STEP_CB(s->cb), cb_result, out_cb, out_argc);
    }
    return r != 0 ? r : JS_STEP_DONE;
}

static const IdlStepDecl FS_DECL = {
    fs_step, sizeof(FragmentScroll), fs_visit, NULL, "HTML §7.4.6.4 Scrolling to a fragment", FS_STEPS, 0, NULL
};

void fragment_scroll_init(JSContext *ctx)
{
    static const IdlArgType ONE_ANY[1] = { IDL_ANY };

    DCHECK(g_door_id < 0, "fragment_scroll_init ran twice for one agent");
    g_door_id = idl_method_id_step(ctx, ONE_ANY, 1, NULL, 0, &FS_DECL, 0);
    agent_state_id("fragment_scroll", &g_door_id, "HTML §7.4.6.4's scroll to the fragment, as a door");
}

void fragment_scroll_free(void) { agent_state_undo("fragment_scroll"); }

static JSValue fs_door(JSContext *ctx)
{
    JSValue fn;

    DCHECK(g_door_id >= 0, "a fragment was scrolled to before fragment_scroll_init declared the door");
    fn = idl_step_function(ctx, "scrollToTheFragment", g_door_id);
    CHECK(!JS_IsException(fn), "OOM scrolling to a fragment");
    return fn;
}

int fragment_scroll_run(JSContext *ctx, uint8_t *phase, JSValue *cb, int cb_cap, JSValue in, JSValue **out_cb, int *out_argc)
{
    JSValueConst ask = JS_NewInt32(ctx, FS_NAVIGATED);
    JSValue fn = *phase == 0 ? fs_door(ctx) : JS_UNDEFINED, out = JS_UNDEFINED;
    int r = step_call_run(ctx, phase, cb, cb_cap, fn, JS_UNDEFINED, 1, &ask, in, &out, out_cb, out_argc);

    JS_FreeValue(ctx, fn);
    if (r == 0) JS_FreeValue(ctx, out);
    return r;
}

void fragment_scroll_try(JSContext *ctx, bool loaded)
{
    const char *url = document_url(ctx);
    double x, y;
    JSValueConst ask = JS_NewInt32(ctx, loaded ? FS_LOADED : FS_PARSED);
    JSValue fn;

    if ((url == NULL || strchr(url, '#') == NULL) && !session_history_kept_scroll(ctx, &x, &y)) return;
    fn = fs_door(ctx);
    JS_EnqueueCallTask(ctx, fn, 1, &ask, TASK_SOURCE_NAVIGATION_AND_TRAVERSAL);
    JS_FreeValue(ctx, fn);
}
