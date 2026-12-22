/* css-grid-1 §6 "Grid Items"' anonymous block container grid item: "each child text sequence is wrapped in an anonymous
 * block container grid item". It has no element, its non-inherited properties are initial (CSS 2.2 §9.2.1.1 "Anonymous
 * block boxes"), and it holds line boxes only, so its sizes are its sequence's and its box is its margin box.
 * `item` is the sequence's first text node, as core/layout/grid_placement.h names an item. Every ask is made under a
 * step machine's resting drive (core/layout/layout_job.h): false is "not yet", with the outputs unwritten. */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_GRID_ANONYMOUS_ITEM_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_GRID_ANONYMOUS_ITEM_H

#include <stdbool.h>

#include <lexbor/dom/dom.h>

#include "core/css/css_length.h"
#include "core/layout/intrinsic_size.h"

/* css-sizing-3 §5.1's min-content and max-content inline sizes, which are its contributions to its column. */
bool grid_anonymous_item_inline_sizes_ask(lxb_dom_element_t *container, lxb_dom_node_t *item,
                                          IntrinsicInlineSizes *out);
/* Its line boxes' height at its used width in its sized columns, which is its contribution to its row (css-grid-1 §11
   sizes the columns first). */
bool grid_anonymous_item_height_ask(lxb_dom_element_t *container, lxb_dom_node_t *item, CssPx *out);
/* The distance from its top to its first line box's baseline at that width. */
bool grid_anonymous_item_first_baseline_ask(lxb_dom_element_t *container, lxb_dom_node_t *item, CssPx *out);
/* Its box: its top-left corner from `container`'s content-box origin and its extents, over both sized axes, aligned in
   its grid area (core/layout/grid_item_alignment.h). */
bool grid_anonymous_item_box_ask(lxb_dom_element_t *container, lxb_dom_node_t *item, CssPx *x, CssPx *y, CssPx *w,
                                 CssPx *h);

#endif
