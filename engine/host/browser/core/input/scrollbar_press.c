/* See scrollbar_press.h.
   Named residual. Not covered: a press held on an arrow or the track, which Chrome repeats after 250 ms, twenty times a second,
   until the thumb is under the pointer. Next diff builds: the repeat as a timer of the person's timeline, ended by the release.
   Absence shows as: one line scrolled by an arrow held down. */
#include <math.h>
#include <string.h>

#include "check.h"
#include "core/css/css_computed_value.h"
#include "core/dom/document.h"
#include "core/dom/element_scroll_position.h"
#include "core/dom/element_view.h"
#include "core/dom/node.h"
#include "core/frame/viewport.h"
#include "core/input/mouse_pointer.h"
#include "core/input/scrollbar_press.h"
#include "core/layout/flow_position.h"
#include "core/layout/replaced_element.h"
#include "core/layout/scroll_bars.h"
#include "core/layout/scroll_container.h"
#include "core/layout/used_value.h"
#include "core/paint/paint_layer_scrollable_area.h"
#include "solver/rest_unit.h"

/* MOUSE_POINTER_SCROLLBAR_HELD: which bar is held, and whether by its thumb; 0 for none. */
enum { SP_HELD = 1, SP_SIDE = 2, SP_WINDOW = 4, SP_THUMB = 8 };

/* What is under the pointer: the bar, where along it, in device pixels, and whether it is on one. `el` is NULL for the window. */
typedef struct {
    lxb_dom_element_t *el;
    lxb_dom_node_t    *doc;
    ScrollbarSet       set;
    bool               side, on_bar;
    double             along;
} SpHit;

void scrollbar_press_visit(JSContext *ctx, ScrollbarPressRun *r, JSStepVisit *v)
{
    v->tree(ctx, (void **)&r->job, NULL, 0, &layout_job_step_ops);
    scroll_manager_visit(ctx, &r->scroll, v);
}

static bool sp_in(const int frame[4], double x, double y)
{
    return x >= frame[0] && y >= frame[1] && x < frame[0] + frame[2] && y < frame[1] + frame[3];
}

/* The bars of `h->el`, or of the window over `h->doc`, and the client point (`x`, `y`) in the pixels their rectangles are in. */
static bool sp_set_ask(SpHit *h, double x, double y, double at[2])
{
    JSContext *dctx = document_active_realm_of(h->doc);
    CssPx box[4] = { css_px(0.0), css_px(0.0), viewport_icb_width(dctx), viewport_icb_height(dctx) },
          point[2] = { css_px(x), css_px(y) };
    FlowPoint o;

    if (h->el != NULL) {
        if (!element_view_layout_point_ask(h->el) || !flow_border_box_origin_ask(h->el, &o) ||
            !used_value_border_edge_ask(h->el, false, &box[2]) || !used_value_border_edge_ask(h->el, true, &box[3]))
            return false;
        box[0] = o.x;
        box[1] = o.y;
        element_view_layout_point_px(h->el, css_px(x), css_px(y), point);
    }
    if (!paint_layer_scrollbars_ask(h->el, h->doc, box, false, &h->set)) return false;
    for (int k = 0; k < 2; k++) at[k] = point[k].px * h->set.ratio - h->set.at[k];
    return true;
}

/* The bar at the client point over element `target`: the window's, which nothing of the page is over, or the target's own. */
static bool sp_hit_ask(lxb_dom_element_t *target, double x, double y, SpHit *h)
{
    CssPx w, v;
    double at[2];

    memset(h, 0, sizeof *h);
    h->doc = lxb_dom_interface_node(lxb_dom_interface_node(target)->owner_document);
    if (!scroll_bars_window_extent_ask(h->doc, false, &w) || !scroll_bars_window_extent_ask(h->doc, true, &v)) return false;
    if (x <= scroll_bars_window_leading_px(h->doc, false).px + w.px && y <= v.px) {
        if (!scroll_container_is(target) || replaced_element_is(target)) return true;
        h->el = target;
    }
    if (!sp_set_ask(h, x, y, at)) return false;
    for (int k = 0; k < 2 && !h->on_bar; k++) {
        if (!h->set.bar[k].shown || !sp_in(h->set.bar[k].frame, at[0], at[1])) continue;
        h->on_bar = true;
        h->side = k == 1;
        h->along = at[k] - h->set.bar[k].frame[k];
    }
    return true;
}

bool scrollbar_press_at_ask(lxb_dom_element_t *hit, double x, double y, bool *on_bar)
{
    SpHit h;

    if (!sp_hit_ask(hit, x, y, &h)) return false;
    *on_bar = h.on_bar;
    return true;
}

static double sp_scroll(const SpHit *h)
{
    return h->el != NULL ? element_scroll_position(h->el, h->side)
                         : viewport_window_scroll(document_active_realm_of(h->doc), h->side);
}

static void sp_begin(ScrollbarPressRun *r, const SpHit *h, ScrollGranularity by, double d)
{
    scroll_manager_begin_box(&r->scroll, h->el, h->doc, by, h->side ? 0.0 : d, h->side ? d : 0.0);
    r->scrolls = true;
}

/* Takes the bar, by its thumb where `thumb`: what a move needs is where along the bar it was taken, in 1/64 device pixels,
   and the scroll position then, in device ones. */
static void sp_take(JSContext *ctx, const SpHit *h, JSValueConst target, bool thumb, double scroll)
{
    mouse_pointer_set(ctx, MOUSE_POINTER_SCROLLBAR, target);
    mouse_pointer_set_fact(ctx, MOUSE_POINTER_SCROLLBAR_HELD,
                           SP_HELD | (h->side ? SP_SIDE : 0) | (h->el == NULL ? SP_WINDOW : 0) |
                                                                  (thumb ? SP_THUMB : 0));
    mouse_pointer_set_fact(ctx, MOUSE_POINTER_SCROLLBAR_FROM, (int32_t)floor(h->along * 64.0 + 0.5));
    mouse_pointer_set_fact(ctx, MOUSE_POINTER_SCROLLBAR_AT, (int32_t)floor(scroll * h->set.ratio + 0.5));
}

/* The scroll position the thumb's going `way` device pixels down its track takes one of `scroll` to. */
static double sp_scroll_at(const ScrollbarThumb *t, double scroll, double way)
{
    const double at = scroll * t->ratio + way * t->range / fmax(t->travel, 1.0);

    return fmin(fmax(at, t->start), t->start + t->range) / t->ratio;
}

static void sp_press(JSContext *ctx, ScrollbarPressRun *r, const SpHit *h, JSValueConst target, const EnginePointer *act)
{
    const Scrollbar *b = &h->set.bar[h->side];
    const ScrollbarParts *p = &b->parts;
    const double from = p->track_at, scroll = sp_scroll(h);
    const bool jumps = act->button == 1 || (act->button == 0 && (act->modifiers & ENGINE_KEY_SHIFT) != 0);
    double thumb;

    if (act->button != 0 && !jumps) return;
    sp_take(ctx, h, target, false, scroll);
    if (h->along < p->before || h->along >= p->length - p->after) {
        if (act->button == 0) sp_begin(r, h, SCROLL_BY_LINE, h->along < p->before ? -1.0 : 1.0);
        return;
    }
    /* A page's own track may leave room beside itself. */
    if (p->thumb == 0 || h->along < from || h->along >= from + p->track) return;
    thumb = from + scrollbar_thumb_offset(&b->thumb, scroll);
    if (jumps) {
        /* ScrollbarController::GetScrollDistanceForAbsoluteJump, by whole pixels of the track. */
        const double way = h->along - p->thumb / 2.0 - thumb,
                     to = sp_scroll_at(&b->thumb, scroll, copysign(floor(fabs(way) + 0.5), way));

        sp_take(ctx, h, target, true, to);
        sp_begin(r, h, SCROLL_BY_PIXEL, to - scroll);
    } else if (h->along >= thumb && h->along < thumb + p->thumb) {
        sp_take(ctx, h, target, true, scroll);
    } else {
        sp_begin(r, h, SCROLL_BY_PAGE, h->along < thumb ? -1.0 : 1.0);
    }
}

static void sp_move(JSContext *ctx, ScrollbarPressRun *r, const SpHit *h)
{
    const ScrollbarThumb *t = &h->set.bar[h->side].thumb;
    const double way = h->along - mouse_pointer_fact(ctx, MOUSE_POINTER_SCROLLBAR_FROM) / 64.0;

    if (!h->set.bar[h->side].shown || t->range <= 0.0 || t->travel <= 0.0) return;
    sp_begin(r, h, SCROLL_BY_PIXEL,
             sp_scroll_at(t, mouse_pointer_fact(ctx, MOUSE_POINTER_SCROLLBAR_AT) / t->ratio, way) - sp_scroll(h));
}

/* `held` is the bar of a drag's move, and 0 for a press. */
static int sp_run(JSContext *ctx, JSStepHdr *hdr, ScrollbarPressRun *r, JSValueConst target, const EnginePointer *act, int held)
{
    lxb_dom_element_t *el = lxb_dom_interface_element(node_of(target));
    LayoutJobDrive d;
    SpHit h;
    double at[2];
    bool done;
    int rc;

    if (r->scrolls) {
        if ((rc = scroll_manager_run(ctx, hdr, &r->scroll))) return rc;
        r->scrolls = false;
        return 0;
    }
    r->on_bar = false;
    if (r->job == NULL) r->job = layout_job_take();
    if ((rc = layout_job_fork(ctx, hdr, r->job))) return rc;
    rest_unit_begin(REST_UNIT_LAYOUT_WORK);
    layout_job_enter(r->job);
    done = layout_job_drive_begin_resting(&d) && element_view_box_tests_ask(lxb_dom_interface_node(el));
    if (done && held == 0) {
        done = sp_hit_ask(el, act->client_x, act->client_y, &h);
    } else if (done) {
        memset(&h, 0, sizeof h);
        h.doc = lxb_dom_interface_node(lxb_dom_interface_node(el)->owner_document);
        h.side = (held & SP_SIDE) != 0;
        h.el = held & SP_WINDOW ? NULL : el;
        if (h.el == NULL || (element_view_has_box(lxb_dom_interface_node(el)) && scroll_container_is(el))) {
            done = sp_set_ask(&h, act->client_x, act->client_y, at);
            if (done) h.along = at[h.side] - h.set.bar[h.side].frame[h.side];
        }
    }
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
    r->on_bar = h.on_bar;
    if (held != 0) sp_move(ctx, r, &h);
    else if (h.on_bar) sp_press(ctx, r, &h, target, act);
    return r->scrolls ? JS_STEP_YIELD : 0;
}

bool scrollbar_press_holding(JSContext *ctx)
{
    JSValue el;
    bool yes;

    if (mouse_pointer_fact(ctx, MOUSE_POINTER_SCROLLBAR_HELD) == 0) return false;
    el = scrollbar_press_target(ctx);
    yes = !JS_IsNull(el);
    JS_FreeValue(ctx, el);
    return yes;
}

JSValue scrollbar_press_target(JSContext *ctx) { return mouse_pointer_get(ctx, MOUSE_POINTER_SCROLLBAR); }

int scrollbar_press_run(JSContext *ctx, JSStepHdr *hdr, ScrollbarPressRun *r, JSValueConst target, const EnginePointer *act)
{
    if (!node_is_connected(node_of(target))) return 0;
    return sp_run(ctx, hdr, r, target, act, 0);
}

int scrollbar_press_move_run(JSContext *ctx, JSStepHdr *hdr, ScrollbarPressRun *r, const EnginePointer *act)
{
    JSValue el = scrollbar_press_target(ctx);
    const int held = mouse_pointer_fact(ctx, MOUSE_POINTER_SCROLLBAR_HELD);
    const int rc = JS_IsNull(el) || !(held & SP_THUMB) || !node_is_connected(node_of(el))
                       ? 0 : sp_run(ctx, hdr, r, el, act, held);

    JS_FreeValue(ctx, el);
    return rc;
}

void scrollbar_press_end(JSContext *ctx)
{
    if (mouse_pointer_fact(ctx, MOUSE_POINTER_SCROLLBAR_HELD) == 0) return;
    mouse_pointer_set(ctx, MOUSE_POINTER_SCROLLBAR, JS_NULL);
    mouse_pointer_set_fact(ctx, MOUSE_POINTER_SCROLLBAR_HELD, 0);
}
