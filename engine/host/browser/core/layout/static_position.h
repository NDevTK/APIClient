/* css-position-3 §3.5.3 "Calculating the Static Position and the “Static-Position Rectangle”": for an absolutely
 * positioned box whose two insets on an axis are `auto`, the edge of its margin box that §3.5.1 "Resolving auto
 * Insets" puts at its static position, and, where its static-position containing block is a flex or grid
 * container, the rectangle that position is aligned in. A block container's static position is CSS 2.1
 * §10.3.7's and §10.6.4's, which core/layout/block_flow.h and core/layout/line_box.h derive; the position itself
 * is core/layout/flow_position.h's. Every axis is physical (horizontal-tb). */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_STATIC_POSITION_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_STATIC_POSITION_H

#include <stdbool.h>

#include <lexbor/dom/dom.h>

#include "core/css/css_length.h"

/* §3.5.1's three arms, physical: the box's left or top margin edge is at the static position (`BEFORE`), its
   margin box is centred on it, or its right or bottom margin edge is at it (`AFTER`). */
typedef enum {
    STATIC_POSITION_BEFORE = 0,
    STATIC_POSITION_CENTER,
    STATIC_POSITION_AFTER
} StaticPositionEdge;

/* The edge for absolutely positioned `el` on the vertical axis when `vertical`. Under a block container it is
   CSS 2.1 §10.3.7's: `AFTER` on the inline axis where the static-position containing block is `rtl`, `BEFORE`
   otherwise. Under a flex or grid container it is the alignment css-flexbox-1 §4.1 or css-grid-1 §9.2 gives a
   sole item. */
StaticPositionEdge static_position_edge(lxb_dom_element_t *el, bool vertical);

/* The static-position rectangle of `el`, whose static-position containing block `spcb` is a flex or grid
   container, on one axis: its low (left or top) edge `*lo` and its extent `*extent`, `*lo` measured from
   `spcb`'s border-box edge. It is the content box, except that a grid container which is also `el`'s
   containing block gives the grid area of `el`'s placement properties. Asked under a step machine's resting
   drive: false ("not yet") with both unwritten when `spcb`'s size was deferred. */
bool static_position_rect_ask(lxb_dom_element_t *el, lxb_dom_element_t *spcb, bool vertical, CssPx *lo,
                              CssPx *extent);

#endif
