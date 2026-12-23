/* css-grid-2 §9 "Subgrids": a grid container that is a grid item and whose `grid-template-columns` or `-rows` is `subgrid` has on
 * that axis the tracks of its parent grid that it spans. The parent sizes them over the subgrid's items as over its own
 * (core/layout/grid_track.h), and the subgrid places its items in them (core/layout/grid_placement.h).
 * A subgrid with no span of its own takes one track, as in Chrome 159.0.8154.112, where §8 "Placing Grid Items"
 * would have it take one less than its line names.
 * Named residual. Not covered: a percentage `row-gap` or `column-gap` of a subgrid, zero while its parent's tracks are sized; §9's
 * hypothetical items, of which the edges alone are held, as Chrome holds them; and an item at a line name the subgrid has not,
 * which Chrome places by the line it would add before it puts it in the last track. Next diff builds: the gap's percentage of the
 * parent's sized area. Absence shows as: a subgrid of `column-gap: 10%` with items narrower than its tracks. */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_GRID_SUBGRID_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_GRID_SUBGRID_H

#include <stdbool.h>
#include <stddef.h>

#include <lexbor/dom/dom.h>

#include "core/css/css_length.h"
#include "core/layout/grid_explicit_tracks.h"

/* The parent grid of `container` where it is a subgrid in the rows (`vertical`) or the columns, else NULL. */
lxb_dom_element_t *grid_subgrid_parent(lxb_dom_element_t *container, bool vertical);

/* The explicit tracks of the subgrid `container` (grid_explicit_tracks). */
void grid_subgrid_tracks(lxb_dom_element_t *container, bool vertical, bool intrinsic, GridExplicitTracks *out);

/* What its margin, border, padding and the room its bars always take put between its area and its content at the start and the
   end of the axis; `intrinsic` while its parent's columns are sized, where a percentage is of nothing. */
void grid_subgrid_edges(lxb_dom_element_t *container, bool vertical, bool intrinsic, CssPx out[2]);

#endif
