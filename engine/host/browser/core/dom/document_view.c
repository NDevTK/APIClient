/* CSSOM View §5 "Extensions to the Document Interface"' `Element? elementFromPoint(double x, double y)` and
   `sequence<Element> elementsFromPoint(double x, double y)`, one step machine owning a layout job, getClientRects()'s
   shape (core/dom/element_view.c): the hit test asks each box's client rectangles under a resting drive, so a
   page-sized tree rests between activations. A ShadowRoot carries both as Chrome's does (159.0.8154.112), testing
   its document's boxes; the draft puts them on Document alone. */
#include <stdbool.h>
#include <stdint.h>

#include <lexbor/dom/dom.h>
#include <lexbor/tag/tag.h>

#include "check.h"
#include "quickjs.h"
#include "core/animation/style_change_event.h"
#include "core/dom/document.h"
#include "core/dom/document_view.h"
#include "core/dom/element_view.h"
#include "core/dom/node.h"
#include "core/dom/shadow_root.h"
#include "core/events/event_target.h"
#include "core/frame/viewport.h"
#include "core/idl_args.h"
#include "core/layout/block_flow.h"
#include "core/layout/hit_test.h"
#include "core/layout/layout_job.h"
#include "core/layout/scroll_bars.h"
#include "solver/concolic.h"
#include "solver/rest_unit.h"

/* The members, each a declaration's magic. */
enum { DV_FIRST, DV_EVERY, DV_MEMBER_N };
static const char *const DV_NAME[DV_MEMBER_N] = { "elementFromPoint", "elementsFromPoint" };

/* Each member's declaration for a Document receiver and for a ShadowRoot one. */
static int g_id[DV_MEMBER_N] = { -1, -1 }, g_id_shadow[DV_MEMBER_N] = { -1, -1 };

#define DV_POINT_STAGES(X) \
    X(DV_POINT_HIT, "CSSOM VIEW §5 \"Extensions to the Document Interface\" elementFromPoint() step 2 / " \
                    "elementsFromPoint() step 3 (the hit test, one resting drive per activation)") \
    X(DV_POINT_LIST, "CSSOM VIEW §5 \"Extensions to the Document Interface\" elementsFromPoint() step 3 (one " \
                     "target's associated element appended), then steps 4 and 5")
enum { IDL_STEP_STAGE_BASE(DV_POINT_STAGES) DV_POINT_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const DV_POINT_STEPS[] = { DV_POINT_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    LayoutJob *job;   /* owned, declared through layout_job_step_ops; NULL until the first activation */
    HitTest hit;      /* the walk; its nodes are the running flow's, shared by address */
    JSValue list;     /* elementsFromPoint()'s sequence, owned; JS_UNDEFINED until step 1 */
    JSValue last;     /* its last item, owned; JS_UNDEFINED while empty */
    size_t taken;     /* the hit test's targets appended so far */
    uint32_t len;     /* the sequence's length, which a target of the last item's element does not grow */
    uint8_t started;
    bool bounded, on_bar;   /* whether the point was told from the window's scroll bars, and is on one */
} DvPointState;

static void dv_point_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    DvPointState *s = st;

    v->tree(ctx, (void **)&s->job, NULL, 0, &layout_job_step_ops);
    v->buf(ctx, (void **)&s->hit.hits, s->hit.cap * sizeof *s->hit.hits);
    v->val(ctx, &s->list);
    v->val(ctx, &s->last);
}

/* The document whose boxes a receiver tests: itself, or a shadow root's node document. */
static lxb_dom_node_t *dv_document_of(lxb_dom_node_t *self)
{
    return shadow_root_is(self) ? lxb_dom_interface_node(self->owner_document) : self;
}

/* `n` as an object of the receiver's tree sees it (DOM §4.8 "Interface ShadowRoot"'s retarget): an element inside a
   shadow tree the receiver is not in is its host. Owned. */
static JSValue dv_associated(JSContext *ctx, lxb_dom_node_t *n, JSValueConst receiver)
{
    JSValue w = node_wrap(ctx, n), r;

    if (JS_IsException(w)) return w;
    r = event_target_retarget(ctx, w, receiver);
    JS_FreeValue(ctx, w);
    return r;
}

/* Appends `n`'s associated element unless it is already the sequence's last item: an element's several boxes at the
   point, its generated ones among them, are one item while no other element's box is between them (Chrome 159). */
static int dv_append(JSContext *ctx, DvPointState *s, lxb_dom_node_t *n, JSValueConst receiver)
{
    JSValue v = dv_associated(ctx, n, receiver);

    if (JS_IsException(v)) return -1;
    if (JS_IsObject(s->last) && JS_VALUE_GET_PTR(s->last) == JS_VALUE_GET_PTR(v)) {
        JS_FreeValue(ctx, v);
        return 0;
    }
    JS_FreeValue(ctx, s->last);
    s->last = v;
    if (JS_DefinePropertyValueUint32(ctx, s->list, s->len, JS_DupValue(ctx, v), JS_PROP_C_W_E | JS_PROP_THROW) < 0)
        return -1;
    s->len++;
    return 0;
}

/* The sequence as the answer, or elementFromPoint()'s null: a call whose point or document no box answers. */
static int dv_answer_none(JSContext *ctx, DvPointState *s, JSValue *presult)
{
    *presult = JS_IsUndefined(s->list) ? JS_NULL : JS_DupValue(ctx, s->list);
    return JS_STEP_DONE;
}

/* A point on a scroll bar of the window is past the viewport: Chrome 159.0.8154.112 answers null there. */
static bool dv_on_bar_ask(DvPointState *s, LayoutJobDrive *d)
{
    lxb_dom_node_t *doc = lxb_dom_interface_node(s->hit.root->owner_document);
    CssPx w, h;

    while (!s->bounded && block_flow_drive_deferred(d)) {
        if (!scroll_bars_window_extent_ask(doc, false, &w) || !scroll_bars_window_extent_ask(doc, true, &h)) continue;
        s->on_bar = s->hit.x > w.px || s->hit.y > h.px;
        s->bounded = true;
    }
    return s->bounded;
}

static int js_dv_point_step(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                            JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    DvPointState *s = st;
    LayoutJobDrive d;
    const int member = idl_step_magic(hdr);
    lxb_dom_node_t *root, *self;
    lxb_dom_element_t *target;
    double x = 0.0, y = 0.0;
    bool done;
    int rc;

    (void)cb_result; (void)out_cb; (void)out_argc;
    if (!s->started) {
        s->list = s->last = JS_UNDEFINED;
        s->started = 1;
    }
    STEP_DISPATCH(DV_POINT_STAGES, hdr->stage, hdr->def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(DV_POINT_HIT);
    if (s->job == NULL) {
        DCHECKF(argc == 2, "%s was handed other than its two converted doubles", DV_NAME[member]);
        /* An unknown coordinate is its example, a point of the layout those examples made. Without one the answer is
           unknown.
           Named residual. Not covered: the elements at the other points an unknown coordinate admits, and the null
           or empty answer past the viewport. Next diff builds: a fork over the boxes the coordinate's domain
           reaches. Absence shows as: `if (!document.elementFromPoint(x, y))` over an unknown `x` running one arm. */
        if (!idl_number_of(ctx, IDL_DOUBLE, argv[0], &x) || !idl_number_of(ctx, IDL_DOUBLE, argv[1], &y)) {
            *presult = concolic_new_derived(ctx, DV_NAME[member], argv, 2, JS_UNDEFINED);
            return JS_IsException(*presult) ? JS_STEP_ABRUPT : JS_STEP_DONE;
        }
        if (member == DV_EVERY) {
            s->list = JS_NewArray(ctx);
            if (JS_IsException(s->list)) { s->list = JS_UNDEFINED; return JS_STEP_ABRUPT; }
        }
        self = node_of(hdr->this_val);
        root = document_root_node(ctx);
        /* A negative coordinate, one past the viewport, or a document with no viewport (one no navigable of this
           realm presents) answers none, and so does a document with no root element, which has no box. */
        if (x < 0.0 || y < 0.0 || dv_document_of(self) != lxb_dom_interface_node(document_associated(ctx)) ||
            !viewport_exists(ctx) || x > viewport_width(ctx) || y > viewport_height(ctx) || root == NULL)
            return dv_answer_none(ctx, s, presult);
        s->job = layout_job_take();
        if (member == DV_EVERY) hit_test_begin_every(&s->hit, root, x, y);
        else hit_test_begin(&s->hit, root, x, y);
    }
    rc = layout_job_fork(ctx, hdr, s->job);
    if (rc) return rc;
    rest_unit_begin(REST_UNIT_LAYOUT_WORK);
    layout_job_enter(s->job);
    done = layout_job_drive_begin_resting(&d) && dv_on_bar_ask(s, &d) && (s->on_bar || hit_test_ask(ctx, &s->hit, &d));
    layout_job_drive_end(&d);
    layout_job_leave(s->job);
    rest_unit_end();
    if (layout_job_declined(s->job)) {
        rc = layout_job_fork(ctx, hdr, s->job);
        return rc ? rc : JS_STEP_YIELD;
    }
    if (!done) {
        layout_job_rested(s->job);
        return JS_STEP_YIELD;
    }
    if (s->on_bar) return dv_answer_none(ctx, s, presult);
    if (member == DV_FIRST) {
        /* Step 2's target, else step 3's root element. */
        target = hit_test_target(&s->hit);
        *presult = dv_associated(ctx, target ? lxb_dom_interface_node(target) : document_root_node(ctx), hdr->this_val);
        return JS_IsException(*presult) ? JS_STEP_ABRUPT : JS_STEP_DONE;
    }

    STEP_GOTO(hdr->stage, DV_POINT_LIST, NULL);
    return JS_STEP_YIELD;

    STEP_ARM(DV_POINT_LIST);
    if (s->taken < hit_test_count(&s->hit)) {
        target = hit_test_at(&s->hit, s->taken);
        if (dv_append(ctx, s, lxb_dom_interface_node(target), hdr->this_val) < 0) return JS_STEP_ABRUPT;
        s->taken++;
        return JS_STEP_YIELD;
    }
    /* Step 4: the root element ends the sequence. */
    if (dv_append(ctx, s, document_root_node(ctx), hdr->this_val) < 0) return JS_STEP_ABRUPT;
    *presult = JS_DupValue(ctx, s->list);
    return JS_STEP_DONE;
}

static const IdlStepDecl DV_POINT_STEP = {
    js_dv_point_step, sizeof(DvPointState), dv_point_visit, NULL,
    "CSSOM VIEW §5 \"Extensions to the Document Interface\" elementFromPoint() and elementsFromPoint()", DV_POINT_STEPS
};

/* ---- `scrollingElement` ---------------------------------------------------------------------------------- */

static int g_id_scrolling = -1;

#define DV_SCROLLING_STAGES(X) \
    X(DV_SCROLLING_BODY, "CSSOM VIEW §5 \"Extensions to the Document Interface\" scrollingElement (a quirks mode body's " \
                         "potentially scrollable test under a resting drive, else the root element)")
enum { IDL_STEP_STAGE_BASE(DV_SCROLLING_STAGES) DV_SCROLLING_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const DV_SCROLLING_STEPS[] = { DV_SCROLLING_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    StyleChangeWalk *walk;   /* the style change event's walk, a cache; NULL while none is in progress */
    LayoutJob *job;          /* owned, declared through layout_job_step_ops; NULL until the test begins */
} DvScrollingState;

static void dv_scrolling_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    DvScrollingState *s = st;

    v->cache(ctx, (void **)&s->walk, style_change_walk_destroy);
    v->tree(ctx, (void **)&s->job, NULL, 0, &layout_job_step_ops);
}

static int js_dv_scrolling_step(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                                JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    DvScrollingState *s = st;
    lxb_dom_node_t *doc = node_of(hdr->this_val), *body;
    LayoutJobDrive d;
    bool asked, scrollable = false;
    int rc;

    (void)argc; (void)argv; (void)cb_result; (void)out_cb; (void)out_argc;
    STEP_DISPATCH(DV_SCROLLING_STAGES, hdr->stage, hdr->def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(DV_SCROLLING_BODY);
    if (lxb_dom_interface_document(doc)->compat_mode != LXB_DOM_DOCUMENT_CMODE_QUIRKS) {
        body = document_document_element_of(doc);
        *presult = body ? node_wrap(ctx, body) : JS_NULL;
        return JS_IsException(*presult) ? JS_STEP_ABRUPT : JS_STEP_DONE;
    }
    /* The body element is the first `body` child of the root, which a frameset is not (CSSOM View §2). */
    body = document_body_of(doc);
    if (body == NULL || body->local_name != LXB_TAG_BODY) {
        *presult = JS_NULL;
        return JS_STEP_DONE;
    }
    /* A document no navigable presents has no box to scroll. */
    if (document_active_realm_of(doc) != NULL) {
        if (s->job == NULL) {
            rc = style_change_event_run_for(ctx, hdr, &s->walk, body);
            if (rc) return rc;
            s->job = layout_job_take();
        }
        rc = layout_job_fork(ctx, hdr, s->job);
        if (rc) return rc;
        rest_unit_begin(REST_UNIT_LAYOUT_WORK);
        layout_job_enter(s->job);
        asked = layout_job_drive_begin_resting(&d) && element_view_box_tests_ask(body);
        layout_job_drive_end(&d);
        rest_unit_end();
        if (asked) scrollable = element_view_body_scrollable(body);
        layout_job_leave(s->job);
        if (layout_job_declined(s->job)) {
            rc = layout_job_fork(ctx, hdr, s->job);
            return rc ? rc : JS_STEP_YIELD;
        }
        if (!asked) {
            layout_job_rested(s->job);
            return JS_STEP_YIELD;
        }
    }
    *presult = scrollable ? JS_NULL : node_wrap(ctx, body);
    return JS_IsException(*presult) ? JS_STEP_ABRUPT : JS_STEP_DONE;
}

static const IdlStepDecl DV_SCROLLING_STEP = {
    js_dv_scrolling_step, sizeof(DvScrollingState), dv_scrolling_visit, NULL,
    "CSSOM VIEW §5 \"Extensions to the Document Interface\" scrollingElement", DV_SCROLLING_STEPS
};

void document_view_init(JSContext *ctx)
{
    static const IdlArgType POINT[2] = { IDL_DOUBLE, IDL_DOUBLE };

    DCHECK(g_id[DV_FIRST] < 0, "document_view_init ran twice; §5's members are declared once per agent");
    for (int m = 0; m < DV_MEMBER_N; m++) {
        g_id[m] = idl_method_id_step(ctx, POINT, 2, NULL, 0, &DV_POINT_STEP, m);
        idl_this_iface(document_is, "Document");
        g_id_shadow[m] = idl_method_id_step(ctx, POINT, 2, NULL, 0, &DV_POINT_STEP, m);
        idl_this_iface(shadow_root_is_value, "ShadowRoot");
    }
    g_id_scrolling = idl_getter_id_step(ctx, &DV_SCROLLING_STEP, 0);
    idl_this_iface(document_is, "Document");
}

static void dv_install(JSContext *ctx, JSValueConst proto, const int *id)
{
    DCHECK(id[DV_FIRST] >= 0, "§5's members were installed before document_view_init declared them");
    for (int m = 0; m < DV_MEMBER_N; m++) idl_install_method(ctx, proto, DV_NAME[m], id[m]);
}

void document_view_install(JSContext *ctx, JSValueConst proto)
{
    dv_install(ctx, proto, g_id);
    idl_install_accessor_step(ctx, proto, "scrollingElement", g_id_scrolling, -1);
}

void document_view_install_shadow_root_members(JSContext *ctx, JSValueConst proto)
{
    dv_install(ctx, proto, g_id_shadow);
}

void document_view_free(void)
{
    for (int m = 0; m < DV_MEMBER_N; m++) g_id[m] = g_id_shadow[m] = -1;
    g_id_scrolling = -1;
}
