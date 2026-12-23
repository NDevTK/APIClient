/* The scroll bars a scroll container has, and the room they take from it: css-overflow-3 §5.1 "Scrollbar Contributions to
 * Sizing", as Chrome 159.0.8154.112 shows them on desktop Linux, classic bars "between the padding area and the border
 * area", the vertical one on the left where the container's `direction` is `rtl`.
 *
 * Whether an `overflow: auto` container has one is found by laying its content out: "UAs must start with the assumption that no
 * scrollbars are needed, and recalculate sizes if it turns out they are". The bar the content went past the edge for narrows it,
 * which may take it past the other edge. Bars are only added, so it ends in three layouts at most. It is a question of the layout
 * job (LAYOUT_Q_SCROLL_BARS), and a layout made in finding out is the content's own wherever the container turns out to have the
 * bars it was made with (core/layout/sizing_context.h).
 *
 * The first to be tried are those of the container's last layout, which the flow keeps, and for the window's first one down its
 * side: Blink's scrollable area holds them from one layout to the next, so a bar stays while the content passes the edge beside
 * it, though it might not without (fixture/scrollbarkept.h).
 *
 * The lengths carry no fact of the window's size for a bar that is there because the content is longer than the window. */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_SCROLL_BARS_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_SCROLL_BARS_H

#include <stdbool.h>

#include <lexbor/dom/dom.h>

#include "core/css/css_length.h"
#include "core/layout/layout_question.h"
#include "quickjs.h"

/* Whether `el` has the bar down its `side`, or the one along its bottom; none for a box that is no scroll container. And the
   same of the window over `doc`, which the overflow of the root element or of `body` gives it
   (core/layout/scroll_container.h). False ("not yet") while a layout it depends on is deferred. */
bool scroll_bar_ask(lxb_dom_element_t *el, bool side, bool *out);
bool scroll_bar_window_ask(lxb_dom_node_t *doc, bool side, bool *out);
/* The room they take on one axis, with the gutters `scrollbar-gutter` keeps at the sides, and what of it is before the content:
   the vertical bar's under `rtl`, and one gutter of `both-edges`.
   Named residual. Not covered: Chrome 159.0.8154.112 leaves a gutter with no bar out of what the box scrolls by, and the end of
   its content under it. Next diff builds: that range beside the scrolling area's. Absence shows as: a box with a `stable` gutter and
   content wider than itself whose largest `scrollLeft` is 15 past Chrome's. */
bool scroll_bars_room_ask(lxb_dom_element_t *el, bool vertical, CssPx *out);
CssPx scroll_bars_px(lxb_dom_element_t *el, bool vertical);
CssPx scroll_bars_leading_px(lxb_dom_element_t *el, bool vertical);
bool scroll_bars_leading_ask(lxb_dom_element_t *el);
/* The window's extent on one axis less its bars and gutters: the initial containing block layout is in, which begins `leading`
   from the window's edge. And less its bars alone, which is what Chrome 159.0.8154.112 answers `clientWidth` and
   `visualViewport.width` by. */
CssPx scroll_bars_window_leading_px(lxb_dom_node_t *doc, bool vertical);
bool scroll_bars_window_client_ask(lxb_dom_node_t *doc, bool vertical, CssPx *out);
bool scroll_bars_window_extent_ask(lxb_dom_node_t *doc, bool vertical, CssPx *out);
CssPx scroll_bars_window_extent_px(lxb_dom_node_t *doc, bool vertical);

/* The element whose `scrollbar-width`, `scrollbar-color` and `color-scheme` the bars of `el` have, or with NULL those of the
   window over `doc`: itself, or the root (css-scrollbars-1 §2 and §3). NULL for a window over no box. */
lxb_dom_element_t *scroll_bars_style_of(lxb_dom_element_t *el, lxb_dom_node_t *doc);

/* The element whose rules draw those bars, NULL where they are the platform's (core/layout/custom_scrollbar.h). */
lxb_dom_element_t *scroll_bars_custom_source(lxb_dom_element_t *el, lxb_dom_node_t *doc);

/* The bars `overflow: scroll` alone gives, and the room they and any gutter take: what a box adds to its container's
   measurement of it, which Blink makes before it knows whether an `auto` box needs a bar. */
CssPx scroll_bars_forced_px(lxb_dom_element_t *el, bool vertical);

/* The same of the window, by the root element's own `overflow` and gutters: Chrome 159.0.8154.112 leaves `vw` whole beside
   the bars `body`'s gives. */
CssPx scroll_bars_window_forced_px(lxb_dom_node_t *doc, bool vertical);

/* An `auto` container's own content height is measured in a trial with no bar down its side: a box as high as its content
   needs none, and one held to less is that high whatever the measurement. `begin` enters it with `room` what the one along
   the bottom adds to it, and `end` leaves it, in the frame that began it. False is "not yet", with
   none entered. */
typedef struct { CssPx room; uint32_t outer; bool entered; } ScrollBarsMeasure;
bool scroll_bars_measure_begin(ScrollBarsMeasure *m, lxb_dom_element_t *el);
void scroll_bars_measure_end(ScrollBarsMeasure *m);

/* Whether the current context finds out the bars of `el`, a question the computation asks. */
bool scroll_bars_are_tried(lxb_dom_element_t *el);

/* The body of LAYOUT_Q_SCROLL_BARS (core/layout/layout_job.h's LayoutBody). */
bool scroll_bars_question_run(LayoutQuestion q, LayoutAnswer *a);
/* The bar a LAYOUT_Q_SCROLL_BARS asked of is there or not after a layout: written on the running flow, read by its next layout. */
void scroll_bars_keep(LayoutQuestion q, bool has);
void scroll_bars_init(JSContext *ctx);
void scroll_bars_free(JSRuntime *rt);
/* What the job has found of one bar of `of`, an element or a document's node, in the current context; false where it has not. And
   what finding it took to who reads an answer that holds on it (core/layout/layout_job.h). */
bool scroll_bars_found(const lxb_dom_node_t *of, bool side, bool *has);
void scroll_bars_rest_on(const lxb_dom_node_t *of, bool side);

#endif
