/* Blink's LayoutUnit, the 1/64 px fixed-point type Chromium's layout stores every length in, at the two
 * conversions this engine reproduces where a Chrome measurement shows a length landing on that grid. Each is a
 * css_length.h atom with its enclosure, so a concolic length keeps its facts across the snap. */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_LAYOUT_UNIT_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_LAYOUT_UNIT_H

#include "core/css/css_length.h"

/* LayoutUnit::FromDoubleRound: `x` rounded to the nearest 1/64 px, within half a unit of it. */
CssPx layout_unit_round(CssPx x);

/* The LayoutUnit(double) constructor, and a LayoutUnit divided by an integer: `x` truncated toward zero to 1/64
   px, within one unit of it. */
CssPx layout_unit_truncate(CssPx x);

#endif
