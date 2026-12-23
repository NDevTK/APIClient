/* See caret_reveal.h. */
#include <math.h>

#include "check.h"
#include "core/dom/element_view.h"
#include "core/dom/node.h"
#include "core/editing/caret_reveal.h"
#include "core/editing/editing_text.h"
#include "core/html/html_form.h"
#include "core/html/text_control_selection.h"
#include "core/layout/block_flow.h"
#include "core/layout/line_box.h"
#include "core/layout/scroll_container.h"
#include "core/layout/used_value.h"
#include "solver/rest_unit.h"

void caret_reveal_visit(JSContext *ctx, CaretReveal *r, JSStepVisit *v)
{
    v->tree(ctx, (void **)&r->job, NULL, 0, &layout_job_step_ops);
}

/* The first phase reads where the caret stands, and scrolls the text of an `input` inside it; a textarea's box is then
   measured and moved as a script's scroll moves it. */
enum { REVEAL_CARET = 0, REVEAL_OPEN, REVEAL_AREA, REVEAL_DONE };

/* The caret of `t` in `el`'s laid out content, where it has a box: a field scrolled to it, a textarea's `r->line` set. The
   next phase. */
static uint8_t reveal_caret(JSContext *ctx, CaretReveal *r, lxb_dom_element_t *el, const EditingText *t, bool context,
                               CssPx width)
{
    LineBoxAvailableWidth avail = line_box_available_width_derived();
    BlockFlowRun whole = { 0 };
    size_t at = editing_text_code_points(t, editing_text_focus(t)), lines, line;
    LineBoxSequenceLine *v;
    CssPx x, last, baseline;
    double to = 0, padding;

    if (!html_form_is_textarea(lxb_dom_interface_node(el))) {
        if (context && line_box_sequence_caret(el, whole, avail, at, false, &x, &baseline) &&
            line_box_sequence_caret(el, whole, avail, editing_text_code_points(t, t->n), false, &last, &baseline)) {
            /* The caret is a pixel wide, and nothing is shown past the one at the text's end. */
            to = fmin(text_control_selection_inner_scroll(ctx, el), fmax(0, last.px + 1 - width.px));
            to = fmax(fmin(to, x.px), x.px + 1 - width.px);
        }
        text_control_selection_set_inner_scroll(ctx, el, to);
        return REVEAL_DONE;
    }
    if (!context || !scroll_container_is(el)) return REVEAL_DONE;
    lines = line_box_sequence_lines(el, whole, avail, &v);
    if (lines > 0) {
        line = editing_text_line_of(v, lines, at, t->at.upstream);
        padding = used_value_leading_edge_px(el, true).px - used_value_leading_border_px(el, true).px;
        /* The lines are placed in the padding box; the padding above the first is shown with it. */
        r->line[0] = line == 0 ? 0 : padding + v[line].top.px;
        r->line[1] = padding + v[line].bottom.px;
    }
    layout_job_scratch_free(v);
    return lines > 0 ? REVEAL_OPEN : REVEAL_DONE;
}

/* One activation of the reveal under its entered job: false ("not yet") where the phase rests. */
static bool reveal_next(JSContext *ctx, CaretReveal *r, JSValueConst target)
{
    lxb_dom_node_t *n = node_of(target);
    lxb_dom_element_t *el = lxb_dom_interface_element(n);
    BlockFlowRun whole = { 0 };
    LayoutJobDrive d;
    CssPx width;
    double to;
    EditingText t;
    bool context = false, ready, boxed = false;

    switch (r->phase) {
    case REVEAL_CARET:
        rest_unit_begin(REST_UNIT_LAYOUT_WORK);
        ready = layout_job_drive_begin_resting(&d) && element_view_box_tests_ask(n);
        boxed = ready && element_view_has_box(n);
        if (boxed)
            ready = block_flow_establishes_inline_context_ask(el, &context) && used_value_content_ask(el, false, &width) &&
                    used_value_surround_ask(el, true) &&
                    (!context || line_box_glyphs_ask(el, whole, line_box_available_width_derived()));
        if (ready) {
            editing_text_open(ctx, target, &t);
            r->phase = boxed ? reveal_caret(ctx, r, el, &t, context, width) : REVEAL_DONE;
            editing_text_close(ctx, &t);
        }
        layout_job_drive_end(&d);
        rest_unit_end();
        return ready;
    case REVEAL_OPEN:
        if (!element_scrolling_measure_open(&r->m, el, lxb_dom_interface_node(n->owner_document))) return false;
        r->phase = REVEAL_AREA;
        return false;
    default:
        if (element_scrolling_measure_next(&r->m)) return false;
        to = fmax(r->m.box.cur[1], r->line[1] - r->m.box.extent[1].px);
        to = element_scrolling_measured_clamp(&r->m, true, fmin(to, r->line[0]));
        if (to != r->m.box.cur[1]) element_scrolling_scroll_element(&r->m, r->m.box.cur[0], to, "auto");
        r->phase = REVEAL_DONE;
        return true;
    }
}

int caret_reveal_run(JSContext *ctx, JSStepHdr *hdr, CaretReveal *r, JSValueConst target)
{
    bool ready;
    int rc;

    if (r->job == NULL) {
        r->job = layout_job_take();
        r->phase = REVEAL_CARET;
    }
    if ((rc = layout_job_fork(ctx, hdr, r->job))) return rc;
    layout_job_enter(r->job);
    ready = reveal_next(ctx, r, target);
    layout_job_leave(r->job);
    if (layout_job_declined(r->job)) {
        rc = layout_job_fork(ctx, hdr, r->job);
        return rc ? rc : JS_STEP_YIELD;
    }
    if (!ready || r->phase != REVEAL_DONE) {
        layout_job_rested(r->job);
        return JS_STEP_YIELD;
    }
    layout_job_release(r->job);
    r->job = NULL;
    return 0;
}
