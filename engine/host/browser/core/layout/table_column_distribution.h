/* The distribution of an inline size over a table's columns: css-tables-3 §3.9.3 "Distribution algorithm", by Blink's
 * DistributeInlineSizeToComputedInlineSizeAuto. Four guesses grow from every column at its minimum: the percentage
 * columns at their percentage, the constrained ones at their maximum, then the rest at theirs. A size between two guesses
 * is reached by the columns that differ between them, each by its share of the difference, and one above the last goes to
 * the first of these that has a column: the unconstrained columns and then the constrained ones, by their maxima, and the
 * percentage ones, by their percentages. The used width of an automatic table and the constraints of a cell that spans
 * columns are both distributed so. */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_TABLE_COLUMN_DISTRIBUTION_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_TABLE_COLUMN_DISTRIBUTION_H

#include <stdbool.h>
#include <stddef.h>

#include "core/css/css_length.h"
#include "core/layout/table_column_width.h"

/* Writes to `out[0 .. n)` the widths of `cols` that share `target`, each at least its minimum, so their sum is the greater
   of `target` and the minima. `grows_constrained` lets a target above every maximum widen a constrained column where no
   unconstrained one takes it; without it the sum may fall short. */
void table_column_distribute(const TableColumnWidth *cols, size_t n, CssPx target, bool grows_constrained, CssPx *out);

#endif
