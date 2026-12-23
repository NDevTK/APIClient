/* See input_hit_test.h. */
#include <stdbool.h>

#include "check.h"
#include "core/dom/document.h"
#include "core/dom/node.h"
#include "core/input/input_hit_test.h"
#include "solver/rest_unit.h"

void input_hit_test_visit(JSContext *ctx, InputHitTest *h, JSStepVisit *v)
{
    v->tree(ctx, (void **)&h->job, NULL, 0, &layout_job_step_ops);
}

/* The walk of the begun test, under a resting drive as core/dom/document_view.c's elementFromPoint asks it: a step code
   while it rests or forks, and 0 once it has ended, its job released. */
static int hit_test_walk(JSContext *ctx, JSStepHdr *hdr, InputHitTest *h)
{
    LayoutJobDrive d;
    bool done;
    int rc;

    rc = layout_job_fork(ctx, hdr, h->job);
    if (rc) return rc;
    rest_unit_begin(REST_UNIT_LAYOUT_WORK);
    layout_job_enter(h->job);
    done = layout_job_drive_begin_resting(&d) && hit_test_ask(ctx, &h->hit, &d);
    layout_job_drive_end(&d);
    layout_job_leave(h->job);
    rest_unit_end();
    if (layout_job_declined(h->job)) {
        rc = layout_job_fork(ctx, hdr, h->job);
        return rc ? rc : JS_STEP_YIELD;
    }
    if (!done) {
        layout_job_rested(h->job);
        return JS_STEP_YIELD;
    }
    layout_job_release(h->job);
    h->job = NULL;
    return 0;
}

/* The target is the frontmost box's element, else the root element (CSSOM View §5 elementFromPoint steps 2 and 3).
   Named residual. Not covered: a hit on an iframe whose child document this agent holds targets the iframe element,
   where Blink hands the event to the child frame at the point in its viewport (a child another instance holds is
   routed by the zone's hit test). Next diff builds: the hit test descending into a same-agent child's document at its
   content box's offset. Absence shows as: a click inside a same-origin frame firing on the embedder's iframe
   element. */
int input_hit_test_run(JSContext *ctx, JSStepHdr *hdr, InputHitTest *h, double x, double y, JSValue *target)
{
    lxb_dom_node_t *root = document_root_node(ctx);
    lxb_dom_element_t *hit;
    int rc;

    if (h->job == NULL) {
        if (root == NULL) {
            *target = JS_NULL;
            return 0;
        }
        h->job = layout_job_take();
        hit_test_begin(&h->hit, root, x, y);
    }
    if ((rc = hit_test_walk(ctx, hdr, h)) != 0) return rc;
    hit = hit_test_target(&h->hit);
    *target = node_wrap(ctx, hit ? lxb_dom_interface_node(hit) : root);
    CHECK(!JS_IsException(*target), "input hit test: OOM wrapping the element the pointer is over");
    return 0;
}

int input_hit_test_reaches_run(JSContext *ctx, JSStepHdr *hdr, InputHitTest *h, JSValueConst el, bool *reachable)
{
    int rc;

    if (h->job == NULL) {
        h->job = layout_job_take();
        hit_test_begin_anywhere(&h->hit, node_of(el));
    }
    if ((rc = hit_test_walk(ctx, hdr, h)) != 0) return rc;
    *reachable = hit_test_target(&h->hit) != NULL;
    return 0;
}
