/* css-grid-1 §7.2.6 "Resolved Value of a Track Listing": what `grid-template-columns` and `grid-template-rows` resolve
 * to on an element that generates a grid container box: every track of the laid out grid as its used size in pixels,
 * "whether implicitly or explicitly created, without using the repeat() notation", with "Adjacent line names
 * collapsed into a single bracketed set". */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_GRID_TRACK_LISTING_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_GRID_TRACK_LISTING_H

#include <stdbool.h>
#include <stddef.h>

#include <lexbor/dom/dom.h>

#include "core/css/css_grid_track_list.h"

/* The layout the listing of `container`'s columns or rows (`vertical`) reads: false is "not yet". */
bool grid_track_listing_ask(lxb_dom_element_t *container, bool vertical);
/* The listing, `none` for a grid without tracks, once the ask was answered. `container` generates a grid container box. */
void grid_track_listing(lxb_dom_element_t *container, bool vertical, CssGridTrackListing *out);

#endif
