/* css-grid-1 §10.3 "Inline-axis Alignment: the justify-self and justify-items properties" and §10.4
 * "Block-axis Alignment: the align-self and align-items properties": where a grid item's margin box sits in its
 * grid area, by css-align-3 §6.1's self-alignment and §4.1's positional keywords. */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_GRID_ITEM_ALIGNMENT_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_GRID_ITEM_ALIGNMENT_H
#include <stdbool.h>
#include <lexbor/dom/dom.h>
#include "core/css/css_length.h"

/* The offset of `item`'s margin box from the start of its grid area of extent `area`, on the block axis when
   `vertical` and the inline axis otherwise, asked under a step machine's resting drive: false ("not yet") with
   `*out` unwritten when the item's size was deferred. `item` is a grid item of `container`. */
bool grid_item_self_alignment_offset_ask(lxb_dom_element_t *container, lxb_dom_element_t *item, CssPx area,
                                         bool vertical, CssPx *out);

/* css-grid-1 §9.2 "With a Grid Container as Parent" for `child`, an absolutely positioned box-tree child of
   `container`, on the vertical axis when `vertical`: where its margin box sits "as if it were the sole grid item
   in a grid area", by its resolved `align-self` or `justify-self`, as the share of the free space before it on
   the physical axis (0 at the left or top edge, 0.5 centred, 1 at the right or bottom one), overflow alignment
   ignored as css-position-3 §3.5.1 says. */
double grid_item_static_share(lxb_dom_element_t *container, lxb_dom_element_t *child, bool vertical);

/* The same for css-grid-1 §6's anonymous item of `container`, whose `justify-self` and `align-self` are the initial
   `auto`, with a margin box of extent `extent` on the axis; and whether that alignment stretches it to its area. */
CssPx grid_anonymous_item_alignment_offset(lxb_dom_element_t *container, CssPx area, CssPx extent, bool vertical);
bool grid_anonymous_item_stretches(lxb_dom_element_t *container, bool vertical);

#endif
