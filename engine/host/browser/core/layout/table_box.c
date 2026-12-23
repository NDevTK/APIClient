/* CSS 2.1 §17.2 The CSS table model and §17.2.1 Anonymous table objects: a table box's rows and cells. See
   table_box.h. */
#include <stdbool.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/dom/dom.h>

#include "check.h"
#include "core/dom/flat_tree.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_style_declaration.h"   /* cssom_style_ask, the climb's first read */
#include "core/layout/block_flow.h"
#include "core/layout/box_subject.h"
#include "core/layout/box_tree.h"
#include "core/css/css_cascade_pass.h"
#include "core/dom/pseudo_element.h"
#include "core/layout/table_box.h"
#include "core/layout/layout_job.h"
#include <lexbor/core/base.h>   /* lexbor_realloc: the allocator the engine gives its refusal edge */

/* One growth step for the three arrays this file builds. Allocation failure is a `CHECK`: a dropped row would
   be wrong geometry in release (a data-integrity failure), not an absent one. */
static void *tb_reserve(void *v, size_t n, size_t *cap, size_t esz)
{
    void *grown;

    if (n < *cap) return v;
    *cap = (*cap == 0) ? 8 : *cap * 2;
    grown = layout_job_scratch_realloc(v, *cap * esz);
    CHECK(grown != NULL,
          "CSS 2.1 §17.2.1's box generation could not allocate one table box's rows or cells — the array holds "
          "one entry per row and per cell of the table being laid out");
    return grown;
}

/* ---- §17.2's box types ------------------------------------------------------------------------------------ */

TableBoxKind table_box_kind(CssDisplay display)
{
    static const struct { CssKeyword value; TableBoxKind kind; } MAP[] = {
        { CSS_KEYWORD_TABLE, TABLE_BOX_TABLE },
        { CSS_KEYWORD_INLINE_TABLE, TABLE_BOX_INLINE_TABLE },
        { CSS_KEYWORD_TABLE_ROW_GROUP, TABLE_BOX_ROW_GROUP },
        { CSS_KEYWORD_TABLE_HEADER_GROUP, TABLE_BOX_HEADER_GROUP },
        { CSS_KEYWORD_TABLE_FOOTER_GROUP, TABLE_BOX_FOOTER_GROUP },
        { CSS_KEYWORD_TABLE_ROW, TABLE_BOX_ROW },
        { CSS_KEYWORD_TABLE_CELL, TABLE_BOX_CELL },
        { CSS_KEYWORD_TABLE_COLUMN, TABLE_BOX_COLUMN },
        { CSS_KEYWORD_TABLE_COLUMN_GROUP, TABLE_BOX_COLUMN_GROUP },
        { CSS_KEYWORD_TABLE_CAPTION, TABLE_BOX_CAPTION },
    };
    size_t i;

    for (i = 0; i < COUNTOF(MAP); i++)
        if (css_display_spells(display, MAP[i].value)) return MAP[i].kind;
    return TABLE_BOX_NOT_A_TABLE_BOX;
}

bool table_box_kind_is_row_group(TableBoxKind kind)
{
    return kind == TABLE_BOX_ROW_GROUP || kind == TABLE_BOX_HEADER_GROUP || kind == TABLE_BOX_FOOTER_GROUP;
}

bool table_box_kind_is_proper_table_child(TableBoxKind kind)
{
    return kind == TABLE_BOX_ROW || table_box_kind_is_row_group(kind) || kind == TABLE_BOX_COLUMN ||
           kind == TABLE_BOX_COLUMN_GROUP || kind == TABLE_BOX_CAPTION;
}

bool table_box_kind_generates_table_box(TableBoxKind kind)
{
    return kind == TABLE_BOX_TABLE || kind == TABLE_BOX_INLINE_TABLE;
}

bool table_box_kind_is_proper_table_row_parent(TableBoxKind kind)
{
    return table_box_kind_generates_table_box(kind) || table_box_kind_is_row_group(kind);
}

bool table_box_kind_is_internal(TableBoxKind kind)
{
    return kind == TABLE_BOX_CELL || kind == TABLE_BOX_ROW || table_box_kind_is_row_group(kind) ||
           kind == TABLE_BOX_COLUMN || kind == TABLE_BOX_COLUMN_GROUP;
}

bool table_box_kind_is_tabular_container(TableBoxKind kind)
{
    return kind == TABLE_BOX_ROW || table_box_kind_is_proper_table_row_parent(kind);
}

/* ---- One parent's child boxes ------------------------------------------------------------------------------ */

typedef struct {
    BoxTreeChild m;
    TableBoxKind kind;
} TbChild;

/* Member `m` of `parent`'s sequence classified into `*c`; false where it generates no box (CSS 2 §9.2): a
   `display: none` element, a comment, a processing instruction, a doctype, collapsed white space. A text
   sequence is an anonymous inline box under §9.2.2.1's rule like a text node, and an anonymous table (in a
   row's or row group's sequence, whose box is never inline) is a 'table' box. */
static bool tb_classify(lxb_dom_element_t *parent, BoxTreeChild m, TbChild *c)
{
    lxb_dom_node_t *n;
    char nbuf[160], pbuf[160];

    c->m = m;
    c->kind = TABLE_BOX_NOT_A_TABLE_BOX;
    /* A marker opens only a list item's sequence (css-lists-3 §3.1), and css-display-3 §2.3 "Generating Marker
       Boxes: the list-item keyword" pairs `list-item` with `flow` or `flow-root`, never a table part. */
    DCHECKF(!box_tree_child_is_marker(m), "%s: a ::marker member in the sequence of %s, which is no list item",
            box_subject_node(m.node, nbuf, sizeof nbuf), box_subject(parent, pbuf, sizeof pbuf));
    if (box_tree_child_is_table(m)) {
        c->kind = TABLE_BOX_TABLE;
        return true;
    }
    if (box_tree_child_is_text(m)) return block_flow_text_sequence_generates_box(lxb_dom_interface_element(m.node));
    n = box_tree_child_node(m);
    switch (n->type) {
    case LXB_DOM_NODE_TYPE_ELEMENT: {
        CssDisplay d = css_computed_display(lxb_dom_interface_element(n));

        /* No `contents` arm: box_tree.h replaces such an element by its contents (css-display-3 §2.5) and
           asserts it never yields one. */
        if (css_display_spells(d, CSS_KEYWORD_NONE)) return false;
        c->kind = table_box_kind(d);
        return true;
    }
    case LXB_DOM_NODE_TYPE_TEXT:
        /* §9.2.2.1's white-space rule reads an inherited property from the run's own DOM parent, not from
           `parent` (css-display-3 §2.5's Note keeps inheritance on the document tree); the predicate derives
           it and takes no element (see core/layout/block_flow.h). */
        return block_flow_text_child_generates_box(n);
    case LXB_DOM_NODE_TYPE_COMMENT:
    case LXB_DOM_NODE_TYPE_PROCESSING_INSTRUCTION:
    case LXB_DOM_NODE_TYPE_DOCUMENT_TYPE:
        return false;
    default:
        DFAILF("%s, a child of the table box %s: a node type CSS 2 §9.2 Controlling box generation does not "
               "describe. The tree this walk iterates holds elements, text, comments, processing instructions "
               "and a doctype; find the writer that inserted it",
               box_subject_node(n, nbuf, sizeof nbuf), box_subject(parent, pbuf, sizeof pbuf));
        return false;
    }
}

/* `parent`'s child boxes, in box-tree order, each classified by `tb_classify`. Answers the count and stores a
   newly allocated array at `*out`, which the caller frees. Children come from core/layout/box_tree.h, per
   css-display-3 §2.5 "Box Generation: the none and contents keywords" ("the element must be treated as if it
   had been replaced in the element tree by its contents"; its Note names anonymous box generation), so a
   `display: contents` row's cells are children of the table box and "consecutive siblings" means consecutive
   in that sequence. The array exists because every §17.2.1 rule reads a child's neighbours; callers index it
   and never step siblings. Where `table` exists it is an anonymous table member of `parent`'s sequence
   (box_tree.h's `BOX_TREE_TABLE`) and the walk is over that table's own members. */
static size_t tb_children(lxb_dom_element_t *parent, BoxTreeChild table, TbChild **out)
{
    bool anon = box_tree_child_exists(table);
    BoxTreeChild m;
    TbChild *v = NULL, c;
    size_t cnt = 0, cap = 0;

    *out = NULL;
    for (m = anon ? box_tree_table_first_child(table) : box_tree_first_child(parent); box_tree_child_exists(m);
         m = anon ? box_tree_table_next_sibling(parent, table, m) : box_tree_next_sibling(parent, m)) {
        if (!tb_classify(parent, m, &c)) continue;
        v = tb_reserve(v, cnt, &cap, sizeof *v);
        v[cnt++] = c;
    }
    *out = v;
    return cnt;
}

/* The element a surviving child of a table-box kind is; only a source-document element is classified as one. */
static lxb_dom_element_t *tb_element(const TbChild *c)
{
    return lxb_dom_interface_element(box_tree_child_node(c->m));
}

/* The member at index `j` of a surviving list of `n`, or the end of the sequence past it: a range's `end`. */
static BoxTreeChild tb_at(const TbChild *v, size_t n, size_t j)
{
    return j < n ? v[j].m : box_tree_child_of_node(NULL);
}

/* ---- §17.2.1's first stage, "Remove irrelevant boxes" ------------------------------------------------------- */

/* The stage's first two rules over the child boxes of a parent of type `pk`, in place; answers how many survive.
   Its third and fourth rules, which remove "an anonymous inline box that contains only white space" beside table
   parts, are Chrome's rule instead: a Text node of white space alone generates no box in a table, row group,
   row, column or column group whatever its neighbours (core/layout/box_tree.c's `bt_table_white_space`, with
   the measurement), and every other white space box is kept: Chrome for Testing 155.0.8059.84 (paint6 profile)
   keeps a generated `content: " "` under `pre` beside a cell in a row and between two cells, which the third
   and fourth rules remove. */
static size_t tb_remove_irrelevant(TableBoxKind pk, TbChild *v, size_t n)
{
    size_t i, kept = 0;

    /* Rule 1: "All child boxes of a 'table-column' parent are treated as if they had 'display: none'." */
    if (pk == TABLE_BOX_COLUMN) return 0;
    /* Rule 2: "If a child C of a 'table-column-group' parent is not a 'table-column' box, then it is treated as
       if it had 'display: none'." */
    for (i = 0; i < n; i++)
        if (pk != TABLE_BOX_COLUMN_GROUP || v[i].kind == TABLE_BOX_COLUMN) v[kept++] = v[i];
    return kept;
}

/* ---- §17.2.1's second stage, "Generate missing child wrappers" ---------------------------------------------- */

typedef struct {
    TableBoxRow *v;
    size_t n, cap;
} TbRowSink;

/* The row group boxes §17.2's display order visits, recorded by the walk that emits the rows, so groups and
   rows share one ordering. */
typedef struct {
    TableBoxRowGroup *v;
    size_t n, cap;
} TbGroupSink;

static void tb_group_push(TbGroupSink *s, lxb_dom_element_t *element, size_t first, size_t nrows)
{
    s->v = (TableBoxRowGroup *) tb_reserve(s->v, s->n, &s->cap, sizeof *s->v);
    s->v[s->n].element = element;
    s->v[s->n].first = first;
    s->v[s->n].nrows = nrows;
    s->n++;
}

static void tb_row_push(TbRowSink *s, lxb_dom_element_t *element, lxb_dom_element_t *group,
                        BoxTreeChild first, BoxTreeChild end, TableBoxCell *cells, size_t ncells)
{
    s->v = (TableBoxRow *) tb_reserve(s->v, s->n, &s->cap, sizeof *s->v);
    s->v[s->n].element = element;
    s->v[s->n].group = group;
    s->v[s->n].first = first;
    s->v[s->n].end = end;
    s->v[s->n].cells = cells;
    s->v[s->n].ncells = ncells;
    s->n++;
}

/* §17.2.1's second stage, third rule, over the surviving child boxes `[from, to)` of one row box: "If a child C
   of a 'table-row' box is not a 'table-cell', then generate an anonymous 'table-cell' box around C and all
   consecutive siblings of C that are not 'table-cell' boxes."
   `v`/`n` is the whole surviving list and `[from, to)` the row's slice (they differ for an anonymous row,
   whose children are a run of its parent's list); the member past the slice is what `end` names. `container`
   is the element whose sequence `v` was taken from. */
static size_t tb_cells(lxb_dom_element_t *container, const TbChild *v, size_t n, size_t from, size_t to,
                       TableBoxCell **out)
{
    TableBoxCell *cells = NULL;
    size_t cap = 0, cnt = 0, i = from;

    *out = NULL;
    while (i < to) {
        lxb_dom_element_t *el = NULL;
        size_t j;

        if (v[i].kind == TABLE_BOX_CELL) {
            el = tb_element(&v[i]);
            j = i + 1;
        } else {
            for (j = i; j < to && v[j].kind != TABLE_BOX_CELL; j++) { }
            el = css_cascade_pass_anonymous_cell(container, v[i].m.node, v[i].m.kind);
        }
        cells = (TableBoxCell *) tb_reserve(cells, cnt, &cap, sizeof *cells);
        cells[cnt++].element = el;
        i = j;
    }
    *out = cells;
    return cnt;
}

/* The same rule over a 'table-row' element's own child list, with `TABLE_BOX_ROW` as the tabular container. */
static size_t tb_cells_of_row_element(lxb_dom_element_t *row, TableBoxCell **out)
{
    TbChild *v = NULL;
    size_t n = tb_children(row, box_tree_child_of_node(NULL), &v);
    size_t cnt;

    n = tb_remove_irrelevant(TABLE_BOX_ROW, v, n);
    cnt = tb_cells(row, v, n, 0, n, out);
    layout_job_scratch_free(v);
    return cnt;
}

/* §17.2.1's second stage, second rule, over one row group box: "If a child C of a row group box is not a
   'table-row' box, then generate an anonymous 'table-row' box around C and all consecutive siblings of C that
   are not 'table-row' boxes." */
static void tb_rows_of_group(lxb_dom_element_t *group, TableBoxKind gk, TbRowSink *sink)
{
    TbChild *v = NULL;
    size_t n = tb_children(group, box_tree_child_of_node(NULL), &v);
    size_t i = 0;

    n = tb_remove_irrelevant(gk, v, n);
    while (i < n) {
        TableBoxCell *cells = NULL;
        size_t ncells, j;

        if (v[i].kind == TABLE_BOX_ROW) {
            lxb_dom_element_t *row = tb_element(&v[i]);

            ncells = tb_cells_of_row_element(row, &cells);
            j = i + 1;
            tb_row_push(sink, row, group, v[i].m, tb_at(v, n, j), cells, ncells);
        } else {
            for (j = i; j < n && v[j].kind != TABLE_BOX_ROW; j++) { }
            ncells = tb_cells(group, v, n, i, j, &cells);
            tb_row_push(sink, NULL, group, v[i].m, tb_at(v, n, j), cells, ncells);
        }
        i = j;
    }
    layout_job_scratch_free(v);
}

/* One row group box visited: its rows go to `sink` and, if asked, the box goes to `gsink` with the rows it
   contributed. The range is taken around the call, which is the only moment an empty `<tbody></tbody>` is
   distinguishable. */
static void tb_visit_group(lxb_dom_element_t *group, TableBoxKind gk, TbRowSink *sink, TbGroupSink *gsink)
{
    size_t first = sink->n;

    tb_rows_of_group(group, gk, sink);
    if (gsink != NULL) tb_group_push(gsink, group, first, sink->n - first);
}

size_t table_box_anonymous_cells(lxb_dom_element_t *part, lxb_dom_element_t ***out)
{
    TableBoxKind pk = table_box_kind(css_computed_display(part));
    lxb_dom_element_t **cells = NULL;
    TbChild *v = NULL;
    size_t n, i, cnt = 0, cap = 0;
    bool in_run = false;
    char pbuf[160];

    DCHECKF(table_box_kind_is_tabular_container(pk),
            "%s: anonymous cells were asked of a box that is not a table, row group or row",
            box_subject(part, pbuf, sizeof pbuf));
    n = tb_children(part, box_tree_child_of_node(NULL), &v);
    n = tb_remove_irrelevant(pk, v, n);
    for (i = 0; i < n; i++) {
        /* A proper table child of a row or a row group is inside an anonymous table, which is content. */
        bool content = v[i].kind != TABLE_BOX_CELL &&
                       (box_tree_child_is_table(v[i].m) || !table_box_kind_is_proper_table_child(v[i].kind));

        if (content && !in_run) {
            cells = tb_reserve(cells, cnt, &cap, sizeof *cells);
            cells[cnt++] = css_cascade_pass_anonymous_cell(part, v[i].m.node, v[i].m.kind);
        }
        in_run = content;
    }
    layout_job_scratch_free(v);
    *out = cells;
    return cnt;
}

/* ---- the answer -------------------------------------------------------------------------------------------- */

TableRef table_ref_of_element(lxb_dom_element_t *table)
{
    TableRef r = { table, NULL, NULL };

    DCHECK(table != NULL, "CSS 2.1 §17.2's table box was asked for of no element");
    return r;
}

TableRef table_ref_of_member(lxb_dom_element_t *container, BoxTreeChild table)
{
    TableRef r = { NULL, container, table.node };

    DCHECK(container != NULL && box_tree_child_is_table(table) && box_tree_parent(table) == container,
           "CSS 2.1 §17.2.1's anonymous table box was asked for of a member that is not one, or with a container "
           "whose sequence does not hold it");
    return r;
}

bool table_ref_same(TableRef a, TableRef b)
{
    if (a.element != NULL || b.element != NULL) return a.element == b.element;
    return a.container == b.container && a.first == b.first;
}

/* `table`'s shape: an element alone, or a container and a run's first node with no element. */
static void tb_ref_check(TableRef table, const char *asked)
{
    DCHECKF(table.element != NULL ? table.container == NULL && table.first == NULL
                                  : table.container != NULL && table.first != NULL,
            "CSS 2.1 §17.2's %s were asked of a table box that is neither an element's (element set, the rest "
            "NULL) nor §17.2.1's anonymous one (no element, a container and its run's first node)", asked);
}

lxb_dom_element_t *table_ref_key(TableRef table)
{
    tb_ref_check(table, "question keys");
    DCHECK(table.element != NULL || table.first->type == LXB_DOM_NODE_TYPE_ELEMENT,
           "an anonymous table's run opens at a node that is no element, and §17.2.1's parts are elements");
    return table.element != NULL ? table.element : lxb_dom_interface_element(table.first);
}

lxb_dom_element_t *table_ref_key_holder(lxb_dom_element_t *key)
{
    BoxTreeChild run = { .node = lxb_dom_interface_node(key), .kind = BOX_TREE_TABLE };

    return table_box_kind_generates_table_box(table_box_kind(css_computed_display(key))) ? key : box_tree_parent(run);
}

TableRef table_ref_of_key(lxb_dom_element_t *key)
{
    BoxTreeChild run;

    DCHECK(key != NULL, "a table box was asked for of no question key");
    if (table_box_kind_generates_table_box(table_box_kind(css_computed_display(key))))
        return table_ref_of_element(key);
    run.node = lxb_dom_interface_node(key);
    run.kind = BOX_TREE_TABLE;
    DCHECK(box_tree_is_table_part(box_tree_parent(run), box_tree_child_of_node(run.node)),
           "a table question's key is neither a table element nor a part an anonymous table's run can open at");
    return table_ref_of_member(box_tree_parent(run), run);
}

/* The table box's own kind, with the caller's classification asserted rather than re-decided. An anonymous
   table's is §17.2.1's third stage's: "If C's parent is an inline box, then T must be an inline-table box;
   otherwise it must be a table box." */
static TableBoxKind tb_table_kind(TableRef ref, const char *asked)
{
    lxb_dom_element_t *table = ref.element;
    CssDisplay d;
    TableBoxKind tk;
    char nbuf[160];

    tb_ref_check(ref, asked);
    if (table == NULL)
        return css_computed_display_is(ref.container, CSS_KEYWORD_INLINE) ? TABLE_BOX_INLINE_TABLE : TABLE_BOX_TABLE;
    d = css_computed_display(table);
    tk = table_box_kind(d);
    DCHECKF(table_box_kind_generates_table_box(tk),
            "%s: CSS 2.1 §17.2's %s were asked of an element that does not generate a TABLE box — its computed "
            "`display` is neither `table` nor `inline-table`. Every rule this component runs is stated over "
            "\"a 'table' or 'inline-table' box\", and answering for a box that is not one would report a row "
            "list for a container that has none. A caller classifies with `table_box_kind` first; this is that "
            "classification and this test having come apart",
            box_subject(table, nbuf, sizeof nbuf), asked);
    return tk;
}

/* The child boxes of table box `table`: an element's own sequence, or an anonymous table's run. */
static size_t tb_ref_children(TableRef table, TbChild **out)
{
    BoxTreeChild member = { table.first, BOX_TREE_TABLE };

    if (table.element != NULL) return tb_children(table.element, box_tree_child_of_node(NULL), out);
    return tb_children(table.container, member, out);
}

/* §17.2.1's second stage over a whole table box, run once for both answers: `sink` gets the rows and `gsink`,
   if passed, the row group boxes. The display order, the anonymous-box rules and "only the first is rendered
   as a header" are stated here only. */
static void tb_generate(TableRef table, const char *asked, TbRowSink *sink, TbGroupSink *gsink)
{
    TbChild *v = NULL;
    TableBoxKind tk;
    size_t n, i, k, hdr, ftr;

    tk = tb_table_kind(table, asked);
    n = tb_ref_children(table, &v);
    n = tb_remove_irrelevant(tk, v, n);
    /* §17.2's two exceptions to source order apply to one group each: "If a table contains multiple elements
       with 'display: table-header-group', only the first is rendered as a header; the others are treated as if
       they had 'display: table-row-group'", likewise the footer. Later ones fall through the row-group arm. */
    hdr = n;
    ftr = n;
    for (i = 0; i < n; i++) {
        if (hdr == n && v[i].kind == TABLE_BOX_HEADER_GROUP) hdr = i;
        if (ftr == n && v[i].kind == TABLE_BOX_FOOTER_GROUP) ftr = i;
    }
    /* "for visual formatting, the row group is always displayed before all other rows and row groups and after
       any top captions": captions are the wrapper's (§17.4), so here only the header's rows come first. */
    if (hdr < n)
        tb_visit_group(tb_element(&v[hdr]), TABLE_BOX_HEADER_GROUP, sink, gsink);
    i = 0;
    while (i < n) {
        TableBoxCell *cells = NULL;
        size_t ncells, j;

        if (i == hdr || i == ftr) {
            i++;
            continue;
        }
        if (table_box_kind_is_row_group(v[i].kind)) {
            tb_visit_group(tb_element(&v[i]), v[i].kind, sink, gsink);
            i++;
            continue;
        }
        if (v[i].kind == TABLE_BOX_ROW) {
            lxb_dom_element_t *row = tb_element(&v[i]);

            ncells = tb_cells_of_row_element(row, &cells);
            j = i + 1;
            tb_row_push(sink, row, NULL, v[i].m, tb_at(v, n, j), cells, ncells);
            i = j;
            continue;
        }
        /* A column, column group or caption is a proper table child that generates no row: columns "are not
           rendered (exactly as if they had 'display: none')", and captions are the wrapper's (§17.4,
           `table_box_captions`). Skipping them keeps a run they interrupt from becoming one anonymous row. */
        if (table_box_kind_is_proper_table_child(v[i].kind)) {
            i++;
            continue;
        }
        /* §17.2.1's second stage, first rule: "If a child C of a 'table' or 'inline-table' box is not a proper
           table child, then generate an anonymous 'table-row' box around C and all consecutive siblings of C
           that are not proper table children." */
        for (j = i; j < n && !table_box_kind_is_proper_table_child(v[j].kind); j++) { }
        ncells = tb_cells(table.element != NULL ? table.element : table.container, v, n, i, j, &cells);
        /* An anonymous table's run is parts and members that generate no box between them (white space that
           generates one ends the run, core/layout/box_tree.c), so its anonymous row wraps element cells only,
           and `container`'s sequence, which yields the table and not its parts, is never stepped for one. */
        for (k = 0; table.element == NULL && k < ncells; k++)
            DCHECK(pseudo_element_anonymous_cell(cells[k].element) == NULL,
                   "CSS 2.1 §17.2.1's anonymous table generated an anonymous cell; its run holds only parts");
        tb_row_push(sink, NULL, NULL, v[i].m, tb_at(v, n, j), cells, ncells);
        i = j;
    }
    if (ftr < n)
        tb_visit_group(tb_element(&v[ftr]), TABLE_BOX_FOOTER_GROUP, sink, gsink);
    layout_job_scratch_free(v);
}

size_t table_box_rows(TableRef table, TableBoxRow **out)
{
    TbRowSink sink;

    DCHECK(out != NULL,
           "CSS 2.1 §17.2.1's box generation was asked for a table's rows with nowhere to put them. A count "
           "alone names no row and no cell, so a caller holding one would know how many grid rows §17.5's "
           "first rule gives the table and have no way to reach any of them — which is the whole of what this "
           "entry is asked for");
    sink.v = NULL;
    sink.n = 0;
    sink.cap = 0;
    *out = NULL;
    tb_generate(table, "rows", &sink, NULL);
    *out = sink.v;
    return sink.n;
}

size_t table_box_row_groups(TableRef table, TableBoxRowGroup **out)
{
    TbRowSink sink;
    TbGroupSink gsink;

    DCHECK(out != NULL,
           "CSS 2.1 §17.2's row group boxes were asked for with nowhere to put them. A count alone names no "
           "box and no grid row, so a caller holding one could not tell which group it had counted — and the "
           "EMPTY row group box this entry exists to report is exactly the one that is indistinguishable from "
           "its neighbours by anything but its place in this array");
    sink.v = NULL;
    sink.n = 0;
    sink.cap = 0;
    gsink.v = NULL;
    gsink.n = 0;
    gsink.cap = 0;
    *out = NULL;
    /* The rows are generated and released: a group's `first` is a count of rows emitted before it. Nothing is
       cached (layout is per-flow state solver/dom_cow.h does not swap). */
    tb_generate(table, "row groups", &sink, &gsink);
    table_box_rows_free(sink.v, sink.n);
    *out = gsink.v;
    return gsink.n;
}

void table_box_rows_free(TableBoxRow *rows, size_t nrows)
{
    size_t i;

    DCHECK(rows != NULL || nrows == 0,
           "a table's rows were released as a NULL array with a non-zero count — `table_box_rows` stores NULL "
           "only for a count of zero, so the two have been carried apart since it answered");
    for (i = 0; i < nrows; i++)
        layout_job_scratch_free(rows[i].cells);
    layout_job_scratch_free(rows);
}

/* §17.2's box nesting read upward. Between a cell and its table box stand only a row and a row group (a column
   only a column group); the climb stops at the first box parent that generates the table, or whose sequence
   wraps the climb's last box in an anonymous table (core/layout/box_tree.h's `box_tree_is_table_part`). */
TableRef table_box_table_of(lxb_dom_element_t *internal)
{
    lxb_dom_element_t *cur = internal, *p;
    char nbuf[160], pbuf[160];

    DCHECK(internal != NULL, "CSS 2.1 §17.2's box nesting was asked for the table box of no element");
    {
        CssDisplay d = css_computed_display(internal);
        TableBoxKind k = table_box_kind(d);

        DCHECKF(table_box_kind_is_internal(k),
                "%s: CSS 2.1 §17.2's box nesting was asked which TABLE BOX this box is inside, and it is not "
                "an INTERNAL table box — §17.2's own definition is \"A 'table-cell' box, 'table-row' box, row "
                "group box, 'table-column' box, or 'table-column-group' box\". A 'table-caption' is the near "
                "miss: §17.4 Tables in the visual formatting model puts it in the table WRAPPER box beside the "
                "table box, not inside it", box_subject(internal, nbuf, sizeof nbuf));
    }
    for (;;) {
        TableBoxKind k;

        BoxTreeChild c = box_tree_child_of_node(lxb_dom_interface_node(cur));

        p = box_tree_parent(c);
        DCHECKF(p != NULL,
                "%s: CSS 2.1 §17.2's box nesting climbed off the top of the box tree from an internal table box; "
                "the root element's box is a block container, which holds the anonymous table around its run",
                box_subject(internal, nbuf, sizeof nbuf));
        k = table_box_kind(css_computed_display(p));
        if (table_box_kind_generates_table_box(k)) return table_ref_of_element(p);
        if (box_tree_is_table_part(p, c)) return table_ref_of_member(p, box_tree_table_holding(p, c.node));
        /* Not wrapped there, so `cur` is properly parented: a row or cell in a row group, a cell in a row, a
           column in a column group. */
        DCHECKF(table_box_kind_is_internal(k) && k != TABLE_BOX_CELL,
                "%s: CSS 2.1 §17.2's box nesting climbed into %s, a box that holds internal table boxes only "
                "inside an anonymous table, and its sequence did not wrap the climbed box in one",
                box_subject(internal, nbuf, sizeof nbuf), box_subject(p, pbuf, sizeof pbuf));
        cur = p;
    }
}

lxb_dom_element_t *table_ref_inherited_style(TableRef table)
{
    tb_ref_check(table, "inherited properties");
    return table.element != NULL ? table.element : table.container;
}

const char *table_ref_subject(TableRef table, char *buf, size_t cap)
{
    char part[160];

    tb_ref_check(table, "subject");
    if (table.element != NULL) return box_subject(table.element, buf, cap);
    snprintf(buf, cap, "the anonymous table opening at %s", box_subject_node(table.first, part, sizeof part));
    return buf;
}

BoxTreeChild table_ref_first_child(TableRef table)
{
    BoxTreeChild member = { table.first, BOX_TREE_TABLE };

    tb_ref_check(table, "child boxes");
    if (table.element != NULL) return box_tree_first_child(table.element);
    return box_tree_table_first_child(member);
}

BoxTreeChild table_ref_next_sibling(TableRef table, BoxTreeChild child)
{
    BoxTreeChild member = { table.first, BOX_TREE_TABLE };

    tb_ref_check(table, "child boxes");
    if (table.element != NULL) return box_tree_next_sibling(table.element, child);
    return box_tree_table_next_sibling(table.container, member, child);
}

/* The sequences a row group's, a row's or a column group's member `m` of a table's sequence adds to §17.2.1's
   walk: its own, and for a row group each of its rows'. Any other member's contents are not walked. */
static bool tb_member_ask(BoxTreeChild m)
{
    lxb_dom_element_t *el;
    TableBoxKind k;
    BoxTreeChild r;

    if (box_tree_child_is_generated(m) || box_tree_child_node(m)->type != LXB_DOM_NODE_TYPE_ELEMENT) return true;
    el = lxb_dom_interface_element(box_tree_child_node(m));
    k = table_box_kind(css_computed_display(el));
    if (k != TABLE_BOX_ROW && k != TABLE_BOX_COLUMN_GROUP && !table_box_kind_is_row_group(k)) return true;
    if (!box_tree_children_style_ask(el)) return false;
    if (k == TABLE_BOX_ROW || k == TABLE_BOX_COLUMN_GROUP) return true;
    for (r = box_tree_first_child(el); box_tree_child_exists(r); r = box_tree_next_sibling(el, r)) {
        lxb_dom_node_t *n = box_tree_child_node(r);

        if (box_tree_child_is_generated(r) || n->type != LXB_DOM_NODE_TYPE_ELEMENT) continue;
        if (table_box_kind(css_computed_display(lxb_dom_interface_element(n))) == TABLE_BOX_ROW &&
            !box_tree_children_style_ask(lxb_dom_interface_element(n)))
            return false;
    }
    return true;
}

bool table_box_ask(TableRef table)
{
    BoxTreeChild m;

    tb_ref_check(table, "box generation's styles");
    if (!box_tree_children_style_ask(table.element != NULL ? table.element : table.container)) return false;
    for (m = table_ref_first_child(table); box_tree_child_exists(m); m = table_ref_next_sibling(table, m))
        if (!tb_member_ask(m)) return false;
    return true;
}

bool table_box_table_of_ask(lxb_dom_element_t *internal, TableRef *out)
{
    lxb_dom_element_t *cur = internal, *p;

    DCHECK(internal != NULL && out != NULL, "CSS 2.1 §17.2's table box was asked of no element or nowhere");
    if (!cssom_style_ask(internal)) return false;
    /* The climb `table_box_table_of` takes, each box parent's sequence asked before its kind is read there. */
    for (;;) {
        BoxTreeChild c = box_tree_child_of_node(lxb_dom_interface_node(cur));

        p = box_tree_parent(c);
        if (p == NULL) break;
        if (!box_tree_children_style_ask(p)) return false;
        if (table_box_kind_generates_table_box(table_box_kind(css_computed_display(p))) ||
            box_tree_is_table_part(p, c))
            break;
        cur = p;
    }
    *out = table_box_table_of(internal);
    return table_box_ask(*out);
}

size_t table_box_captions(TableRef table, lxb_dom_element_t ***out)
{
    TbChild *v = NULL;
    lxb_dom_element_t **caps = NULL;
    TableBoxKind tk;
    size_t n, i, cnt = 0, cap = 0;

    DCHECK(out != NULL,
           "CSS 2.1 §17.4's caption boxes were asked for with nowhere to put them — a count alone names no box "
           "for §17.4's wrapper to contain");
    *out = NULL;
    tk = tb_table_kind(table, "caption boxes");
    n = tb_ref_children(table, &v);
    n = tb_remove_irrelevant(tk, v, n);
    for (i = 0; i < n; i++) {
        if (v[i].kind != TABLE_BOX_CAPTION) continue;
        caps = (lxb_dom_element_t **) tb_reserve(caps, cnt, &cap, sizeof *caps);
        caps[cnt] = tb_element(&v[i]);
        cnt++;
    }
    layout_job_scratch_free(v);
    *out = caps;
    return cnt;
}

static void tb_column_push(TableBoxColumn **v, size_t *n, size_t *cap, lxb_dom_element_t *column,
                           lxb_dom_element_t *group)
{
    *v = (TableBoxColumn *) tb_reserve(*v, *n, cap, sizeof **v);
    (*v)[*n].column = column;
    (*v)[*n].group = group;
    (*n)++;
}

size_t table_box_columns(TableRef table, TableBoxColumn **out)
{
    TbChild *v = NULL;
    TableBoxColumn *cols = NULL;
    TableBoxKind tk;
    size_t n, i, cnt = 0, cap = 0;

    DCHECK(out != NULL, "CSS 2.1 §17.2's column boxes were asked for with nowhere to put them");
    *out = NULL;
    tk = tb_table_kind(table, "column boxes");
    n = tb_ref_children(table, &v);
    n = tb_remove_irrelevant(tk, v, n);
    for (i = 0; i < n; i++) {
        if (v[i].kind == TABLE_BOX_COLUMN) {
            tb_column_push(&cols, &cnt, &cap, tb_element(&v[i]), NULL);
        } else if (v[i].kind == TABLE_BOX_COLUMN_GROUP) {
            lxb_dom_element_t *group = tb_element(&v[i]);
            TbChild *g = NULL;
            size_t gn = tb_children(group, box_tree_child_of_node(NULL), &g), k;

            /* The first stage's second rule leaves only the group's 'table-column' children. */
            gn = tb_remove_irrelevant(TABLE_BOX_COLUMN_GROUP, g, gn);
            for (k = 0; k < gn; k++) tb_column_push(&cols, &cnt, &cap, tb_element(&g[k]), group);
            if (gn == 0) tb_column_push(&cols, &cnt, &cap, NULL, group);
            layout_job_scratch_free(g);
        }
    }
    layout_job_scratch_free(v);
    *out = cols;
    return cnt;
}
