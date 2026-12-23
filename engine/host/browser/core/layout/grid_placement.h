/* css-grid-1 §8 "Placing Grid Items": which grid cell each grid item occupies, from §8.3 "Line-based Placement:
 * the grid-row-start, grid-column-start, grid-row-end, and grid-column-end properties", §8.4 "Placement
 * Shorthands: the grid-column, grid-row, and grid-area properties" and §8.5 "Grid Item Placement Algorithm" in
 * either flow of §7.7 "Automatic Placement: the grid-auto-flow property", sparse or dense, over the explicit grid
 * of §7.1 "The Explicit Grid", whose lines
 * §7.3.2 "Implicitly-Assigned Line Names" names from the template's areas. core/layout/grid_track.h sizes the
 * tracks the cells are in. */
/* Named residual. Not covered: lines before the explicit grid, refused by name. Line names come from the
 * template's areas alone, since core/css/css_grid_track_list.h refuses a track list's brackets.
 * Next diff builds: implicit tracks before the explicit grid. How its absence would show: a page's grid
 * aborting at grid_placement.c's refusal of a line before the explicit grid. */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_GRID_PLACEMENT_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_GRID_PLACEMENT_H

#include <stdbool.h>
#include <stddef.h>

#include <lexbor/dom/dom.h>

#include "core/layout/box_tree.h"

/* One item's grid area: its start row and column as zero-based track indices, and the number of rows and
   columns it spans, each at least one. */
typedef struct {
    size_t row, col, rows, cols;
} GridCell;

/* Every item's cell, in the order grid_item_next answers the items, which §8.5 places in order-modified document order
   (css-display-3 §3 "Display Order: the order property"); `columns` and `rows` count the implicit grid's tracks,
   the explicit ones included. `cells` is owned and released by `grid_placement_free`. */
typedef struct {
    GridCell *cells;
    size_t    n, columns, rows;
} GridPlacement;

/* The next grid item of `container` from box-tree child `*c` on, moving `*c` past it, or NULL at the end (css-grid-1 §6
   "Grid Items"). An item is named by its element, or, for the anonymous block container item wrapping a child text
   sequence, by the sequence's first text, as core/layout/flex_item.h names a container's child. */
lxb_dom_node_t *grid_item_next(lxb_dom_element_t *container, lxb_dom_node_t **c);
/* The element of the item `item` names, or NULL for an anonymous one. */
lxb_dom_element_t *grid_item_element(lxb_dom_element_t *container, lxb_dom_node_t *item);

/* §8.5 over `container`'s grid items, in its explicit grid (core/layout/grid_explicit_tracks.h, whose
   `intrinsic` this passes on). A grid with no items and no explicit tracks has none. `as_if_empty` places no
   item, css-contain-2 §3.1's "treated as having no content", leaving the explicit grid alone. */
void grid_placement_run(lxb_dom_element_t *container, bool intrinsic, bool as_if_empty, GridPlacement *out);
void grid_placement_free(GridPlacement *p);

#endif
