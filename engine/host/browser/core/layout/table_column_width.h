/* The constraints of a table's columns under automatic layout: css-tables-3 §3.8 "Computing Row/Column/Cell measures", which
 * writes out what CSS 2.1 §17.5.2.2 "Automatic table layout" leaves to the user agent, as Chrome 159.0.8154.112 measures them.
 * Only these steps read cell content (via core/layout/intrinsic_size.h). CAPMIN, the table's width and the used widths of its
 * columns are core/layout/table_width.h's, and §17.5.2.1 "Fixed table layout" reads none of this.
 *
 * The numbers are the cells' border-box widths: css-sizing-3 §2.2 "Intrinsic Size Contributions" bases contributions on "the
 * outer size of the box", which for a cell is its border box because CSS 2.1 §8.3 "Margin properties" does not apply to
 * internal table boxes. `max` is never below `min`. Nothing is stored.
 *
 * Named residual. Not covered: the border spacing beside a column no cell starts in (`empty`), which Chrome merges into the
 * one before with no spacing of its own. Next: core/layout/table_grid.h's grid without such columns. Absence shows as:
 * a table whose cells all span two columns wider by one `border-spacing` a pair. */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_TABLE_COLUMN_WIDTH_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_TABLE_COLUMN_WIDTH_H

#include <stdbool.h>
#include <stddef.h>

#include <lexbor/dom/dom.h>

#include "core/css/css_length.h"
#include "core/layout/table_grid.h"

/* One grid column's constraints, as border-box widths of the cells that occupy it. The widths are `CssPx` because a cell's
   content width can depend on the environment (a `rem` font size), and css_length.h's arithmetic carries that. */
typedef struct {
    CssPx  min;           /* its outer min-content width */
    CssPx  max;           /* its outer max-content width, or the greatest width a cell or column box declares */
    double percent;       /* its intrinsic percentage width, in percent, where `has_percent` */
    bool   has_percent;
    bool   constrained;   /* §3.8.2 "Computing Column Measures"' constrainedness: a cell or column box declares a length */
    bool   empty;         /* no cell starts in it and no box sizes it: it takes no width */
} TableColumnWidth;

/* The constraints of `grid`'s columns, which must be `table`'s own (core/layout/table_grid.h), `spacing` being the table's used
   horizontal border spacing. Answers `grid->ncols` and stores a newly allocated array of that many at `*out`, which the caller
   frees; a count of zero (`<table></table>`) stores NULL. */
size_t table_column_widths(TableRef table, const TableGrid *grid, CssPx spacing, TableColumnWidth **out);

/* One cell's horizontal padding and border, in CSS pixels: the difference between the content box
   core/layout/intrinsic_size.h answers in and the border box §17.5.2 measures columns in. Shared by
   §17.5.2.2's step 1, §17.5.2.1 Fixed table layout's step 2 (converting a first-row cell's declared `width`)
   and core/layout/used_value.c, so the four-term sum is spelled once. It is not used_value.c's surround; see
   table_column_width.c for the cycle that separates them. A percentage padding contributes zero (css-sizing-3
   §5.2.1's cyclic percentage), so a caller wanting the used content box subtracts the resolved one too.
   It answers both of CSS 2.1 §17.6 Borders' models itself, from the cell's table: under §17.6.1 The separated
   borders model the cell's own `border-*-width`; under §17.6.2 The collapsing border model half of §17.6.2.1
   Border conflict resolution's winner at each vertical grid line
   (core/layout/table_border_collapse.h). */
CssPx table_cell_border_edges(lxb_dom_element_t *cell);

/* CSS 2.1 §17.5 Visual layout of table contents' rules 3 and 4 (which box occupies each grid column) are
   core/layout/table_column_box.h. */

#endif
