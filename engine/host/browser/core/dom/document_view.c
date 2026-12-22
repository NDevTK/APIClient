/* CSSOM View §5 "Extensions to the Document Interface"' `Element? elementFromPoint(double x, double y)`, a step
   machine owning a layout job, getClientRects()'s shape (core/dom/element_view.c): the hit test asks each box's
   client rectangles under a resting drive, so a page-sized tree rests between activations. */
#include <stdbool.h>

#include <lexbor/dom/dom.h>

#include "check.h"
#include "quickjs.h"
#include "core/dom/document.h"
#include "core/dom/document_view.h"
#include "core/dom/node.h"
#include "core/events/event_target.h"
#include "core/frame/viewport.h"
#include "core/idl_args.h"
#include "core/layout/hit_test.h"
#include "core/layout/layout_job.h"
#include "solver/concolic.h"
#include "solver/rest_unit.h"

static int g_id_element_from_point = -1;

#define DV_POINT_STAGES(X) \
    X(DV_POINT_HIT, "CSSOM VIEW §5 \"Extensions to the Document Interface\" elementFromPoint() step 2 (the hit " \
                    "test, one resting drive per activation)")
enum { IDL_STEP_STAGE_BASE(DV_POINT_STAGES) DV_POINT_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const DV_POINT_STEPS[] = { DV_POINT_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    LayoutJob *job;   /* owned, declared through layout_job_step_ops; NULL until the first activation */
    HitTest hit;      /* the walk; its nodes are the running flow's, shared by address */
} DvPointState;

static void dv_point_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    DvPointState *s = st;

    v->tree(ctx, (void **)&s->job, NULL, 0, &layout_job_step_ops);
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

static int js_dv_point_step(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                            JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    DvPointState *s = st;
    LayoutJobDrive d;
    lxb_dom_node_t *root, *self;
    lxb_dom_element_t *target;
    double x = 0.0, y = 0.0;
    bool done;
    int rc;

    (void)cb_result; (void)out_cb; (void)out_argc;
    STEP_DISPATCH(DV_POINT_STAGES, hdr->stage, hdr->def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(DV_POINT_HIT);
    if (s->job == NULL) {
        DCHECK(argc == 2, "elementFromPoint was handed other than its two converted doubles");
        /* An unknown coordinate is its example, a point of the layout those examples made. Without one the element is
           unknown.
           Named residual. Not covered: the elements at the other points an unknown coordinate admits, and the null
           past the viewport. Next diff builds: a fork over the boxes the coordinate's domain reaches. Absence shows
           as: `if (!document.elementFromPoint(x, y))` over an unknown `x` running one arm. */
        if (!idl_number_of(ctx, IDL_DOUBLE, argv[0], &x) || !idl_number_of(ctx, IDL_DOUBLE, argv[1], &y)) {
            *presult = concolic_new_derived(ctx, "elementFromPoint", argv, 2, JS_UNDEFINED);
            return JS_IsException(*presult) ? JS_STEP_ABRUPT : JS_STEP_DONE;
        }
        self = node_of(hdr->this_val);
        root = document_root_node(ctx);
        /* Step 1: a negative coordinate, one past the viewport, or a document with no viewport (one no
           navigable of this realm presents) answers null. The viewport renders no scroll bar. */
        if (x < 0.0 || y < 0.0 || self != lxb_dom_interface_node(document_associated(ctx)) ||
            !viewport_exists(ctx) || x > viewport_width(ctx) || y > viewport_height(ctx)) {
            *presult = JS_NULL;
            return JS_STEP_DONE;
        }
        /* Step 4: a document with no root element answers null. */
        if (root == NULL) {
            *presult = JS_NULL;
            return JS_STEP_DONE;
        }
        s->job = layout_job_new();
        hit_test_begin(&s->hit, root, x, y);
    }
    rc = layout_job_fork(ctx, hdr, s->job);
    if (rc) return rc;
    rest_unit_begin(REST_UNIT_LAYOUT_WORK);
    layout_job_enter(s->job);
    done = layout_job_drive_begin_resting(&d) && hit_test_ask(&s->hit, &d);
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
    /* Step 2's target, else step 3's root element. */
    target = hit_test_target(&s->hit);
    *presult = dv_associated(ctx, target ? lxb_dom_interface_node(target) : document_root_node(ctx), hdr->this_val);
    return JS_IsException(*presult) ? JS_STEP_ABRUPT : JS_STEP_DONE;
}

static const IdlStepDecl DV_POINT_STEP = {
    js_dv_point_step, sizeof(DvPointState), dv_point_visit, NULL,
    "CSSOM VIEW §5 \"Extensions to the Document Interface\" elementFromPoint()", DV_POINT_STEPS
};

void document_view_init(JSContext *ctx)
{
    static const IdlArgType POINT[2] = { IDL_DOUBLE, IDL_DOUBLE };

    DCHECK(g_id_element_from_point < 0, "document_view_init ran twice; §5's member is declared once per agent");
    g_id_element_from_point = idl_method_id_step(ctx, POINT, 2, NULL, 0, &DV_POINT_STEP, 0);
    idl_this_iface(document_is, "Document");
}

void document_view_install(JSContext *ctx, JSValueConst proto)
{
    DCHECK(g_id_element_from_point >= 0, "§5's member was installed before document_view_init declared it");
    idl_install_method(ctx, proto, "elementFromPoint", g_id_element_from_point);
}

void document_view_free(void)
{
    g_id_element_from_point = -1;
}
