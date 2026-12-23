/* The borders of a table in CSS 2.1 §17.6.2 "The collapsing border model", over core/layout/table_border_collapse.h's
 * resolution: each grid edge's border "centered on the grid lines between the cells". Blink's CollapsedBorderPainter. */
#ifndef ENGINE_HOST_BROWSER_CORE_PAINT_TABLE_BORDER_PAINT_H
#define ENGINE_HOST_BROWSER_CORE_PAINT_TABLE_BORDER_PAINT_H

#include <stdbool.h>

#include <lexbor/dom/dom.h>

#include "core/css/css_length.h"
#include "core/layout/table_border_collapse.h"
#include "core/paint/display_list.h"

/* Appends the marks of `b` to `out`. `x` holds the client coordinate of each of its `ncols + 1` vertical lines in the grid's
   logical order, which runs leftwards in an `rtl` table, and `y` of its `nrows + 1` horizontal ones. False where a border's
   colour has no used value. */
bool table_border_paint(const TableCollapsedBorders *b, const double *x, const double *y, DisplayList *out);

#endif
