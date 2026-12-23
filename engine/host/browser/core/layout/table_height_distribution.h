/* css-tables-3 §3.10.5 "Distribution algorithm": a table's used height beyond the sum of its rows, given first to
 * its row groups and then to each grown group's rows.
 *
 * The editors' text gives every auto-height row an equal increment. Chrome for Testing 155.0.8059.84 partitions
 * differently, and a page reads the difference through each row's getBoundingClientRect (two auto rows of 10px
 * and 30px in a 100px table are 25px and 75px there, 40px and 60px by the text; fixture/tablerows.h), so this
 * follows Chrome's table_layout_utils.cc, DistributeTableBlockSizeToSections and DistributeExcessBlockSizeToRows.
 * The steps are stated at their definitions in table_height_distribution.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_TABLE_HEIGHT_DISTRIBUTION_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_TABLE_HEIGHT_DISTRIBUTION_H

#include <lexbor/dom/dom.h>

#include "core/css/css_length.h"
#include "core/layout/table_grid.h"

/* Grows `rows`, the `grid->nrows` border-box row heights of `table`'s grid in grid order, so that they and
   `spacing` between and around them sum to `content`, the table box's used content height. `content` must be at
   least their current sum; a table with no rows is left as it is. */
void table_height_distribute(TableRef table, const TableGrid *grid, CssPx spacing, CssPx content, CssPx *rows);

/* Grows `rows`, each at its unspanned cells' minimum, to what ComputeSectionMinimumRowBlockSizes asks of them before
   the table's own height is distributed. First to hold the cells of `grid` that span several rows (CSS 2.1 §17.5.3:
   "the sum of the row heights involved must be great enough to encompass the cell spanning the rows"), `need[i]` being
   the least border-box height of the grid's cell `i` and `need` NULL where none spans; then each row group to a
   `height` given as a length. */
void table_height_distribute_groups(const TableGrid *grid, CssPx spacing, const CssPx *need, CssPx *rows);

#endif
