/* See element_resize.h. Chrome 159.0.8154.112's sizes are whole pixels: the box's size as the drag began, moved by the pointer's
   whole pixels, no smaller than the corner itself, and written without the borders and paddings `box-sizing` leaves out.
   Named residual. Not covered: a corner a positioned descendant covers, which Chrome puts above it. Next diff builds: the hit
   test of a scroll container's own corner before its contents. Absence shows as: a drag that selects the text over it. */
#include <math.h>
#include <stdio.h>

#include "check.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_style_declaration.h"
#include "core/dom/element_view.h"
#include "core/dom/flat_tree.h"
#include "core/dom/node.h"
#include "core/input/element_resize.h"
#include "core/input/mouse_pointer.h"
#include "core/layout/box_resizer.h"
#include "core/layout/flow_position.h"
#include "core/layout/scroll_container.h"
#include "core/layout/used_value.h"
#include "solver/rest_unit.h"

void element_resize_visit(JSContext *ctx, ElementResizeRun *r, JSStepVisit *v)
{
    v->tree(ctx, (void **)&r->job, NULL, 0, &layout_job_step_ops);
}

/* The border box of `el` in layout coordinates and the client point (`x`, `y`) in the same, asked. */
static bool er_geometry_ask(lxb_dom_element_t *el, double x, double y, CssPx rect[4], double at[2])
{
    FlowPoint o;
    CssPx point[2];

    if (!element_view_layout_point_ask(el) || !flow_border_box_origin_ask(el, &o) ||
        !used_value_border_edge_ask(el, false, &rect[2]) || !used_value_border_edge_ask(el, true, &rect[3]))
        return false;
    rect[0] = o.x;
    rect[1] = o.y;
    element_view_layout_point_px(el, css_px(floor(x)), css_px(floor(y)), point);
    at[0] = point[0].px;
    at[1] = point[1].px;
    return true;
}

bool element_resize_at_ask(lxb_dom_element_t *hit, double x, double y, lxb_dom_element_t **out)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(hit);
    BoxResizerAxes axes = { false, false };
    CssPx rect[4];
    double at[2], left, top;

    *out = NULL;
    for (; n != NULL && n->type == LXB_DOM_NODE_TYPE_ELEMENT; n = flat_tree_parent(n)) {
        axes = box_resizer_axes(lxb_dom_interface_element(n));
        if (axes.horizontal || axes.vertical || scroll_container_is(lxb_dom_interface_element(n))) break;
    }
    if (!axes.horizontal && !axes.vertical) return true;
    if (!er_geometry_ask(lxb_dom_interface_element(n), x, y, rect, at)) return false;
    box_resizer_corner(lxb_dom_interface_element(n), rect, &left, &top);
    if (at[0] >= left && at[0] < left + BOX_RESIZER_SIZE && at[1] >= top && at[1] < top + BOX_RESIZER_SIZE)
        *out = lxb_dom_interface_element(n);
    return true;
}

/* ---- the drag's record ----------------------------------------------------------------------------------------- */

/* What is added to the pointer's place for the box's size, in 1/64 px: a drag keeps the origin the box had as it began. */
#define ER_UNITS 64.0

bool element_resize_running(JSContext *ctx)
{
    JSValue el = mouse_pointer_get(ctx, MOUSE_POINTER_RESIZING);
    const bool yes = !JS_IsNull(el);

    JS_FreeValue(ctx, el);
    return yes;
}

void element_resize_end(JSContext *ctx) { mouse_pointer_set(ctx, MOUSE_POINTER_RESIZING, JS_NULL); }

static double er_round(double v) { return floor(v + 0.5); }

/* What a run's layout answered, applied once no arm of it was declined: the box taken and the drag's two numbers, or its new
   declared size on each axis written. */
typedef struct {
    lxb_dom_element_t *el;
    double x, y;
    bool horizontal, vertical;
} ErAnswer;

static bool er_begin_ask(lxb_dom_element_t *hit, double x, double y, ErAnswer *a)
{
    CssPx rect[4];
    double at[2], from;
    bool on_left;

    if (!element_resize_at_ask(hit, x, y, &a->el)) return false;
    if (a->el == NULL) return true;
    if (!er_geometry_ask(a->el, x, y, rect, at)) return false;
    on_left = box_resizer_on_left(a->el);
    from = er_round(on_left ? rect[0].px + rect[2].px - at[0] : at[0] - rect[0].px);
    a->x = (on_left ? rect[0].px + rect[2].px : -rect[0].px) + rect[2].px - from;
    a->y = rect[3].px - er_round(at[1] - rect[1].px) - rect[1].px;
    return true;
}

/* The borders and paddings `box-sizing: content-box` leaves out of a declared size. */
static bool er_edges_ask(lxb_dom_element_t *el, bool vertical, double *out)
{
    CssPx content, edge;

    *out = 0.0;
    if (css_computed_keyword_is(el, "box-sizing", CSS_KEYWORD_BORDER_BOX)) return true;
    if (!used_value_content_ask(el, vertical, &content) || !used_value_border_edge_ask(el, vertical, &edge)) return false;
    *out = edge.px - content.px;
    return true;
}

static bool er_move_ask(JSContext *ctx, lxb_dom_element_t *el, double x, double y, ErAnswer *a)
{
    const BoxResizerAxes axes = box_resizer_axes(el);
    CssPx rect[4];
    double at[2], edges[2];

    if (!axes.horizontal && !axes.vertical) return true;
    if (!er_geometry_ask(el, x, y, rect, at) || !er_edges_ask(el, false, &edges[0]) || !er_edges_ask(el, true, &edges[1]))
        return false;
    a->x = mouse_pointer_fact(ctx, MOUSE_POINTER_RESIZE_X) / ER_UNITS + (box_resizer_on_left(el) ? -at[0] : at[0]);
    a->y = mouse_pointer_fact(ctx, MOUSE_POINTER_RESIZE_Y) / ER_UNITS + at[1];
    a->x = fmax(er_round(a->x), BOX_RESIZER_SIZE);
    a->y = fmax(er_round(a->y), BOX_RESIZER_SIZE);
    a->horizontal = axes.horizontal && a->x != rect[2].px;
    a->vertical = axes.vertical && a->y != rect[3].px;
    a->x = er_round(a->x - edges[0]);
    a->y = er_round(a->y - edges[1]);
    return true;
}

static void er_write(JSContext *ctx, JSValueConst el, const char *property, double size)
{
    char text[32];

    snprintf(text, sizeof text, "%.0fpx", size);
    cssom_set_inline_property(ctx, el, property, text);
}

/* `target` pressed at, or the box moved with, the client point, under a resting drive of the run's own job. */
static int er_run(JSContext *ctx, JSStepHdr *hdr, ElementResizeRun *r, JSValueConst target, double x, double y, bool press)
{
    lxb_dom_element_t *el = lxb_dom_interface_element(node_of(target));
    ErAnswer a = { 0 };
    LayoutJobDrive d;
    bool done;
    int rc;

    if (r->job == NULL) r->job = layout_job_take();
    if ((rc = layout_job_fork(ctx, hdr, r->job))) return rc;
    rest_unit_begin(REST_UNIT_LAYOUT_WORK);
    layout_job_enter(r->job);
    done = layout_job_drive_begin_resting(&d) && element_view_box_tests_ask(lxb_dom_interface_node(el)) &&
           (press ? er_begin_ask(el, x, y, &a) : er_move_ask(ctx, el, x, y, &a));
    layout_job_drive_end(&d);
    layout_job_leave(r->job);
    rest_unit_end();
    if (layout_job_declined(r->job)) {
        rc = layout_job_fork(ctx, hdr, r->job);
        return rc ? rc : JS_STEP_YIELD;
    }
    if (!done) {
        layout_job_rested(r->job);
        return JS_STEP_YIELD;
    }
    layout_job_release(r->job);
    r->job = NULL;
    if (press && a.el != NULL) {
        JSValue v = node_wrap(ctx, lxb_dom_interface_node(a.el));

        mouse_pointer_set_fact(ctx, MOUSE_POINTER_RESIZE_X, (int32_t)er_round(a.x * ER_UNITS));
        mouse_pointer_set_fact(ctx, MOUSE_POINTER_RESIZE_Y, (int32_t)er_round(a.y * ER_UNITS));
        mouse_pointer_set(ctx, MOUSE_POINTER_RESIZING, v);
        JS_FreeValue(ctx, v);
    }
    if (!press && a.horizontal) er_write(ctx, target, "width", a.x);
    if (!press && a.vertical) er_write(ctx, target, "height", a.y);
    return 0;
}

int element_resize_press_run(JSContext *ctx, JSStepHdr *hdr, ElementResizeRun *r, JSValueConst target, double x, double y)
{
    if (!node_is_connected(node_of(target))) return 0;
    return er_run(ctx, hdr, r, target, x, y, true);
}

int element_resize_move_run(JSContext *ctx, JSStepHdr *hdr, ElementResizeRun *r, double x, double y)
{
    JSValue el = mouse_pointer_get(ctx, MOUSE_POINTER_RESIZING);
    const int rc = JS_IsNull(el) || !node_is_connected(node_of(el)) ? 0 : er_run(ctx, hdr, r, el, x, y, false);

    JS_FreeValue(ctx, el);
    return rc;
}
