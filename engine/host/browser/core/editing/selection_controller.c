/* See selection_controller.h. The measured cases are Chrome 159.0.8154.112's on Linux. */
#include <math.h>

#include "check.h"
#include "core/dom/element_scroll_position.h"
#include "core/dom/element_view.h"
#include "core/dom/node.h"
#include "core/editing/editing_text.h"
#include "core/editing/editor.h"
#include "core/editing/selection_controller.h"
#include "core/editing/text_boundary.h"
#include "core/html/text_control_selection.h"
#include "core/input/mouse_pointer.h"
#include "core/layout/block_flow.h"
#include "core/layout/flow_position.h"
#include "core/layout/line_box.h"
#include "solver/rest_unit.h"

/* MOUSE_POINTER_SELECT_UNIT: what a drag selects by. A press on the selection keeps it, and the release places the caret. */
enum { UNIT_NONE = 0, UNIT_CHARACTER, UNIT_WORD, UNIT_PARAGRAPH, UNIT_ON_SELECTION };

typedef struct { size_t start, end; } SelectedUnit;

/* The unit of `t` around the caret place `at`. */
static SelectedUnit unit_around(const EditingText *t, int unit, size_t at)
{
    SelectedUnit u = { at, at };

    switch (unit) {
    case UNIT_WORD:
        if (t->masked != NULL) return (SelectedUnit){ 0, t->n };   /* a password shows no words */
        text_boundary_word_around(t->s, t->n, at, at == t->n, &u.start, &u.end);
        break;
    case UNIT_PARAGRAPH:
        while (u.start > 0 && t->s[u.start - 1] != '\n') u.start--;
        while (u.end < t->n && t->s[u.end] != '\n') u.end++;
        if (u.end < t->n) u.end++;   /* its line break with it */
        break;
    default:
        break;
    }
    return u;
}

/* The caret place nearest to the act's point, under the caller's resting drive: before the first line it is the text's
   start, and below the last its end. False ("not yet") while the layout it reads rests. */
static bool point_ask(lxb_dom_element_t *el, const EnginePointer *act, const EditingText *t, size_t *at, bool *upstream)
{
    LineBoxAvailableWidth avail = line_box_available_width_derived();
    BlockFlowRun whole = { 0 };
    LineBoxSequenceLine *v;
    FlowPoint origin;
    CssPx p[2];
    size_t lines, line = 0, i;
    double x, y;
    bool context = false;

    *at = 0;
    *upstream = false;
    if (!element_view_box_tests_ask(lxb_dom_interface_node(el))) return false;
    if (!element_view_has_box(lxb_dom_interface_node(el)) || t->n == 0) return true;
    if (!element_view_layout_point_ask(el) || !flow_content_origin_ask(el, &origin) ||
        !block_flow_establishes_inline_context_ask(el, &context) || (context && !line_box_glyphs_ask(el, whole, avail)))
        return false;
    if (!context) return true;
    element_view_layout_point_px(el, css_px(act->client_x), css_px(act->client_y), p);
    x = p[0].px - origin.x.px + element_scroll_position(el, false);
    y = p[1].px - origin.y.px + element_scroll_position(el, true);
    lines = line_box_sequence_lines(el, whole, avail, &v);
    while (line < lines && y >= v[line].bottom.px) line++;
    if (line == lines) {
        *at = t->n;
    } else if (y >= v[0].top.px) {
        i = line_box_sequence_at_x(el, whole, avail, line, css_px(x));
        *at = editing_text_code_units(t, i);
        *upstream = i == v[line].to && !v[line].broken && line + 1 < lines;
    }
    layout_job_scratch_free(v);
    return true;
}

static void select_from(JSContext *ctx, JSValueConst control, int unit, SelectedUnit anchor)
{
    mouse_pointer_set(ctx, MOUSE_POINTER_SELECTING, control);
    mouse_pointer_set_fact(ctx, MOUSE_POINTER_SELECT_UNIT, unit);
    mouse_pointer_set_fact(ctx, MOUSE_POINTER_SELECT_FROM, (int32_t)anchor.start);
    mouse_pointer_set_fact(ctx, MOUSE_POINTER_SELECT_TO, (int32_t)anchor.end);
}

/* The selection from the unit `anchor` to the one around `at`. */
static void select_to(JSContext *ctx, JSValueConst control, const EditingText *t, int unit, SelectedUnit anchor, size_t at,
                      bool upstream)
{
    SelectedUnit u = unit_around(t, unit, at);
    TextControlCaret c = { 0, 0, u.start < anchor.start, false, NAN };

    c.start = (uint32_t)(c.backward ? u.start : anchor.start);
    c.end = (uint32_t)(u.end > anchor.end ? u.end : anchor.end);
    c.upstream = upstream && unit == UNIT_CHARACTER;
    (void)text_control_selection_person_select(ctx, control, &c);
}

/* What the act at the caret place `at` does. */
static void act_at(JSContext *ctx, SelectionControllerRun *r, const EditingText *t, size_t at, bool upstream)
{
    int unit = mouse_pointer_fact(ctx, MOUSE_POINTER_SELECT_UNIT);
    bool selection = t->at.start != t->at.end, on = selection && at >= t->at.start && at <= t->at.end;
    SelectedUnit anchor = { (size_t)mouse_pointer_fact(ctx, MOUSE_POINTER_SELECT_FROM),
                            (size_t)mouse_pointer_fact(ctx, MOUSE_POINTER_SELECT_TO) };

    if (r->act.kind != ENGINE_POINTER_PRESS) {
        /* A script may have shortened the text since the press. */
        if (anchor.end > t->n) anchor.start = anchor.end = t->n;
        if (unit == UNIT_ON_SELECTION) {
            unit = UNIT_CHARACTER;
            anchor.start = anchor.end = at;
        }
        select_to(ctx, r->control, t, unit, anchor, at, upstream);
        return;
    }
    if (r->act.button != 0) {
        /* The menu a press of the second button opens is about the selection it is on. */
        if (on && r->act.button == 1) select_from(ctx, r->control, UNIT_ON_SELECTION, (SelectedUnit){ at, at });
        if (!on) select_to(ctx, r->control, t, UNIT_CHARACTER, unit_around(t, UNIT_CHARACTER, at), at, upstream);
        return;
    }
    unit = r->act.clicks <= 1 ? UNIT_CHARACTER : r->act.clicks == 2 ? UNIT_WORD : UNIT_PARAGRAPH;
    if (unit == UNIT_CHARACTER && (r->act.modifiers & ENGINE_KEY_SHIFT)) {
        anchor.start = anchor.end = t->at.backward ? t->at.end : t->at.start;
    } else {
        if (unit == UNIT_CHARACTER && on) {
            select_from(ctx, r->control, UNIT_ON_SELECTION, (SelectedUnit){ at, at });
            return;
        }
        anchor = unit_around(t, unit, at);
    }
    select_from(ctx, r->control, unit, anchor);
    select_to(ctx, r->control, t, unit, anchor, at, upstream);
}

void selection_controller_init(SelectionControllerRun *r) { r->control = JS_UNDEFINED; }

void selection_controller_visit(JSContext *ctx, SelectionControllerRun *r, JSStepVisit *v)
{
    v->tree(ctx, (void **)&r->job, NULL, 0, &layout_job_step_ops);
    v->val(ctx, &r->control);
    caret_reveal_visit(ctx, &r->reveal, v);
}

bool selection_controller_selecting(JSContext *ctx)
{
    int unit = mouse_pointer_fact(ctx, MOUSE_POINTER_SELECT_UNIT);

    /* A page's units (page_selection.c) are the negative ones, its press on the selection with them. */
    return unit != UNIT_NONE && unit != UNIT_ON_SELECTION && (mouse_pointer_fact(ctx, MOUSE_POINTER_BUTTONS) & 1) != 0;
}

/* The press's selection is over, whether or not its control stayed. */
static void selecting_ends(JSContext *ctx)
{
    mouse_pointer_set(ctx, MOUSE_POINTER_SELECTING, JS_NULL);
    mouse_pointer_set_fact(ctx, MOUSE_POINTER_SELECT_UNIT, UNIT_NONE);
}

bool selection_controller_begin(JSContext *ctx, SelectionControllerRun *r, JSValueConst target, const EnginePointer *act)
{
    int unit = mouse_pointer_fact(ctx, MOUSE_POINTER_SELECT_UNIT);

    DCHECK(r->job == NULL, "a mouse selection began inside another");
    JS_FreeValue(ctx, r->control);
    r->control = act->kind == ENGINE_POINTER_PRESS ? JS_DupValue(ctx, target) : mouse_pointer_get(ctx, MOUSE_POINTER_SELECTING);
    r->act = *act;
    r->selected = false;
    if (JS_IsNull(r->control) || !editing_text_is(ctx, r->control)) {
        if (act->kind == ENGINE_POINTER_RELEASE && unit > UNIT_NONE) selecting_ends(ctx);
        /* Chrome 159.0.8154.112 states the selection the menu's button was released on once more. */
        if (act->kind == ENGINE_POINTER_RELEASE && act->button == 2 && !JS_IsNull(target) && editing_text_is(ctx, target))
            text_control_selection_person_selected(ctx, target);
        return false;
    }
    switch (act->kind) {
    case ENGINE_POINTER_PRESS:
        return true;
    case ENGINE_POINTER_MOVE:
        return selection_controller_selecting(ctx);
    case ENGINE_POINTER_RELEASE:
        if (unit == UNIT_NONE || (act->buttons & 1) != 0) return false;
        if (unit == UNIT_ON_SELECTION) return true;
        text_control_selection_person_selected(ctx, r->control);
        selecting_ends(ctx);
        return false;
    default:
        return false;
    }
}

int selection_controller_run(JSContext *ctx, JSStepHdr *hdr, SelectionControllerRun *r)
{
    lxb_dom_element_t *el = lxb_dom_interface_element(node_of(r->control));
    EditingText t;
    LayoutJobDrive d;
    size_t at = 0;
    bool upstream = false, ready;
    int rc;

    if (!r->selected) {
        if (r->job == NULL) r->job = layout_job_take();
        if ((rc = layout_job_fork(ctx, hdr, r->job))) return rc;
        editing_text_open(ctx, r->control, &t);
        rest_unit_begin(REST_UNIT_LAYOUT_WORK);
        layout_job_enter(r->job);
        ready = layout_job_drive_begin_resting(&d) && point_ask(el, &r->act, &t, &at, &upstream);
        layout_job_drive_end(&d);
        layout_job_leave(r->job);
        rest_unit_end();
        if (ready && !layout_job_declined(r->job)) act_at(ctx, r, &t, at, upstream);
        editing_text_close(ctx, &t);
        if (layout_job_declined(r->job)) {
            rc = layout_job_fork(ctx, hdr, r->job);
            return rc ? rc : JS_STEP_YIELD;
        }
        if (!ready) {
            layout_job_rested(r->job);
            return JS_STEP_YIELD;
        }
        layout_job_release(r->job);
        r->job = NULL;
        r->selected = true;
        if (r->act.kind == ENGINE_POINTER_RELEASE) selecting_ends(ctx);
    }
    return r->act.kind == ENGINE_POINTER_MOVE ? caret_reveal_run(ctx, hdr, &r->reveal, r->control) : 0;
}
