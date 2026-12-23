/* CSS 2.1 §17.5.2.2 Automatic table layout's four column-width steps, over core/layout/table_grid.h's grid.
   See table_column_width.h. */
#include <stdbool.h>
#include <stddef.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/dom/dom.h>

#include "check.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_length.h"
#include "core/css/css_property_applies.h"
#include "core/layout/block_flow.h"
#include "core/layout/box_subject.h"
#include "core/layout/intrinsic_size.h"
#include "core/layout/table_border_collapse.h"
#include "core/layout/table_box.h"
#include "core/layout/table_column_box.h"
#include "core/layout/table_column_distribution.h"
#include "core/layout/table_column_width.h"
#include "core/layout/table_grid.h"
#include "core/layout/used_value.h"
#include "core/layout/layout_job.h"
#include <lexbor/core/base.h>   /* lexbor_malloc: the allocator the engine gives its refusal edge */

/* One cell's horizontal padding and border; see the header.
 *
 * It is not core/layout/used_value.c's `uv_surround`: that resolves a percentage padding against CSS 2.1 §10.1
 * Definition of "containing block"'s width, which for a cell is the table's content width this algorithm is
 * producing. Here a percentage is a cycle and crashes. An absolute padding is still the used one
 * (`used_value_px`), whose css-values-4 §9.1 "Numeric Functions" clamp floors a negative `calc()` at zero.
 *
 * §10.4 Minimum and maximum widths: 'min-width' and 'max-width' is not read: "In CSS 2.1, the effect of
 * 'min-width' and 'max-width' on tables, inline tables, table cells, table columns, and column groups is
 * undefined."
 *
 * Under §17.6.2 "Borders are centered on the grid lines between the cells", so the cell carries half of the
 * resolved border at each edge (core/layout/table_border_collapse.h). The dispatch is here because three
 * consumers read this one sum. */
CssPx table_cell_border_edges(lxb_dom_element_t *cell)
{
    static const char *const PADDINGS[2] = { "padding-left", "padding-right" };
    static const char *const BORDERS[2] = { "border-left-width", "border-right-width" };
    CssPx edges = css_px(0.0);
    TableRef table;
    bool collapsing;
    char nbuf[160];
    int i;

    /* The outer size is the border box only because margins do not apply to a cell (CSS 2.1 §8.3 "Margin
       properties"); asked of the component that owns that line. */
    DCHECK(!css_property_applies(cell, "margin-left") && !css_property_applies(cell, "margin-right"),
           "CSS 2.1 §17.5.2.2 Automatic table layout took a cell's OUTER SIZE to be its border box, and CSS 2.1 "
           "§8.3 \"Margin properties\"' Applies-to line now says the horizontal margins DO apply to this box — "
           "so css-sizing-3 §2.2 \"Intrinsic Size Contributions\"' outer size has a term this walk is not "
           "adding and every column the box occupies is reported narrower than its content");
    /* §17.6's `border-collapse` applies to "'table' and 'inline-table' elements", so the model is the
       table's and one ask covers both sides. */
    table = table_box_table_of(cell);
    collapsing = table_border_collapse_selected(table);
    for (i = 0; i < 2; i++) {
        CssLength pad = css_computed_length(cell, PADDINGS[i]);
        CssLength bor;

        /* css-sizing-3 §5.2.1 Intrinsic Contributions of Percentage-Sized Boxes: "For the min size properties,
           as well as for margins and paddings (and gutters), a cyclic percentage is resolved against zero for
           determining intrinsic size contributions." A cell's percentage padding is resolved against the row
           the columns this algorithm produces (used_value.c's containing-block width for a cell), so it is
           cyclic here and contributes zero; the used padding is resolved after the columns are known. */
        if (pad.kind == CSS_LENGTH_PERCENTAGE) {
            if (!collapsing) {
                bor = css_computed_length(cell, BORDERS[i]);
                DCHECK(bor.kind == CSS_LENGTH_ABSOLUTE,
                       "a `border-*-width` computed to something that is not an absolute length (css-backgrounds-3 "
                       "§3.3's `Computed value:` is an absolute length)");
                edges = css_px_add(edges, bor.px);
            }
            continue;
        }
        if (pad.kind != CSS_LENGTH_ABSOLUTE)
            DFAILF("%s: a table cell's `%s` is a `calc()` or a keyword. `padding-*`'s `Computed value:` line is "
                   "\"the percentage as specified or the absolute length\", and a `calc()` mixing a length and a "
                   "percentage needs css-sizing-3 §5.2.1's zero applied to its percentage term only: BUILD that "
                   "split over the calculated value",
                   box_subject(cell, nbuf, sizeof nbuf), PADDINGS[i]);
        edges = css_px_add(edges, used_value_px(cell, PADDINGS[i]));
        /* §17.6.2 replaces the cell's own border with the grid-line resolution, added below for both sides. */
        if (collapsing) continue;
        bor = css_computed_length(cell, BORDERS[i]);
        DCHECK(bor.kind == CSS_LENGTH_ABSOLUTE,
               "a `border-*-width` computed to something that is not an absolute length. css-backgrounds-3 "
               "§3.3 \"Line Thickness: the border-width properties\"' `Computed value:` line is `absolute "
               "length, "
               "snapped as a border width` and every arm of that derivation produces one, so a percentage or a "
               "keyword here is a rule that did not run");
        edges = css_px_add(edges, bor.px);
    }
    if (collapsing) {
        /* §17.6.2's charge at the two vertical grid lines this cell abuts: half the resolution at each
           (core/layout/table_border_collapse.h). */
        TableCollapsedEdges charge = table_collapsed_cell_edges(cell);

        edges = css_px_add(edges, css_px_add(charge.left, charge.right));
    }
    DCHECK(edges.px >= 0.0,
           "CSS 2.1 §17.5.2.2's cell edges came out NEGATIVE. Each padding is `used_value_px`'s, floored at "
           "zero by css-values-4 §9.1's clamp, and each border term is a computed `<line-width>` "
           "core/css/css_computed_value.c asserts non-negative or §17.6.2's half of one, so this is a term "
           "that skipped both");
    return edges;
}

/* The sizing property `name` of `box` as an outer width, where it is an absolute length: css-sizing-3 §3.3 "Box Edges for
   Sizing: the box-sizing property" makes it the content box's, less `edges`, or the border box's. */
static bool tcw_outer_length(lxb_dom_element_t *box, const char *name, CssPx edges, CssPx *out)
{
    CssLength w = css_computed_length(box, name);

    if (w.kind != CSS_LENGTH_ABSOLUTE) return false;
    /* A negative one is a math function's, which css-values-4 §9.1 "Numeric Functions" clamps. */
    *out = css_px_max(w.px, css_px(0.0));
    if (css_computed_keyword_is(box, "box-sizing", CSS_KEYWORD_BORDER_BOX)) *out = css_px_max(*out, edges);
    else *out = css_px_add(*out, edges);
    return true;
}

/* What a cell, column or column group's `width`, `min-width` and `max-width` make of the outer content sizes in `c`
   (css-tables-3 §3.8.1 "Computing Cell Measures"). A percentage is its column's, and one inside a math function and a keyword
   are `auto`, as Chrome 159.0.8154.112 has them: `width: calc(50% - 10px)` and `width: min-content` size no column. */
static void tcw_constrain(lxb_dom_element_t *box, CssPx edges, TableColumnWidth *c)
{
    CssLength w = css_computed_length(box, "width");
    CssPx px;

    if (tcw_outer_length(box, "width", edges, &px)) {
        c->max = px;
        c->constrained = true;
    } else if (w.kind == CSS_LENGTH_PERCENTAGE) {
        c->has_percent = true;
        c->percent = w.pct > 0.0 ? w.pct : 0.0;
    }
    if (tcw_outer_length(box, "max-width", edges, &px)) {
        c->min = css_px_min(c->min, px);
        c->max = css_px_min(c->max, px);
    }
    if (tcw_outer_length(box, "min-width", edges, &px)) {
        c->min = css_px_max(c->min, px);
        c->max = css_px_max(c->max, px);
    }
    c->max = css_px_max(c->min, c->max);
}

/* One cell's outer min-content and max-content widths, percentage and constrainedness. */
static TableColumnWidth tcw_cell_width(lxb_dom_element_t *cell)
{
    CssPx edges = table_cell_border_edges(cell);
    IntrinsicInlineSizes sizes = intrinsic_inline_sizes(cell);
    TableColumnWidth out = { 0 };

    out.min = css_px_add(sizes.min_content, edges);
    out.max = css_px_add(sizes.max_content, edges);
    tcw_constrain(cell, edges, &out);
    return out;
}

/* `c`'s constraints met by its column too: the greater of each. */
static void tcw_encompass(TableColumnWidth *col, const TableColumnWidth *c)
{
    col->min = css_px_max(col->min, c->min);
    col->max = css_px_max(col->max, css_px_max(c->min, c->max));
    col->constrained = col->constrained || c->constrained;
    if (c->has_percent) {
        col->percent = col->has_percent && col->percent > c->percent ? col->percent : c->percent;
        col->has_percent = true;
    }
    col->empty = false;
}

/* The width a column box declares, or its column group where the column declares none, as Chrome 159.0.8154.112 gives each
   column of a group the group's width. False for `auto`. */
static bool tcw_box_width(lxb_dom_element_t *box, TableColumnWidth *out)
{
    *out = (TableColumnWidth){ 0 };
    if (box == NULL) return false;
    DCHECK(css_property_applies(box, "width"), "CSS 2.1 §10.2's `width` applies to column and column group boxes");
    tcw_constrain(box, css_px(0.0), out);
    return out->constrained || out->has_percent || out->min.px > 0.0;
}

/* A cell spanning columns `cols[0 .. n)`: its minimum and maximum, less the `spacing` between them, shared over the columns
   as a table's width is, and what its percentage exceeds theirs by given to those that have none, by their maxima. */
static void tcw_spanning_cell(TableColumnWidth *cols, size_t n, CssPx spacing, const TableColumnWidth *cell)
{
    CssPx inner = css_px(0.0), total = css_px(0.0), *share = layout_job_scratch_calloc(n, sizeof *share);
    double percent = 0.0;
    size_t live = 0, free_n = 0, i;

    CHECK(share != NULL, "out of memory sharing a spanning cell's width over its columns");
    for (i = 0; i < n; i++) live += !cols[i].empty;
    if (live > 1) inner = css_px_scale(spacing, (double)(live - 1));
    table_column_distribute(cols, n, css_px_max(css_px_sub(cell->min, inner), css_px(0.0)), true, share);
    for (i = 0; i < n; i++) {
        cols[i].min = css_px_max(cols[i].min, share[i]);
        cols[i].max = css_px_max(cols[i].max, cols[i].min);
    }
    table_column_distribute(cols, n, css_px_max(css_px_sub(cell->max, inner), css_px(0.0)), cell->constrained, share);
    for (i = 0; i < n; i++) cols[i].max = css_px_max(cols[i].max, share[i]);
    for (i = 0; i < n; i++) {
        percent += cols[i].has_percent ? cols[i].percent : 0.0;
        if (cols[i].empty || cols[i].has_percent) continue;
        free_n++;
        total = css_px_add(total, cols[i].max);
    }
    for (i = 0; cell->has_percent && cell->percent > percent && i < n; i++) {
        if (cols[i].empty || cols[i].has_percent) continue;
        cols[i].has_percent = true;
        cols[i].percent = (cell->percent - percent) * (total.px > 0.0 ? cols[i].max.px / total.px : 1.0 / (double)free_n);
    }
    layout_job_scratch_free(share);
}

/* Column boxes can outnumber the grid columns cells fill: HTML §4.9.12.1 Forming a table grows x_width by
   every column group's span, so `<colgroup span="5">` over two-cell rows is five columns wide there, while
   core/layout/table_grid.h reports two. An extra column with `width: auto` contributes nothing; one declaring
   a width would make the table width wrong, so that is refused. */
static void tcw_require_columns_within_grid(const TableColumnBoxMap *map, size_t ngrid)
{
    TableColumnWidth declared;
    size_t i;
    char nbuf[160];

    for (i = ngrid; i < map->ncols; i++) {
        lxb_dom_element_t *box = (map->cols[i].column != NULL) ? map->cols[i].column : map->cols[i].column_group;

        if (box == NULL) continue;
        if (!tcw_box_width(box, &declared)) continue;
        DFAILF("%s: CSS 2.1 §17.5.2.2 Automatic table layout found a column or column-group box declaring a "
               "`width` for grid column %zu of a table core/layout/table_grid.h reports as %zu columns wide. "
               "That box's floor covers a column no cell of this table occupies, so the floor is DROPPED and "
               "the table comes out narrower than a browser lays it out — CSS 2.1 §17.5's rule 3 gives the box "
               "those grid columns (\"A column box occupies one or more columns of grid cells. Column boxes are "
               "placed next to each other in the order they occur.\") whether or not a cell ever reaches them. "
               "BUILD HTML §4.9.12.1 Forming a table's COLUMN-GROUP CONTRIBUTION TO x_width in "
               "core/layout/table_grid.c, whose `ncols` today is only ever grown to `col + colspan` for a cell "
               "it places: that algorithm walks the `colgroup` children first and increases x_width by each "
               "span before it reaches a row, so the grid's column count must start at "
               "core/layout/table_column_box.h's `noccupied` rather than at zero",
               box_subject(box, nbuf, sizeof nbuf), i, ngrid);
    }
}

size_t table_column_widths(TableRef table, const TableGrid *grid, CssPx spacing, TableColumnWidth **out)
{
    TableColumnWidth *cols, own;
    TableColumnBoxMap boxes;
    double percent = 0.0;
    size_t i, k, span, widest = 1;

    DCHECK(grid != NULL && out != NULL && table_ref_same(grid->table, table),
           "CSS 2.1 §17.5.2.2's column widths were asked for with no grid, another table's, or nowhere to put "
           "them. The grid is "
           "the OPERAND the section is stated over — a column's width is taken across the cells that occupy "
           "it, and nothing before core/layout/table_grid.h says which those are");
    DCHECK(grid->cells != NULL || grid->ncells == 0,
           "CSS 2.1 §17.5.2.2 was handed a grid with no cell array and a non-zero cell count — "
           "`table_grid_build` stores NULL only for a table whose rows generate no cell, so the two have been "
           "carried apart since it answered");
    /* No border-model assert: `table_cell_border_edges` answers both of §17.6's models, so these steps are
       right in either. */
    *out = NULL;
    /* §17.5's rules 3 and 4 are built before the zero-column return, so a cell-less table's declared column
       boxes (`<table><colgroup span="3" style="width: 100px"></table>`) still reach the guard. */
    table_column_boxes_build(table, grid->ncols, &boxes);
    tcw_require_columns_within_grid(&boxes, grid->ncols);
    if (grid->ncols == 0) {
        table_column_boxes_release(&boxes);
        return 0;
    }
    cols = (TableColumnWidth *) layout_job_scratch_calloc(grid->ncols, sizeof *cols);
    CHECK(cols != NULL,
          "CSS 2.1 §17.5.2.2's column widths could not allocate one pair per grid column of the table being "
          "laid out");
    for (i = 0; i < grid->ncols; i++) {
        cols[i].min = cols[i].max = css_px(0.0);
        cols[i].empty = true;
    }
    /* A column's width from its box and "from the cells that span only that column" (CSS 2.1 §17.5.2.2 step 2). */
    for (i = 0; i < grid->ncols; i++)
        if (tcw_box_width(boxes.cols[i].column, &own) || tcw_box_width(boxes.cols[i].column_group, &own))
            tcw_encompass(&cols[i], &own);
    for (k = 0; k < grid->ncells; k++) {
        const TableGridCell *cell = &grid->cells[k];

        DCHECK(cell->col + cell->colspan <= grid->ncols,
               "a cell reaches outside the grid's own column count, which core/layout/table_grid.h grows to cover every "
               "cell it places");
        /* A column no cell starts in and no box sizes takes no width: Chrome merges it into the one before. */
        cols[cell->col].empty = false;
        if (cell->colspan > widest) widest = cell->colspan;
        if (cell->colspan != 1) continue;
        own = tcw_cell_width(cell->box.element);
        tcw_encompass(&cols[cell->col], &own);
    }
    /* Step 3's spanning cells, the ones of the smallest span first, in the grid's order. */
    for (span = 2; span <= widest; span++) {
        size_t next = widest + 1;

        for (k = 0; k < grid->ncells; k++) {
            const TableGridCell *cell = &grid->cells[k];

            if (cell->colspan > span && cell->colspan < next) next = cell->colspan;
            if (cell->colspan != span) continue;
            own = tcw_cell_width(cell->box.element);
            tcw_spanning_cell(cols + cell->col, cell->colspan, spacing, &own);
        }
        span = next - 1;
    }
    /* css-tables-3 §3.8.3: a column's percentage is no more than the ones before it leave of 100%. */
    for (i = 0; i < grid->ncols; i++) {
        if (!cols[i].has_percent) continue;
        if (cols[i].percent > 100.0 - percent) cols[i].percent = 100.0 - percent;
        percent += cols[i].percent;
    }
    table_column_boxes_release(&boxes);
    *out = cols;
    return grid->ncols;
}
