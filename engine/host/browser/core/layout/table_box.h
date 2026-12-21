/* CSS 2.1 §17.2 The CSS table model and §17.2.1 Anonymous table objects: a table box's rows and cells, the
 * operand of every table algorithm in this directory. §17.2.1's vocabulary ("row group box", "proper table
 * child", "tabular container", ...) is exported as predicates over one classification of `display`, so no
 * consumer re-decides whether white space between two `<tr>`s is a box.
 *
 * Nothing is stored (layout is per-flow state solver/dom_cow.h does not swap), so an anonymous box is a range
 * like `BlockFlowAnonBox`, and an element's box is the element; `element == NULL` says the section generated a
 * box no element names. `[first, end)` is a half-open run of members of core/layout/box_tree.h's sequence for
 * the box's container (css-display-3 §2.5's splice applied), so it can open at a generated member: a
 * ::before's `content` text, or the anonymous table the third stage generates in a row's sequence. `end` is the
 * next surviving member, or the end. Members in the range that generate no box are skipped by the same
 * classification, so a re-walk with `box_tree_next_sibling` reaches exactly these members. Every entry taking
 * an element requires a table box (`table_box_kind`) and crashes rather than answering "no rows". */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_TABLE_BOX_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_TABLE_BOX_H

/* Named residual: a row's range states its endpoints but not the container whose sequence they index, which
   `box_tree_next_sibling` needs (the row group or table, as `TableBoxRow.group` distinguishes), so no consumer can
   step one; a cell's carries it. Next: the container beside the row's range, landed with the first consumer that
   walks one. Absence would show as that consumer re-deriving it as `first->parent`, which is the `contents`
   element rather than the box.
   §17.2's display order is part of the answer: rows "fill the table from top to bottom in the order they occur
   in the source document", except that a 'table-header-group' "is always displayed before all other rows and
   row groups and after any top captions", a 'table-footer-group' likewise after, and "If a table contains
   multiple elements with 'display: table-header-group', only the first is rendered as a header; the others are
   treated as if they had 'display: table-row-group'". A row's index is its grid row under §17.5's rule 1.
   Not here: §17.2.1's third stage, "Generate missing parents" (core/layout/box_tree.c's, which yields each
   anonymous table as one member of the sequence its parts are in, a row's and a row group's included); §17.5's grid (core/layout/table_grid.h, which reads HTML's spans, per rule 5's
   "a user agent may have special knowledge about the source document"); the table wrapper's geometry
   (core/layout/used_value.h, core/layout/block_flow.h; `table_box_captions` lists its captions); and sizes. */

#include <stdbool.h>
#include <stddef.h>

#include <lexbor/dom/dom.h>

#include "core/css/css_display.h"
#include "core/layout/box_tree.h"

/* §17.2's box types, keyed by the `display` value that assigns each one's table formatting rules, plus
   `TABLE_BOX_NOT_A_TABLE_BOX` for every other value (including the anonymous inline box of a text run, which
   §17.2.1's first stage names). */
typedef enum {
    TABLE_BOX_NOT_A_TABLE_BOX = 0,
    TABLE_BOX_TABLE,           /* 'table'              — a block-level table */
    TABLE_BOX_INLINE_TABLE,    /* 'inline-table'       — an inline-level table */
    TABLE_BOX_ROW_GROUP,       /* 'table-row-group'    (HTML: TBODY) */
    TABLE_BOX_HEADER_GROUP,    /* 'table-header-group' (HTML: THEAD) */
    TABLE_BOX_FOOTER_GROUP,    /* 'table-footer-group' (HTML: TFOOT) */
    TABLE_BOX_ROW,             /* 'table-row'          (HTML: TR) */
    TABLE_BOX_CELL,            /* 'table-cell'         (HTML: TD, TH) */
    TABLE_BOX_COLUMN,          /* 'table-column'       (HTML: COL) */
    TABLE_BOX_COLUMN_GROUP,    /* 'table-column-group' (HTML: COLGROUP) */
    TABLE_BOX_CAPTION          /* 'table-caption'      (HTML: CAPTION) */
} TableBoxKind;

/* The computed `display` read as one of §17.2's box types. */
TableBoxKind table_box_kind(CssDisplay display);

/* §17.2.1's defined terms, one predicate each, so its rules can be checked against the text. */

/* "row group box: A 'table-row-group', 'table-header-group', or 'table-footer-group'". */
bool table_box_kind_is_row_group(TableBoxKind kind);

/* "proper table child: A 'table-row' box, row group box, 'table-column' box, 'table-column-group' box, or
   'table-caption' box." */
bool table_box_kind_is_proper_table_child(TableBoxKind kind);

/* "proper table row parent: A 'table' or 'inline-table' box or row group box". */
bool table_box_kind_is_proper_table_row_parent(TableBoxKind kind);

/* "internal table box: A 'table-cell' box, 'table-row' box, row group box, 'table-column' box, or
   'table-column-group' box." */
bool table_box_kind_is_internal(TableBoxKind kind);

/* "tabular container: A 'table-row' box or proper table row parent". */
bool table_box_kind_is_tabular_container(TableBoxKind kind);

/* §17.2's two values that generate a table box, 'table' and 'inline-table'. They differ only in the wrapper's
   outer display type (§17.4: "a table can behave like a block-level (for 'display: table') or inline-level (for
   'display: inline-table') element"), so one predicate serves every rule over "a 'table' or 'inline-table'
   box". */
bool table_box_kind_generates_table_box(TableBoxKind kind);

/* One table box: the one a 'table' or 'inline-table' element generates (`element`, with the other two NULL),
   or the anonymous one §17.2.1's third stage, "Generate missing parents", generates around a run of misparented
   proper table children (`element == NULL`), which is the `BOX_TREE_TABLE` member of `container`'s
   core/layout/box_tree.h sequence whose run opens at `first`. Every entry below takes a table box as one of
   these, so a table no element names is asked the same questions as one an element does. */
typedef struct {
    lxb_dom_element_t *element;
    lxb_dom_element_t *container;
    lxb_dom_node_t *first;
} TableRef;

/* The table box `table` generates; `table` must be one `table_box_kind` classifies as generating it. */
TableRef table_ref_of_element(lxb_dom_element_t *table);

/* The anonymous table box that `table`, a `BOX_TREE_TABLE` member of `container`'s sequence, is. */
TableRef table_ref_of_member(lxb_dom_element_t *container, BoxTreeChild table);

/* Whether `a` and `b` name one table box. */
bool table_ref_same(TableRef a, TableRef b);

/* The element a layout question about `table` names (core/layout/layout_question.h): the table element, or the
   first part of an anonymous table's run. A part is a cell, a caption or a proper table child (§17.2.1's
   "Generate missing parents"), which generates no table box of its own, and one run opens at it, so it names no
   other table box. `table_ref_of_key` answers the table box back. */
lxb_dom_element_t *table_ref_key(TableRef table);
TableRef table_ref_of_key(lxb_dom_element_t *key);

/* The element whose computed values are a table box's inherited properties: the table element, or the container
   an anonymous table inherits from (CSS 2 §9.2.1.1 "Anonymous block boxes": "The properties of anonymous boxes
   are inherited from the enclosing non-anonymous box"). An anonymous table's non-inherited properties are their
   initial values ("Non-inherited properties have their initial value"), which each read site states. */
lxb_dom_element_t *table_ref_inherited_style(TableRef table);

/* `table` named for a message in `buf`, box_subject.h's form: the element, or the anonymous table by its first
   part. */
const char *table_ref_subject(TableRef table, char *buf, size_t cap);

/* The child boxes' members of `table`, a box-tree sequence: the element's own, or the anonymous table's run
   (box_tree.h's box_tree_table_first_child). The second answers the member after `child`, or the end. */
BoxTreeChild table_ref_first_child(TableRef table);
BoxTreeChild table_ref_next_sibling(TableRef table, BoxTreeChild child);

/* One cell box of one row, in the range convention above; `element` is NULL for the anonymous 'table-cell'
   box §17.2.1's second stage generates around content a row did not wrap. `container` is the element whose
   sequence holds the range: the row element, or for an anonymous row its row group or the table element. An
   anonymous table's anonymous row holds element cells only (its run is parts and members that generate no box),
   and its cells' `container` is that table's container, whose sequence yields the table rather than its parts. */
typedef struct {
    lxb_dom_element_t *element;
    lxb_dom_element_t *container;
    BoxTreeChild first;
    BoxTreeChild end;
} TableBoxCell;

/* One row box, with its cells in child-list order, which is not column order (§17.5's rule 5 placement is
   core/layout/table_grid.h's). `group` is the row group box containing the row, or NULL when the row's parent
   is the table box; §17.2.1 generates no anonymous row group, so NULL is the tree's own shape. */
typedef struct {
    lxb_dom_element_t *element;
    lxb_dom_element_t *group;
    BoxTreeChild first;
    BoxTreeChild end;
    TableBoxCell *cells;
    size_t ncells;
} TableBoxRow;

/* Whether §17.2.1's second stage generates an anonymous cell in element `part`'s own sequence: a member of a row
   that is not a cell, of a row group that is not a row, or of a table that is neither a cell nor a proper table
   child. `part` must be a table, row group or row. */
bool table_box_holds_anonymous_cell(lxb_dom_element_t *part);

/* §17.2.1's first two stages over `table`'s subtree: the rows in §17.2's display order, each with the cells
   stage two's third rule leaves it. Answers the count and stores a newly allocated array at `*out`, which the
   caller owns and releases with `table_box_rows_free`; zero stores NULL. Zero rows is a real table
   (`<table></table>`). */
size_t table_box_rows(TableRef table, TableBoxRow **out);

/* Releases what `table_box_rows` stored, including each row's own cell array. A NULL array with a count of
   zero is the answer that entry gives for a table with no rows and is accepted here. */
void table_box_rows_free(TableBoxRow *rows, size_t nrows);

/* One row group box with the grid rows it contributes: CSS 2.1 §17.5 Visual layout of table contents' rule 2
   ("A row group occupies the same grid cells as the rows it contains") read from the box's side, where an
   empty union is visible. `first` is an index into `table_box_rows`' answer and so a grid row (rule 1: "the
   table occupies exactly as many grid rows as there are row elements"). `nrows` is zero for an empty group
   (`<tbody></tbody>`), which no row array shows; its `first` is the count of rows before it, possibly the
   table's row count (the last of `nrows + 1` grid lines). */
typedef struct {
    lxb_dom_element_t *element;
    size_t first;
    size_t nrows;
} TableBoxRowGroup;

/* §17.2 The CSS table model's row group boxes of `table`, in the display order `table_box_rows` uses: one
   walk produces both, so groups and their rows cannot be ordered differently. Answers the count and stores a
   newly allocated array at `*out`, which the caller frees with `layout_job_scratch_free` (entries own nothing); zero stores NULL.
   A row parented by the table box is in no group and appears nowhere here, so summing `nrows` does not give
   the table's row count. */
size_t table_box_row_groups(TableRef table, TableBoxRowGroup **out);

/* The table box an internal table box is inside: §17.2.1's box generation read upward over box parents. `internal`
   must satisfy `table_box_kind_is_internal`; a 'table-caption' is not one, since §17.4 puts it in the wrapper
   beside the table box. Where the climb meets a box whose sequence wraps the climbed box in an anonymous table
   (core/layout/box_tree.h's `box_tree_is_table_part`: any box that is not a tabular container, and a row or row
   group around a misparented proper table child), the table is that one, never the nearest `<table>` further
   up. Exported so the permitted nesting (a row, a row group) is stated once. */
TableRef table_box_table_of(lxb_dom_element_t *internal);

/* §17.4's caption boxes of `table`, in document order: "The caption boxes are block-level boxes that retain
   their own content, padding, margin, and border areas, and are rendered as normal block boxes inside the table
   wrapper box." A separate entry because §17.5.3's height must not see them and §17.4's wrapper must. Answers
   the count and stores a newly allocated array of elements at `*out`, which the caller frees as above; zero stores NULL.
   Placement relative to the table box is `caption-side`'s (§17.4.1 Caption position and alignment). */
size_t table_box_captions(TableRef table, lxb_dom_element_t ***out);

/* One column box or column group box child of a table box after §17.2.1's first stage, in tree order: a column
   directly in the table (`group` NULL), each column of a column group (both set), or a column group with no
   column child (`column` NULL), which its own span occupies (core/layout/table_column_box.h). */
typedef struct {
    lxb_dom_element_t *column;
    lxb_dom_element_t *group;
} TableBoxColumn;

/* The column and column group boxes of `table` as `TableBoxColumn` entries. Answers the count and stores a
   newly allocated array at `*out`, which the caller frees as above; zero stores NULL. */
size_t table_box_columns(TableRef table, TableBoxColumn **out);

/* Every style §17.2.1's box generation reads for `table_box_rows`, `table_box_row_groups` and
   `table_box_captions`, asked: the sequence of the table (an anonymous table's container), of each row group and
   of each row (core/layout/box_tree.h's box_tree_children_style_ask). False ("not yet") at the first that parked;
   true at once off a resting drive. */
bool table_box_ask(TableRef table);

/* `table_box_table_of(internal)` asked, then `table_box_ask` of the table it answers: every sequence the climb
   from `internal` reads (each box parent's, through box_tree_children_style_ask) and the table's generation.
   True with `*out` set once all are answered; false ("not yet") at the first that parked. */
bool table_box_table_of_ask(lxb_dom_element_t *internal, TableRef *out);

#endif
