/* css-flexbox-1 §4 "Flex Items": the edges a flex or grid container reads for one of its element items.
 *
 * "In the case of flex items with display: table, the table wrapper box becomes the flex item", and "the flex
 * item's final size is calculated by performing layout as if the distance between the table wrapper box's
 * edges and the table box's content edges were all part of the table box's border+padding area, and the table
 * box were the flex item". css-tables-3 §2.2.1 "Fixup Algorithm" generates that wrapper for grid items too, so
 * the grid algorithm reads the same edges. For any other item the distance is zero and the edges are the
 * element's own. */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_ITEM_EDGES_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_ITEM_EDGES_H

#include <stdbool.h>

#include <lexbor/dom/dom.h>

#include "core/css/css_length.h"

/* The distance on one axis (`vertical`: the physical vertical one) between the wrapper box's edges and the
   table box's border edges: the captions above and below it, margins included, on the vertical axis, and zero
   on the horizontal one, where css-tables-3 §2.2.1 makes the wrapper "the border-edge width of the table grid
   box inside it". Zero for an element that generates no wrapper. */
CssPx item_edges_wrapper_extent(lxb_dom_element_t *el, bool vertical);
/* Asks what `item_edges_wrapper_extent` reads: false ("not yet") when a caption's box deferred. */
bool item_edges_wrapper_extent_ask(lxb_dom_element_t *el);
/* Asks what a container's algorithm reads of item `el`'s edges: its wrapper extent, its non-`auto` margins (an
   `auto` one is the container's own to resolve) and its paddings, on both axes. False ("not yet") when one was
   deferred. */
bool item_edges_ask(lxb_dom_element_t *el);

/* The item's border and padding on one axis as the container's algorithm reads them: the element's used
   border widths and paddings plus `item_edges_wrapper_extent`. */
CssPx item_edges_border_padding(lxb_dom_element_t *el, bool vertical);

/* The extent of the item's border box on one axis, the wrapper's for a table: the element's used border-box
   extent plus `item_edges_wrapper_extent`. */
CssPx item_edges_border_box(lxb_dom_element_t *el, bool vertical);

#endif
