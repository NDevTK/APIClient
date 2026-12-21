/* CSS 2.1 §17.5 Visual layout of table contents' rules 3 and 4 over one table's child list. See
   table_column_box.h. */
#include <stdbool.h>
#include <stddef.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/dom/dom.h>

#include "check.h"
#include "core/html/integer_microsyntax.h"
#include "core/layout/box_subject.h"
#include "core/layout/table_box.h"
#include "core/layout/table_column_box.h"
#include "core/layout/layout_job.h"
#include <lexbor/core/base.h>   /* lexbor_malloc: the allocator the engine gives its refusal edge */

/* HTML §4.9.12.1 Forming a table's clamp, identical in both column arms: "If span is greater than 1000, let
   it be 1000 instead." It is the section's own step, not an engine bound. */
#define TCB_SPAN_MAX ((size_t) 1000)

/* An HTML element's local name, ASCII-lowercase already for an HTML-namespace element. */
static bool tcb_html_local_name_is(lxb_dom_element_t *el, const char *name)
{
    size_t len = 0;
    const lxb_char_t *ln;

    if (el == NULL || lxb_dom_interface_node(el)->ns != LXB_NS_HTML) return false;
    ln = lxb_dom_element_local_name(el, &len);
    return ln != NULL && strlen(name) == len && memcmp(ln, name, len) == 0;
}

/* How many grid columns one column or column-group box occupies: HTML §4.9.12.1 Forming a table's `span`
   steps, shared by both arms. Unlike `colspan` (core/layout/table_grid.c), zero falls back: "if the col element
   has no span attribute, or if trying to parse the attribute's value resulted in an error or zero, then let
   span be 1". An overflowing digit run has parsed (core/html/integer_microsyntax.h) and clamps to 1000.
   Read only from an HTML `col` or `colgroup`; see the header. */
static size_t tcb_span_attr(lxb_dom_element_t *box)
{
    size_t len = 0;
    const lxb_char_t *v;
    HtmlInteger n;

    if (!tcb_html_local_name_is(box, "col") && !tcb_html_local_name_is(box, "colgroup")) return 1;
    v = lxb_dom_element_get_attribute(box, (const lxb_char_t *) "span", 4, &len);
    if (v == NULL) return 1;
    if (!html_parse_non_negative_integer((const char *) v, len, &n)) return 1;
    if (n.overflow || n.value > (long long) TCB_SPAN_MAX) return TCB_SPAN_MAX;
    if (n.value == 0) return 1;
    return (size_t) n.value;
}

/* Records that `column` and `group` occupy the `span` grid columns starting at `*x`, and advances `*x`.
   The write is clipped to the array and the count is not, so `noccupied` reports what the boxes occupy even
   past the grid's column count. */
static void tcb_occupy(TableColumnBoxMap *map, size_t *x, size_t span,
                       lxb_dom_element_t *column, lxb_dom_element_t *group)
{
    size_t i;

    for (i = 0; i < span; i++) {
        size_t c = *x + i;

        if (c < map->ncols) {
            /* Rules 3 and 4 move the index forward only, so no grid column is written twice. */
            DCHECK(map->cols[c].column == NULL && map->cols[c].column_group == NULL,
                   "CSS 2.1 §17.5 Visual layout of table contents' rules 3 and 4 assigned TWO column or "
                   "column-group boxes to one grid column. Rule 3 places column boxes \"next to each other in "
                   "the order they occur\" and rule 4 gives a column group \"the same grid cells as the "
                   "columns it contains\", so the running index only ever moves forward — a repeat is this "
                   "walk having advanced by something other than the span it just wrote");
            map->cols[c].column = column;
            map->cols[c].column_group = group;
        }
    }
    *x += span;
}

void table_column_boxes_build(TableRef table, size_t ngrid, TableColumnBoxMap *out)
{
    TableBoxColumn *boxes = NULL;
    size_t nboxes, i, occupied = 0, x = 0;

    DCHECK(out != NULL,
           "CSS 2.1 §17.5's column and column-group boxes were asked for with nowhere to put the mapping");
    out->cols = NULL;
    out->ncols = 0;
    out->noccupied = 0;
    /* §17.2.1's boxes, so this file and core/layout/table_box.h cannot disagree about which children are
       columns. An entry's span is its column's, or a group's own where it has no column child (HTML
       §4.9.12.1's two arms). A column directly in the table box has no group over it. */
    nboxes = table_box_columns(table, &boxes);
    for (i = 0; i < nboxes; i++)
        occupied += tcb_span_attr(boxes[i].column != NULL ? boxes[i].column : boxes[i].group);
    out->noccupied = occupied;
    out->ncols = (ngrid > occupied) ? ngrid : occupied;
    if (out->ncols != 0) {
        out->cols = (TableColumnBoxes *) layout_job_scratch_calloc(out->ncols, sizeof *out->cols);
        CHECK(out->cols != NULL,
              "CSS 2.1 §17.5's rules 3 and 4 could not allocate one column-box pair per grid column of the table "
              "being laid out");
    }
    for (i = 0; i < nboxes; i++)
        tcb_occupy(out, &x, tcb_span_attr(boxes[i].column != NULL ? boxes[i].column : boxes[i].group),
                   boxes[i].column, boxes[i].group);
    layout_job_scratch_free(boxes);
    DCHECK(x == out->noccupied,
           "CSS 2.1 §17.5's rules 3 and 4 occupied a different number of grid columns than the spans of the "
           "same column boxes sum to");
}

void table_column_boxes_release(TableColumnBoxMap *map)
{
    DCHECK(map != NULL, "CSS 2.1 §17.5's column-box mapping was released through no mapping");
    DCHECK(map->cols != NULL || map->ncols == 0,
           "CSS 2.1 §17.5's column-box mapping holds no array and a non-zero entry count — "
           "`table_column_boxes_build` stores NULL only for a table with neither grid columns nor column "
           "boxes, so the two have been carried apart since it answered");
    layout_job_scratch_free(map->cols);
    map->cols = NULL;
    map->ncols = 0;
    map->noccupied = 0;
}
