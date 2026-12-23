/* The scroll bars a scroll container has; see scroll_bars.h. */
#include <math.h>
#include <stdbool.h>
#include <string.h>

#include <lexbor/dom/dom.h>

#include "check.h"
#include "quickjs.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_length.h"
#include "core/css/css_style_declaration.h"
#include "core/dom/document.h"
#include "core/dom/element_view.h"
#include "core/frame/viewport.h"
#include "core/layout/block_flow.h"
#include "core/layout/layout_job.h"
#include "core/layout/replaced_element.h"
#include "core/layout/scroll_bars.h"
#include "core/layout/scroll_container.h"
#include "core/layout/scrolling_area.h"
#include "core/layout/sizing_context.h"
#include "core/layout/used_value.h"
#include "core/paint/native_theme.h"

/* The question's parameters: the bars of the element; the bar along its bottom that its content measured with none calls for; and
   the bars of the window over its document, whose root element it is. */
enum { SB_FOUND = 1, SB_MEASURED, SB_WINDOW };

/* Which bars the style settles, and which are left to the content. */
typedef struct { ScrollBars has, asks; } SbStyle;

static void sb_axis(CssKeyword overflow, bool visible_asks, bool *has, bool *asks)
{
    *has = overflow == CSS_KEYWORD_SCROLL;
    *asks = overflow == CSS_KEYWORD_AUTO || (visible_asks && overflow == CSS_KEYWORD_VISIBLE);
}

/* `from`'s overflow, on a box of its own or, with `window`, on the window: css-overflow-3 §3.1.4 "Overflow Viewport Propagation":
   "If visible is applied to the viewport, it must be interpreted as auto. If clip is applied to the viewport, it must be
   interpreted as hidden." */
static SbStyle sb_style(lxb_dom_element_t *from, bool window)
{
    SbStyle s;

    memset(&s, 0, sizeof s);
    /* css-scrollbars-1 §3 "Scrollbar Thickness: the scrollbar-width property". */
    if (css_computed_keyword_is(from, "scrollbar-width", CSS_KEYWORD_NONE)) return s;
    sb_axis(css_computed_keyword(from, "overflow-x"), window, &s.has.x, &s.asks.x);
    sb_axis(css_computed_keyword(from, "overflow-y"), window, &s.has.y, &s.asks.y);
    return s;
}

/* The element whose overflow and scrollbar properties the window over `doc` takes, NULL for none. */
static lxb_dom_element_t *sb_window_from(lxb_dom_node_t *doc)
{
    lxb_dom_node_t *root = document_document_element_of(doc), *body = document_body_of(doc);

    if (root == NULL || !element_view_has_box(root)) return NULL;
    return lxb_dom_interface_element(body != NULL && scroll_container_propagates_overflow_to_viewport(lxb_dom_interface_element(body))
                                         ? body : root);
}

static bool sb_is_container(lxb_dom_element_t *el) { return scroll_container_is(el) && !replaced_element_is(el); }

/* ---- the question ------------------------------------------------------------------------------------------ */

static bool sb_question_ask(lxb_dom_element_t *el, unsigned code, ScrollBars *out)
{
    LayoutQuestion q = layout_question(LAYOUT_Q_SCROLL_BARS, el, code);
    LayoutAnswer a;

    LAYOUT_QUESTION_REPEAT_CHECK(q,
        "Finding a container's scroll bars asked for the same bars outside the trial that finds them. The read that asked is of the "
        "content laid out for something other than the container's own box: make it in the trial scroll_bars_measure_begin enters.");
    if (!layout_job_ask(q, &a)) return false;
    *out = a.scroll_bars;
    return true;
}

/* Whether the content goes past the edge on one axis in the current trial, by whole device pixels as Chrome tells.
   Named residual. Not covered: a box narrower than its own side bar, whose padding box is below zero wide, where Chrome
   159.0.8154.112 gives the bottom bar too. Next diff builds: the padding box's extent before its floor. Absence shows as: a
   14px wide `overflow: auto` box over tall content with a `clientHeight` 15px greater than Chrome's. */
static bool sb_exceeds_ask(lxb_dom_element_t *el, lxb_dom_node_t *doc, bool vertical, bool *out)
{
    const double ratio = viewport_device_pixel_ratio(document_active_realm_of(lxb_dom_interface_node(lxb_dom_interface_node(el)->owner_document)));
    CssPx area, room;

    if (doc != NULL ? !scrolling_area_viewport_ask(doc, vertical, &area) || !scroll_bars_window_extent_ask(doc, vertical, &room)
                    : !scrolling_area_element_ask(el, vertical, &area) || !used_value_padding_edge_ask(el, vertical, &room))
        return false;
    *out = floor(area.px * ratio + 0.5) > floor(room.px * ratio + 0.5);
    return true;
}

bool scroll_bars_question_run(LayoutQuestion q, LayoutAnswer *a)
{
    lxb_dom_node_t *doc = q.code == SB_WINDOW ? lxb_dom_interface_node(lxb_dom_interface_node(q.element)->owner_document) : NULL;
    const lxb_dom_node_t *of = doc != NULL ? doc : lxb_dom_interface_node(q.element);
    const SbStyle style = sb_style(doc != NULL ? sb_window_from(doc) : q.element, doc != NULL);
    ScrollBars bars = style.has;

    for (;;) {
        const SizingContext outer = sizing_context_try(of, bars.x, bars.y);
        bool x = false, y = false;
        const bool ready = (q.code == SB_MEASURED || !style.asks.y || bars.y || sb_exceeds_ask(q.element, doc, true, &y)) &&
                           (!style.asks.x || bars.x || sb_exceeds_ask(q.element, doc, false, &x));

        sizing_context_try_end(of, bars.x, bars.y, outer);
        if (!ready) return false;
        bars.x = bars.x || x;
        bars.y = bars.y || y;
        if (q.code == SB_MEASURED || (!x && !y)) break;
    }
    a->scroll_bars = bars;
    return true;
}

bool scroll_bars_found(const lxb_dom_node_t *of, bool *x, bool *y)
{
    const bool window = of->type == LXB_DOM_NODE_TYPE_DOCUMENT;
    lxb_dom_node_t *root = window ? document_document_element_of((lxb_dom_node_t *)of) : NULL;
    ScrollBars b;

    if (window && root == NULL) return false;
    if (!layout_job_found_bars(layout_question(LAYOUT_Q_SCROLL_BARS, lxb_dom_interface_element(window ? root : (lxb_dom_node_t *)of),
                                               window ? SB_WINDOW : SB_FOUND), &b))
        return false;
    *x = b.x;
    *y = b.y;
    return true;
}

/* ---- what is asked of them ---------------------------------------------------------------------------------- */

/* The bars of `of` under `style`: those it is tried with, or found. */
static bool sb_ask(const lxb_dom_node_t *of, lxb_dom_element_t *el, unsigned code, const SbStyle *style, ScrollBars *out)
{
    *out = style->has;
    if (!style->asks.x && !style->asks.y) return true;
    if (!sizing_context_tried(of, &out->x, &out->y) && !sb_question_ask(el, code, out)) return false;
    sizing_context_bars_read(of, out->x, out->y);
    return true;
}

bool scroll_bars_ask(lxb_dom_element_t *el, ScrollBars *out)
{
    SbStyle style;

    memset(out, 0, sizeof *out);
    if (!sb_is_container(el)) return true;
    style = sb_style(el, false);
    return sb_ask(lxb_dom_interface_node(el), el, SB_FOUND, &style, out);
}

bool scroll_bars_window_ask(lxb_dom_node_t *doc, ScrollBars *out)
{
    lxb_dom_element_t *from = sb_window_from(doc);
    SbStyle style;

    memset(out, 0, sizeof *out);
    if (from == NULL) return true;
    style = sb_style(from, true);
    return sb_ask(doc, lxb_dom_interface_element(document_document_element_of(doc)), SB_WINDOW, &style, out);
}

/* The thickness of the bars `from`'s style asks for. */
static CssPx sb_thickness(lxb_dom_element_t *from)
{
    CssPx w, h;

    native_theme_part_size(css_computed_keyword_is(from, "scrollbar-width", CSS_KEYWORD_THIN)
                               ? NATIVE_THEME_PART_SCROLLBAR_VERTICAL_TRACK_THIN : NATIVE_THEME_PART_SCROLLBAR_VERTICAL_TRACK, &w, &h);
    return w;
}

CssPx scroll_bars_px(lxb_dom_element_t *el, bool vertical)
{
    ScrollBars b;

    LAYOUT_READ(scroll_bars_ask(el, &b));
    return (vertical ? b.x : b.y) ? sb_thickness(el) : css_px(0.0);
}

CssPx scroll_bars_leading_px(lxb_dom_element_t *el, bool vertical)
{
    return !vertical && sb_is_container(el) && css_computed_keyword_is(el, "direction", CSS_KEYWORD_RTL) ? scroll_bars_px(el, false)
                                                                                                        : css_px(0.0);
}

CssPx scroll_bars_forced_px(lxb_dom_element_t *el, bool vertical)
{
    SbStyle style;

    if (!sb_is_container(el)) return css_px(0.0);
    style = sb_style(el, false);
    return (vertical ? style.has.x : style.has.y) ? sb_thickness(el) : css_px(0.0);
}

CssPx scroll_bars_window_forced_px(lxb_dom_node_t *doc, bool vertical)
{
    lxb_dom_node_t *root = document_document_element_of(doc);
    SbStyle style;

    if (root == NULL || !element_view_has_box(root)) return css_px(0.0);
    style = sb_style(lxb_dom_interface_element(root), true);
    return (vertical ? style.has.x : style.has.y) ? sb_thickness(lxb_dom_interface_element(root)) : css_px(0.0);
}

bool scroll_bars_window_extent_ask(lxb_dom_node_t *doc, bool vertical, CssPx *out)
{
    JSContext *dctx = document_active_realm_of(doc);
    ScrollBars b;

    if (!scroll_bars_window_ask(doc, &b)) return false;
    *out = vertical ? viewport_icb_height(dctx) : viewport_icb_width(dctx);
    if (vertical ? b.x : b.y) *out = css_px_max(css_px_sub(*out, sb_thickness(sb_window_from(doc))), css_px(0.0));
    return true;
}

CssPx scroll_bars_window_extent_px(lxb_dom_node_t *doc, bool vertical)
{
    CssPx out;

    LAYOUT_READ(scroll_bars_window_extent_ask(doc, vertical, &out));
    return out;
}

bool scroll_bars_measure_begin(ScrollBarsMeasure *m, lxb_dom_element_t *el)
{
    const lxb_dom_node_t *of = lxb_dom_interface_node(el);
    SbStyle style;

    memset(m, 0, sizeof *m);
    m->el = el;
    m->room = css_px(0.0);
    if (!sb_is_container(el)) return true;
    style = sb_style(el, false);
    m->bars = style.has;
    if (style.asks.x || style.asks.y) {
        if (sizing_context_tried(of, &m->bars.x, &m->bars.y)) {
            sizing_context_bars_read(of, m->bars.x, m->bars.y);
        } else {
            if (style.asks.x && !sb_question_ask(el, SB_MEASURED, &m->bars)) return false;
            m->outer = sizing_context_try(of, m->bars.x, m->bars.y);
            m->entered = true;
        }
    }
    if (m->bars.x) m->room = sb_thickness(el);
    return true;
}

void scroll_bars_measure_end(ScrollBarsMeasure *m)
{
    if (m->entered) sizing_context_try_end(lxb_dom_interface_node(m->el), m->bars.x, m->bars.y, m->outer);
}
