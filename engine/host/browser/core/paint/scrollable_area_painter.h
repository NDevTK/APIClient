/* Paints a scroll container's bars: Blink's ScrollableAreaPainter::PaintOverflowControls and its theme's painter. */
#ifndef ENGINE_HOST_BROWSER_CORE_PAINT_SCROLLABLE_AREA_PAINTER_H
#define ENGINE_HOST_BROWSER_CORE_PAINT_SCROLLABLE_AREA_PAINTER_H

#include "core/paint/display_list.h"
#include "core/paint/paint_layer_scrollable_area.h"

/* The bars of `set`, which are the platform's, the thumb of each in a place of its own inside `s` that scroll container `scroller`
   of the list moves, painted where that is at `scroll`. `s` stands after it. */
void scrollable_area_paint(DisplayList *out, const ScrollbarSet *set, DisplayState s, uint32_t scroller, const double scroll[2]);
/* That place of a shown bar's thumb for marks laid by its reader, `*at` device pixels from the track's beginning at `scroll`. */
DisplayState scrollable_area_thumb_state(DisplayList *out, const ScrollbarSet *set, bool vertical, DisplayState s,
                                         uint32_t scroller, double scroll, int *at);

#endif
