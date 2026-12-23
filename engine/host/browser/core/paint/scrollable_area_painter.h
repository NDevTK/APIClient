/* Paints a scroll container's bars: Blink's ScrollableAreaPainter::PaintOverflowControls and its theme's painter. */
#ifndef ENGINE_HOST_BROWSER_CORE_PAINT_SCROLLABLE_AREA_PAINTER_H
#define ENGINE_HOST_BROWSER_CORE_PAINT_SCROLLABLE_AREA_PAINTER_H

#include "core/paint/display_list.h"
#include "core/paint/paint_layer_scrollable_area.h"

/* The bars of `set`, the thumb of each in a place of its own inside `s` that scroll container `scroller` of the list moves, painted
   where that is at `scroll`. `s` stands after it. */
void scrollable_area_paint(DisplayList *out, const ScrollbarSet *set, DisplayState s, uint32_t scroller, const double scroll[2],
                           bool dark);

#endif
