/* The canvas element's computed values for its 2D context. Contract in canvas_computed_style.h. */
#include "check.h"
#include "core/canvas/canvas_computed_style.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_keyword.h"
#include "core/css/font_size_functions.h"
#include "core/dom/element_view.h"
#include "core/dom/node.h"
#include "solver/rest_unit.h"

CanvasComputedStyle canvas_initial_style(void)
{
    return (CanvasComputedStyle){ css_px(10.0), false, false };
}

void canvas_style_ask_visit(JSContext *ctx, CanvasStyleAsk *ask, JSStepVisit *v)
{
    v->cache(ctx, (void **)&ask->walk, style_change_walk_destroy);
    v->tree(ctx, (void **)&ask->job, NULL, 0, &layout_job_step_ops);
}

int canvas_style_ask_step(JSContext *ctx, JSStepHdr *hdr, CanvasStyleAsk *ask, lxb_dom_element_t *canvas,
                          CanvasComputedStyle *out)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(canvas);
    LayoutJobDrive d;
    bool matched;
    int rc;

    *out = canvas_initial_style();
    if (!node_is_connected(n)) return 0;
    if (ask->job == NULL) {
        rc = style_change_event_run_for(ctx, hdr, &ask->walk, n);
        if (rc) return rc;
        ask->job = layout_job_take();
    }
    /* An entry the job's fork delivers to: its arm is recorded before the drive runs again. */
    rc = layout_job_fork(ctx, hdr, ask->job);
    if (rc) return rc;
    rest_unit_begin(REST_UNIT_LAYOUT_WORK);
    layout_job_enter(ask->job);
    matched = layout_job_drive_begin_resting(&d) && element_view_box_tests_ask(n);
    if (matched) {
        out->font_size = css_font_size_px(canvas);
        out->font_size_absolute = out->font_size.px != css_default_font_size_px();
        out->rtl = css_computed_keyword_is(canvas, "direction", CSS_KEYWORD_RTL);
    }
    layout_job_drive_end(&d);
    layout_job_leave(ask->job);
    rest_unit_end();
    if (layout_job_declined(ask->job)) {
        rc = layout_job_fork(ctx, hdr, ask->job);
        return rc ? rc : JS_STEP_YIELD;
    }
    if (!matched) {
        layout_job_rested(ask->job);
        return JS_STEP_YIELD;
    }
    return 0;
}
