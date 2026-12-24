/* css-display-3 §1 "Introduction"'s box tree on its child axis: §2.5's `contents` splice, css-lists-3 §3.1's
   marker member, css-pseudo-4 §4.1's ::before and ::after members, the text sequences of an input button and
   of a generated box, and CSS 2.1 §17.2.1's anonymous table. See box_tree.h for the contract and for why the
   member is a pair rather than a node. */
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/dom/dom.h>

#include "check.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_cascade_pass.h"        /* the record an anonymous cell is */
#include "core/css/css_style_declaration.h"   /* the style ask a child walk makes before its reads */
#include "core/dom/flat_tree.h"
#include "core/dom/pseudo_element.h"
#include "core/layout/block_flow.h"     /* the white-space character set a run passes over */
#include "core/layout/box_subject.h"
#include "core/layout/box_tree.h"
#include "core/layout/button_label.h"
#include "core/layout/image_fallback.h"
#include "core/layout/control_text.h"
#include "core/layout/flow_placement.h"   /* where a stopped children style ask holds its place */
#include "core/layout/generated_content.h"
#include "core/layout/layout_job.h"       /* the resting drive and its allowance */
#include "core/layout/list_box.h"
#include "core/layout/list_marker.h"
#include "core/layout/table_box.h"        /* §17.2's box types the third stage is stated over */

/* A zero-initialised member is a source-document node. */
_Static_assert(BOX_TREE_NODE == 0, "a zero-initialised box-tree child must be a source-document node");

#define BT_BEFORE LXB_CSS_SELECTOR_PSEUDO_ELEMENT_BEFORE
#define BT_AFTER  LXB_CSS_SELECTOR_PSEUDO_ELEMENT_AFTER
#define BT_MARKER LXB_CSS_SELECTOR_PSEUDO_ELEMENT_MARKER

static BoxTreeChild bt_end(void)
{
    return box_tree_child_of_node(NULL);
}

/* `<li> (display `list-item`)::marker`, `<input> (…) text`, or the node's own subject for a source member. */
static const char *bt_subject(BoxTreeChild c, char *buf, size_t cap)
{
    char inner[160];

    if (!box_tree_child_is_generated(c)) return box_subject_node(c.node, buf, cap);
    snprintf(buf, cap, "%s%s", box_subject_node(c.node, inner, sizeof inner),
             box_tree_child_is_marker(c) ? "::marker" : box_tree_child_is_table(c) ? "'s anonymous table" : " text");
    return buf;
}

/* The box whose sequence `box`'s members are taken from: its own, or an anonymous cell's container's. */
static lxb_dom_element_t *bt_sequence_box(lxb_dom_element_t *box)
{
    const PseudoElement *cell = pseudo_element_anonymous_cell(box);

    return cell != NULL ? cell->originating : box;
}

/* Is this node one §2.5 replaces by its contents? Only an element with the computed value `contents`: the
   other keyword elides the subtree ("The element and its descendants generate no boxes or text sequences"),
   so a `none` element answers FALSE and stays in the sequence for each walk's own arm to skip. */
static bool bt_is_spliced(lxb_dom_node_t *n)
{
    CssDisplay d;
    bool spliced;

    if (n->type != LXB_DOM_NODE_TYPE_ELEMENT) return false;
    d = css_computed_display(lxb_dom_interface_element(n));
    spliced = css_display_spells(d, CSS_KEYWORD_CONTENTS);
    return spliced;
}

/* The ::before or ::after box of `e` as a node, or NULL. */
static lxb_dom_node_t *bt_generated(lxb_dom_element_t *e, lxb_css_selector_pseudo_element_id_t id)
{
    lxb_dom_element_t *g = generated_content_box(e, id);

    return g != NULL ? lxb_dom_interface_node(g) : NULL;
}

/* Whether `e`'s content is a text sequence rather than its flat-tree children: an input button's label (HTML
   §15.5.12: "its contents are expected to be the text of the element's value attribute"), a text control's or a
   drop-down box's text (core/layout/control_text.h), an option's `label` attribute (core/layout/list_box.h) or a
   generated box's `content` text. A generated box with no text has no member, as an empty string lays out nothing. */
static bool bt_has_text(lxb_dom_element_t *e)
{
    size_t len = 0;

    if (button_label_generated(e) || list_box_option_shows_label(e) || image_fallback_of(e) == IMAGE_FALLBACK_TEXT) return true;
    if (control_text_kind(e) != CONTROL_TEXT_NONE) {
        control_text(e, &len);
        return len != 0;
    }
    if (pseudo_element_from(e) == NULL) return false;
    generated_content_text(e, &len);
    return len != 0;
}

/* The first or last flat-tree child of `e`'s content, or NULL for a control that shows a text in place of its children: a
   textarea's are its default value and a drop-down box's its closed picker's. */
static lxb_dom_node_t *bt_content_end(lxb_dom_element_t *e, bool first)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(e);

    if (control_text_kind(e) != CONTROL_TEXT_NONE) return NULL;
    return first ? flat_tree_first_child(n) : flat_tree_last_child(n);
}

static BoxTreeChild bt_text_of(lxb_dom_element_t *e)
{
    BoxTreeChild c = { lxb_dom_interface_node(e), BOX_TREE_TEXT };

    return c;
}

/* The member a list item's sequence opens with when it has a marker box (css-lists-3 §3.1). */
static BoxTreeChild bt_marker_of(lxb_dom_element_t *box)
{
    BoxTreeChild c = { lxb_dom_interface_node(box), BOX_TREE_MARKER };

    return c;
}

/* Where in element `e`'s own content a walk stands. Forward: before its inside ::marker, before its ::before, at its
   content (its text sequence or its first flat-tree child), at its ::after, past them all. Backward the same slots are
   taken in the opposite order, with BT_AT_EXIT standing before its ::marker. */
typedef enum { BT_AT_MARKER, BT_AT_BEFORE, BT_AT_CONTENT, BT_AT_AFTER, BT_AT_EXIT } BtSlot;

/* A walk's place: in `e`'s content at `slot`, or, where `cand` is not NULL, at that node of `e`'s content. */
typedef struct {
    lxb_dom_element_t *e;
    BtSlot slot;
    lxb_dom_node_t *cand;
} BtAt;

/* The asks a walk in ask mode makes before a read: false, with `*ok` cleared, at the first that parked. */
static bool bt_ask_gc(lxb_dom_element_t *e, lxb_css_selector_pseudo_element_id_t id, bool *ok)
{
    if (ok == NULL || generated_content_box_ask(e, id)) return true;
    *ok = false;
    return false;
}

static bool bt_ask_marker(lxb_dom_element_t *e, bool *ok)
{
    if (ok == NULL || list_marker_ask(e)) return true;
    *ok = false;
    return false;
}

/* The box of `e`'s inside ::marker as a node, or NULL. */
static lxb_dom_node_t *bt_inside_marker(lxb_dom_element_t *e)
{
    lxb_dom_element_t *m = list_marker_inside(e);

    return m != NULL ? lxb_dom_interface_node(m) : NULL;
}

static bool bt_ask_text(lxb_dom_element_t *e, bool *ok)
{
    if (ok == NULL || pseudo_element_from(e) == NULL || generated_content_text_ask(e)) return true;
    *ok = false;
    return false;
}

static bool bt_ask_style(lxb_dom_node_t *n, bool *ok)
{
    if (ok == NULL || n->type != LXB_DOM_NODE_TYPE_ELEMENT || cssom_style_ask(lxb_dom_interface_element(n)))
        return true;
    *ok = false;
    return false;
}

/* The place after node `n` of some element's content. A ::before is followed by its originating element's
   content and an ::after by the end of it (css-pseudo-4 §4.1: "immediately before" and "immediately after" "the
   originating element's actual content"); a flat-tree node by its next sibling, or the end of its parent's
   children, where that parent's ::after stands. */
static BtAt bt_after_node(lxb_dom_node_t *n)
{
    PseudoElement *pe = n->type == LXB_DOM_NODE_TYPE_ELEMENT ? pseudo_element_from(lxb_dom_interface_element(n))
                                                             : NULL;
    lxb_dom_node_t *s, *p;

    if (pe != NULL)
        return (BtAt){ pe->originating, pe->id == BT_MARKER ? BT_AT_BEFORE : pe->id == BT_BEFORE ? BT_AT_CONTENT : BT_AT_EXIT,
                       NULL };
    s = flat_tree_next_sibling(n);
    p = flat_tree_parent(n);
    DCHECK(p != NULL && p->type == LXB_DOM_NODE_TYPE_ELEMENT,
           "a box-tree sequence was stepped from a node with no element flat-tree parent, so the node is in no "
           "element's content");
    return (BtAt){ lxb_dom_interface_element(p), BT_AT_AFTER, s };
}

/* `bt_after_node` read backward. */
static BtAt bt_before_node(lxb_dom_node_t *n)
{
    PseudoElement *pe = n->type == LXB_DOM_NODE_TYPE_ELEMENT ? pseudo_element_from(lxb_dom_interface_element(n))
                                                             : NULL;
    lxb_dom_node_t *s, *p;

    if (pe != NULL)
        return (BtAt){ pe->originating, pe->id == BT_MARKER ? BT_AT_EXIT : pe->id == BT_BEFORE ? BT_AT_MARKER : BT_AT_CONTENT,
                       NULL };
    s = flat_tree_prev_sibling(n);
    p = flat_tree_parent(n);
    DCHECK(p != NULL && p->type == LXB_DOM_NODE_TYPE_ELEMENT,
           "a box-tree sequence was stepped backward from a node with no element flat-tree parent");
    return (BtAt){ lxb_dom_interface_element(p), BT_AT_BEFORE, s };
}

/* Whether flat-tree node `n` of `box`'s content generates no box because it is a Text node of white space alone
   (or nothing) whose box parent `box` is a table, row group, row, column or column group box. CSS 2.1 §17.2.1's
   first stage removes such a box only beside table parts (its third and fourth rules), as css-tables-3 §2.2.1
   "Fixup Algorithm" does; Chrome removes it whatever its neighbours and its `white-space`, and keeps every other
   white space box, a text sequence's included. Measured in Chrome for Testing 155.0.8059.84 (paint6 profile):
   `<span>a</span> <span>b</span>` in a table, a row group or a row lays out as "ab" under `normal` and `pre`, and
   under `pre` a space beside a caption or a row in a row group or row is no box, while a generated `content: " "`
   there and a space between two cells in a block are. */
static bool bt_table_white_space(lxb_dom_element_t *box, lxb_dom_node_t *n)
{
    TableBoxKind k;

    if (n->type != LXB_DOM_NODE_TYPE_TEXT || !block_flow_text_is_all_document_white_space(n)) return false;
    k = table_box_kind(css_computed_display(box));
    return table_box_kind_is_tabular_container(k) || k == TABLE_BOX_COLUMN || k == TABLE_BOX_COLUMN_GROUP;
}

/* The first member of `box`'s sequence at or after `at`, where `at.e` is `box` or an element spliced into its
   sequence. A candidate node §2.5 splices is replaced by its own content from its start; past the end of a
   spliced element's content the walk continues after the element, and past `box`'s it ends. With `ok` the walk
   asks each style before its read, and answers the end with `*ok` cleared at the first that parked. Every
   step moves forward in a finite tree, so the loop ends. */
static BoxTreeChild bt_forward(lxb_dom_element_t *box, BtAt at, bool *ok)
{
    for (;;) {
        if (at.cand != NULL) {
            lxb_dom_node_t *c = at.cand;

            if (!bt_ask_style(c, ok)) return bt_end();
            if (bt_table_white_space(box, c)) {
                at = bt_after_node(c);
                continue;
            }
            if (!bt_is_spliced(c)) return box_tree_child_of_node(c);
            at = (BtAt){ lxb_dom_interface_element(c), BT_AT_BEFORE, NULL };
            continue;
        }
        switch (at.slot) {
        case BT_AT_MARKER:
            if (!bt_ask_marker(at.e, ok)) return bt_end();
            at.cand = bt_inside_marker(at.e);
            at.slot = BT_AT_BEFORE;
            break;
        case BT_AT_BEFORE:
            if (!bt_ask_gc(at.e, BT_BEFORE, ok)) return bt_end();
            at.cand = bt_generated(at.e, BT_BEFORE);
            at.slot = BT_AT_CONTENT;
            break;
        case BT_AT_CONTENT:
            if (!bt_ask_text(at.e, ok)) return bt_end();
            if (bt_has_text(at.e)) return bt_text_of(at.e);
            at.cand = bt_content_end(at.e, true);
            at.slot = BT_AT_AFTER;
            break;
        case BT_AT_AFTER:
            if (!bt_ask_gc(at.e, BT_AFTER, ok)) return bt_end();
            at.cand = bt_generated(at.e, BT_AFTER);
            at.slot = BT_AT_EXIT;
            break;
        case BT_AT_EXIT:
            if (at.e == box) return bt_end();
            at = bt_after_node(lxb_dom_interface_node(at.e));
            break;
        }
    }
}

/* `bt_forward` read backward: a spliced candidate is entered at its content's end. */
static BoxTreeChild bt_backward(lxb_dom_element_t *box, BtAt at)
{
    for (;;) {
        if (at.cand != NULL) {
            lxb_dom_node_t *c = at.cand;

            if (bt_table_white_space(box, c)) {
                at = bt_before_node(c);
                continue;
            }
            if (!bt_is_spliced(c)) return box_tree_child_of_node(c);
            at = (BtAt){ lxb_dom_interface_element(c), BT_AT_AFTER, NULL };
            continue;
        }
        switch (at.slot) {
        case BT_AT_AFTER:
            at.cand = bt_generated(at.e, BT_AFTER);
            at.slot = BT_AT_CONTENT;
            break;
        case BT_AT_CONTENT:
            if (bt_has_text(at.e)) return bt_text_of(at.e);
            at.cand = bt_content_end(at.e, false);
            at.slot = BT_AT_BEFORE;
            break;
        case BT_AT_BEFORE:
            at.cand = bt_generated(at.e, BT_BEFORE);
            at.slot = BT_AT_MARKER;
            break;
        case BT_AT_MARKER:
            at.cand = bt_inside_marker(at.e);
            at.slot = BT_AT_EXIT;
            break;
        case BT_AT_EXIT:
            if (at.e == box) return bt_end();
            at = bt_before_node(lxb_dom_interface_node(at.e));
            break;
        }
    }
}

/* The place after member `child` of `box`'s sequence: a marker heads the content, a text sequence is its
   element's whole content, and a node is followed as `bt_after_node` says. An anonymous table spans a run, which
   `bt_past_table` steps. */
static BtAt bt_after_member(lxb_dom_element_t *box, BoxTreeChild child)
{
    DCHECK(!box_tree_child_is_table(child), "the place after an anonymous table was asked of its first member alone");
    if (box_tree_child_is_marker(child)) return (BtAt){ box, BT_AT_BEFORE, NULL };
    if (box_tree_child_is_text(child)) return (BtAt){ lxb_dom_interface_element(child.node), BT_AT_AFTER, NULL };
    return bt_after_node(child.node);
}

/* The place before member `child`, `bt_after_member` read backward: an anonymous table's is its run's first
   part's, and a marker opens the sequence and has none. */
static BtAt bt_before_member(BoxTreeChild child)
{
    DCHECK(!box_tree_child_is_marker(child), "the place before a marker, which opens its sequence, was asked");
    if (box_tree_child_is_text(child)) return (BtAt){ lxb_dom_interface_element(child.node), BT_AT_BEFORE, NULL };
    return bt_before_node(child.node);
}

/* ---- CSS 2.1 §17.2.1's third stage, "Generate missing parents" ---------------------------------------------
   Its first rule wraps consecutive 'table-cell' boxes whose parent is not a 'table-row' in an anonymous row, and
   its second wraps consecutive misparented proper table children in an anonymous 'table' or 'inline-table' box.
   Each run of parts it wraps is one member of the sequence its parts are in, so every walk over the sequence
   meets the table rather than its parts; core/layout/table_box.h's first two stages run inside it. */

/* Whether member `c` of `box`'s sequence is a part of an anonymous table member of that sequence: one the third
   stage finds misparented once the second stage has wrapped `box`'s children. In a box that is not a table box
   (or is a cell or caption) every 'table-cell' and proper table child is, since the first rule's anonymous row
   is itself a proper table child. In a row the second stage wraps each child that is not a 'table-cell' in an
   anonymous cell, so a proper table child there is misparented; in a row group it first wraps each child that
   is not a 'table-row' in an anonymous row, so the same holds for its proper table children other than rows,
   and a cell there is the anonymous row's own. Consecutive parts share the anonymous cell the second stage
   generates, so one table around a run of them is the third stage's answer. A table box's children are proper
   or wrapped in an anonymous row, and the first stage removes a column's children and a column group's other
   than columns. */
static bool bt_is_table_part(lxb_dom_element_t *box, BoxTreeChild c)
{
    TableBoxKind k;

    if (box_tree_child_is_generated(c) || c.node->type != LXB_DOM_NODE_TYPE_ELEMENT) return false;
    k = table_box_kind(css_computed_display(lxb_dom_interface_element(c.node)));
    if (k != TABLE_BOX_CELL && !table_box_kind_is_proper_table_child(k)) return false;
    switch (table_box_kind(css_computed_display(bt_sequence_box(box)))) {
    case TABLE_BOX_TABLE:
    case TABLE_BOX_INLINE_TABLE:
    case TABLE_BOX_COLUMN:
    case TABLE_BOX_COLUMN_GROUP:
        return false;
    case TABLE_BOX_ROW:
        return k != TABLE_BOX_CELL;
    case TABLE_BOX_ROW_GROUP:
    case TABLE_BOX_HEADER_GROUP:
    case TABLE_BOX_FOOTER_GROUP:
        return k != TABLE_BOX_CELL && k != TABLE_BOX_ROW;
    case TABLE_BOX_NOT_A_TABLE_BOX:
    case TABLE_BOX_CELL:
    case TABLE_BOX_CAPTION:
        return true;
    }
    return false;
}

bool box_tree_is_table_part(lxb_dom_element_t *box, BoxTreeChild c)
{
    DCHECK(box != NULL && box_tree_child_exists(c) && box_tree_parent(c) == box,
           "a third-stage part was asked of a member that is not in the box's sequence");
    return bt_is_table_part(box, c);
}

/* A member between two parts that leaves them consecutive: a node CSS 2 §9.2 generates no box for (a comment, a
   processing instruction, a doctype, a `display: none` element, white space §9.2.2.1 collapses away). White space
   that generates a box ends the run: §17.2.1's first stage's fourth rule removes it "between two immediate
   siblings each of which is either an internal table box or a 'table-caption' box", and Chrome does not
   (`bt_table_white_space`'s measurement: a `pre` space between two cells in a block is a line between two
   anonymous tables). */
static bool bt_is_table_gap(BoxTreeChild c)
{
    if (box_tree_child_is_text(c)) return !block_flow_text_sequence_generates_box(lxb_dom_interface_element(c.node));
    if (box_tree_child_is_generated(c)) return false;
    switch (c.node->type) {
    case LXB_DOM_NODE_TYPE_TEXT:
        return !block_flow_text_child_generates_box(c.node);
    case LXB_DOM_NODE_TYPE_ELEMENT:
        return css_display_spells(css_computed_display(lxb_dom_interface_element(c.node)), CSS_KEYWORD_NONE);
    case LXB_DOM_NODE_TYPE_COMMENT:
    case LXB_DOM_NODE_TYPE_PROCESSING_INSTRUCTION:
    case LXB_DOM_NODE_TYPE_DOCUMENT_TYPE:
        return true;
    default:
        return false;
    }
}

/* Whether a run goes on at `c`, the member after one of its parts: `c` is a part, or gaps lead to one. `ok` as
   `bt_forward`'s, cleared (answering false) where a style read ahead parked. */
static bool bt_run_continues(lxb_dom_element_t *box, BoxTreeChild c, bool *ok)
{
    while (box_tree_child_exists(c) && bt_is_table_gap(c)) c = bt_forward(box, bt_after_member(box, c), ok);
    return box_tree_child_exists(c) && bt_is_table_part(box, c);
}

/* ---- §17.2.1's second stage, "Generate missing child wrappers": the anonymous cell ----------------------------
   A table's, row group's or row's members between two of its own parts are the content of one anonymous cell
   (core/dom/pseudo_element.h's record), whose sequence is that run and whose box parent is the container. */

typedef enum { BT_CELL_CONTENT, BT_CELL_GAP, BT_CELL_BOUNDARY } BtCellPlace;

/* What raw member `c` of tabular container `box`'s sequence is to the anonymous cells there: content of one, a node that
   generates no box, or a cell or proper table child of `box`, which no anonymous cell holds. */
static BtCellPlace bt_cell_place(lxb_dom_element_t *box, BoxTreeChild c)
{
    TableBoxKind k;

    if (box_tree_child_is_table(c)) return BT_CELL_CONTENT;
    if (bt_is_table_gap(c)) return BT_CELL_GAP;
    if (box_tree_child_is_generated(c)) return BT_CELL_CONTENT;
    if (bt_table_white_space(box, c.node)) return BT_CELL_GAP;
    if (c.node->type != LXB_DOM_NODE_TYPE_ELEMENT) return BT_CELL_CONTENT;
    if (bt_is_spliced(c.node)) return BT_CELL_GAP;
    k = table_box_kind(css_computed_display(lxb_dom_interface_element(c.node)));
    return k == TABLE_BOX_CELL || (table_box_kind_is_proper_table_child(k) && !bt_is_table_part(box, c))
               ? BT_CELL_BOUNDARY : BT_CELL_CONTENT;
}

/* The anonymous cell of `box` whose run holds member `c` of its raw sequence, or NULL: the run opens at the first content
   after the last boundary before `c`, and a node that generates no box is in the run it is beside. */
static lxb_dom_element_t *bt_cell_holding(lxb_dom_element_t *box, BoxTreeChild c)
{
    BoxTreeChild first = bt_end(), at;
    PseudoElement *cell = NULL;
    BtCellPlace place;

    if (box_tree_child_is_marker(c) || !table_box_kind_is_tabular_container(table_box_kind(css_computed_display(box))))
        return NULL;
    for (at = c; box_tree_child_exists(at); at = bt_backward(box, bt_before_member(at))) {
        place = bt_cell_place(box, at);
        if (place == BT_CELL_BOUNDARY) break;
        cell = css_cascade_pass_anonymous_cell_known(box, at.node, at.kind);
        if (cell != NULL) break;
        if (place == BT_CELL_CONTENT) first = at;
    }
    /* No content precedes `c` in its run: the content after it opens the run, a `display: contents` element's own first. */
    if (cell == NULL && !box_tree_child_exists(first) && !box_tree_child_is_generated(c)) {
        at = bt_forward(box, (BtAt){ box, BT_AT_AFTER, c.node }, NULL);
        while (box_tree_child_exists(at) && bt_cell_place(box, at) == BT_CELL_GAP)
            at = bt_forward(box, bt_after_member(box, at), NULL);
        if (box_tree_child_exists(at) && bt_cell_place(box, at) == BT_CELL_CONTENT) first = at;
    }
    if (cell == NULL && !box_tree_child_exists(first)) return NULL;
    if (cell == NULL)
        cell = pseudo_element_from(css_cascade_pass_anonymous_cell(
            box, first.node, bt_is_table_part(box, first) ? BOX_TREE_TABLE : first.kind));
    cell->cell_seen = c.node;
    cell->cell_seen_kind = c.kind;
    return lxb_dom_interface_element(&cell->element);
}

/* Member `c` of its container's sequence as anonymous cell `box`'s answers it: the end past its run. */
static BoxTreeChild bt_in_cell(lxb_dom_element_t *box, BoxTreeChild c)
{
    if (pseudo_element_anonymous_cell(box) == NULL || !box_tree_child_exists(c)) return c;
    return bt_cell_place(bt_sequence_box(box), c) == BT_CELL_BOUNDARY ? bt_end() : c;
}

/* A raw member as `box`'s sequence answers it: a part there opens a run, since the walk reaches a run's later
   parts only through the run's own member. */
static BoxTreeChild bt_wrap(lxb_dom_element_t *box, BoxTreeChild c)
{
    BoxTreeChild t = { c.node, BOX_TREE_TABLE };

    if (!box_tree_child_exists(c) || !bt_is_table_part(box, c)) return c;
    return t;
}

/* The member after anonymous table `table`'s run in `box`'s sequence. */
static BoxTreeChild bt_past_table(lxb_dom_element_t *box, BoxTreeChild table, bool *ok)
{
    BoxTreeChild m = box_tree_child_of_node(table.node), raw;

    box = bt_sequence_box(box);
    for (;;) {
        raw = bt_forward(box, bt_after_member(box, m), ok);
        if (ok != NULL && !*ok) return bt_end();
        if (bt_is_table_part(box, m) && !bt_run_continues(box, raw, ok)) return bt_wrap(box, raw);
        if (ok != NULL && !*ok) return bt_end();
        m = raw;
    }
}

/* The anonymous table whose run ends at part `last` of `box`'s sequence: back through parts and gaps to its
   first part. */
static BoxTreeChild bt_table_ending_at(lxb_dom_element_t *box, BoxTreeChild last)
{
    BoxTreeChild first = last, q = last;

    box = bt_sequence_box(box);
    for (;;) {
        q = bt_backward(box, bt_before_member(q));
        while (box_tree_child_exists(q) && bt_is_table_gap(q)) q = bt_backward(box, bt_before_member(q));
        if (!box_tree_child_exists(q) || !bt_is_table_part(box, q)) break;
        first = q;
    }
    return (BoxTreeChild){ first.node, BOX_TREE_TABLE };
}

BoxTreeChild box_tree_table_holding(lxb_dom_element_t *box, lxb_dom_node_t *part)
{
    BoxTreeChild c = box_tree_child_of_node(part);

    DCHECK(box != NULL && part != NULL && box_tree_parent(c) == box && bt_is_table_part(box, c),
           "an anonymous table was asked for around a node that is not a part CSS 2.1 §17.2.1's third stage "
           "finds misparented in the box's sequence");
    return bt_table_ending_at(box, c);
}

BoxTreeChild box_tree_member_at(lxb_dom_node_t *n)
{
    BoxTreeChild c = box_tree_child_of_node(n), t;
    lxb_dom_element_t *box;
    char nbuf[200];

    DCHECK(n != NULL, "a box-tree member was asked of no node");
    box = box_tree_parent(c);
    if (box == NULL || !bt_is_table_part(box, c)) return c;
    t = bt_table_ending_at(box, c);
    DCHECKF(t.node == n,
            "%s: a position recorded at a cell or proper table child past the first of its anonymous table's run; "
            "the run is one member of its box's sequence, named by its first part", bt_subject(c, nbuf, sizeof nbuf));
    (void) nbuf;
    return t;
}

BoxTreeChild box_tree_table_first_child(BoxTreeChild table)
{
    DCHECK(box_tree_child_is_table(table), "an anonymous table's members were asked of a member that is not one");
    return box_tree_child_of_node(table.node);
}

BoxTreeChild box_tree_table_next_sibling(lxb_dom_element_t *box, BoxTreeChild table, BoxTreeChild child)
{
    BoxTreeChild raw;

    DCHECK(box != NULL && box_tree_child_is_table(table) && !box_tree_child_is_generated(child),
           "an anonymous table's sequence was stepped with no box, from a member that is not an anonymous table, "
           "or from a generated member, which no run holds");
    box = bt_sequence_box(box);
    raw = bt_forward(box, bt_after_member(box, child), NULL);
    /* A gap in the run has a part after it, so whatever follows it is in the run too. */
    if (!bt_is_table_part(box, child)) {
        DCHECK(box_tree_child_exists(raw) && (bt_is_table_gap(raw) || bt_is_table_part(box, raw)),
               "a gap inside an anonymous table's run is followed by neither a gap nor a part, so the run "
               "ended at a gap; it ends at its last part");
        return raw;
    }
    return bt_run_continues(box, raw, NULL) ? raw : bt_end();
}

bool box_tree_children_style_ask(lxb_dom_element_t *box)
{
    BoxTreeChild c, prev;

    DCHECK(box != NULL, "a box's children's styles were asked of no box");
    box = bt_sequence_box(box);
    /* Off a resting drive every style ask answers at once, so there is no walk to rest. */
    if (!layout_job_rests_innermost()) return true;
    if (!flow_placement_children_style_peek(box, &prev)) {
        if (!box_tree_first_child_ask(box)) return false;
        c = box_tree_first_child(box);
    } else {
        if (!box_tree_child_exists(prev)) return true;
        if (!box_tree_next_sibling_ask(box, prev)) return false;
        c = box_tree_next_sibling(box, prev);
    }
    while (box_tree_child_exists(c)) {
        if (!box_tree_child_is_generated(c) && c.node->type == LXB_DOM_NODE_TYPE_ELEMENT &&
            (layout_job_allowance_spent() || !cssom_style_ask(lxb_dom_interface_element(c.node))))
            return false;
        flow_placement_children_style_hold(box, c);
        if (!box_tree_next_sibling_ask(box, c)) return false;
        c = box_tree_next_sibling(box, c);
    }
    flow_placement_children_style_hold(box, bt_end());
    return true;
}

bool box_tree_first_child_ask(lxb_dom_element_t *box)
{
    bool ok = true;

    DCHECK(box != NULL, "a box's first member was asked of no box");
    /* An anonymous cell is made from the styles of the sequence it is a run of. */
    if (pseudo_element_anonymous_cell(box) != NULL) return true;
    if (!list_marker_ask(box)) return false;
    if (!bt_ask_style(lxb_dom_interface_node(box), &ok)) return false;
    bt_forward(box, (BtAt){ box, BT_AT_MARKER, NULL }, &ok);
    return ok;
}

bool box_tree_next_sibling_ask(lxb_dom_element_t *box, BoxTreeChild child)
{
    bool ok = true;

    DCHECK(box != NULL && child.node != NULL, "a box's next member was asked with no box, or from no node");
    box = bt_sequence_box(box);
    if (!bt_ask_style(lxb_dom_interface_node(box), &ok)) return false;
    if (box_tree_child_is_table(child)) bt_past_table(box, child, &ok);
    else bt_forward(box, bt_after_member(box, child), &ok);
    return ok;
}

static lxb_dom_element_t *bt_container(BoxTreeChild c);

/* Is `n` a member of `box`'s sequence? Shared by the input and the answer refusals below so the two cannot disagree
   about a tree. A table part's sequence holds its anonymous cells' content too, which core/layout/table_box.h
   generates the cells from. */
static bool bt_in_sequence(lxb_dom_element_t *box, BoxTreeChild n)
{
    return pseudo_element_anonymous_cell(box) != NULL ? box_tree_parent(n) == box : bt_container(n) == box;
}

/* REFUSES A STEP FROM A NON-MEMBER — a node with a box-generating element between it and `box`, or a generated
   member this sequence did not yield. Asked at the entry rather than on the ascent's path, which returns at
   the first node that has a sibling and would pass for exactly the half-converted walk this exists to catch.
   The guard sits in the body so the call is declared at both settings: a release DCHECK type-checks its
   condition without evaluating it, and `-Werror=implicit-function-declaration` refuses a dev-only predicate. */
static void bt_require_in_sequence(lxb_dom_element_t *box, BoxTreeChild child)
{
#if APICLIENT_DEV
    char nbuf[200], bbuf[160];
    bool member = false;

    if (box_tree_child_is_marker(child)) {
        DCHECKF(child.node == lxb_dom_interface_node(box) && list_marker_is_outside(box),
                "%s, stepped as a child of %s: a marker this sequence does not yield. It yields css-lists-3 "
                "§3.1's outside ::marker at the head of a list item's sequence where `list_marker_is_outside` answers "
                "TRUE", bt_subject(child, nbuf, sizeof nbuf), box_subject(box, bbuf, sizeof bbuf));
        return;
    }
    APICLIENT_UNPRICED_BLOCK { member = bt_in_sequence(box, child); }
    /* An anonymous table is a generated member, so the part test reads its run's first part. */
    if (box_tree_child_is_table(child))
        DCHECKF(bt_is_table_part(box, box_tree_child_of_node(child.node)),
                "%s, stepped as a child of %s: an anonymous table this sequence does not yield. CSS 2.1 §17.2.1's "
                "third stage generates one around a run of the parts it finds misparented there",
                bt_subject(child, nbuf, sizeof nbuf), box_subject(box, bbuf, sizeof bbuf));
    DCHECKF(box_tree_child_is_generated(child) || !bt_is_table_part(box, child),
            "%s, stepped as a child of %s: a part CSS 2.1 §17.2.1's third stage finds misparented here is a "
            "member of its anonymous table's sequence, not of this one. A walk holding the run's first part as a "
            "node recovers the member with box_tree_member_at",
            bt_subject(child, nbuf, sizeof nbuf), box_subject(box, bbuf, sizeof bbuf));
    if (box_tree_child_is_text(child))
        DCHECKF(bt_has_text(lxb_dom_interface_element(child.node)),
                "%s, stepped as a child of %s: a text sequence its element does not have; an input button's "
                "label, an option's `label` and a generated box's non-empty `content` text are the three",
                bt_subject(child, nbuf, sizeof nbuf), box_subject(box, bbuf, sizeof bbuf));
    if (member) return;
    DFAILF("%s, stepped as a child of %s: css-display-3 §2.5 \"Box Generation: the none and contents "
           "keywords\"' spliced child sequence was stepped from a node that is not IN it. Between that node and "
           "this box stands an element that GENERATES A BOX, so the node is a child of THAT box's sequence and "
           "not of this one — §2.5 replaces only a `contents` element by its contents. A walk converted halfway "
           "hands this a node it still reached through `->next`",
           bt_subject(child, nbuf, sizeof nbuf), box_subject(box, bbuf, sizeof bbuf));
#else
    (void) box;
    (void) child;
#endif
}

/* REFUSES A FIRST-CHILD ANSWER THAT IS NOT A MEMBER. A walk that steps re-checks every later member through
   the refusal above; a caller that takes the first child without stepping hands it to nothing, and
   core/layout/block_flow.c has such callers. */
static void bt_require_answer_is_in_sequence(lxb_dom_element_t *box, BoxTreeChild answer)
{
#if APICLIENT_DEV
    char nbuf[200], bbuf[160];
    bool member = !box_tree_child_exists(answer);

    if (!member) APICLIENT_UNPRICED_BLOCK { member = bt_in_sequence(box, answer); }
    if (member) return;
    DFAILF("%s, answered as the first child of %s: css-display-3 §2.5 \"Box Generation: the none and contents "
           "keywords\"' spliced child sequence ANSWERED a member that is not in it — every member it yields "
           "stands under `box` through nothing but elements §2.5 replaced by their contents, so "
           "`box_tree_parent` of it is `box`",
           bt_subject(answer, nbuf, sizeof nbuf), box_subject(box, bbuf, sizeof bbuf));
#else
    (void) box;
    (void) answer;
#endif
}

lxb_dom_node_t *box_tree_child_node_at(BoxTreeChild c, const char *file, int line)
{
    char nbuf[200];

    /* The release arm reads the run's first part as the member, so the gap is recorded where it is crossed. */
    if (box_tree_child_is_table(c))
        DFAILF("%s:%d met %s: CSS 2.1 §17.2.1's anonymous table, a member of core/layout/box_tree.h's sequence, "
               "reached a walk that reads it as a source-document node. BUILD that walk's arm for it: "
               "core/layout/table_box.h's TableRef names the table, and table_ref_of_member makes one",
               file, line, bt_subject(c, nbuf, sizeof nbuf));
    else if (box_tree_child_is_generated(c)) {
        DFAILF("%s:%d met %s: a generated member of core/layout/box_tree.h's sequence (css-lists-3 §3.1's ::marker "
               "or a text sequence) reached a walk that reads it as a source-document node. BUILD that walk's "
               "arm for it (core/layout/block_flow.h's `block_flow_child_kind` classifies both)",
               file, line, bt_subject(c, nbuf, sizeof nbuf));
        /* The release arm ends the walk: the originating node is no member of this sequence, and a step from it
           climbs out of the box. */
        return NULL;
    }
    (void) file;
    (void) line;
    (void) nbuf;
    return c.node;
}

/* The nearest box around member `c` that is an element's or a pseudo-element's. */
static lxb_dom_element_t *bt_container(BoxTreeChild c)
{
    lxb_dom_node_t *p;

    DCHECK(c.node != NULL, "css-display-3 §2.5's box parent was asked of no node");
    /* A marker's box is a child of its originating element's box: css-lists-3 §3.1 generates it "as the list
       item’s first child". A text sequence is its element's content, so its box parent is that element's box,
       or, for a generated box §2.5 splices, the box that element's contents are spliced into. */
    if (box_tree_child_is_marker(c) || box_tree_child_is_text(c)) {
        DCHECK(c.node->type == LXB_DOM_NODE_TYPE_ELEMENT,
               "a generated member's originating node is not an element — css-pseudo-4 §1 "
               "\"Introduction\" associates each pseudo-element with an originating ELEMENT");
        if (box_tree_child_is_marker(c) || !bt_is_spliced(c.node)) return lxb_dom_interface_element(c.node);
    }
    /* §2.5's replacement read upward: the box parent is the first ancestor past every `contents` element. A
       spliced `n` is answered rather than refused (see box_tree.h). The loop ends at a non-element parent,
       which is the root's own case. A ::before or ::after's flat-tree parent is its originating element. */
    for (p = flat_tree_parent(c.node); p != NULL && p->type == LXB_DOM_NODE_TYPE_ELEMENT;
         p = flat_tree_parent(p))
        if (!bt_is_spliced(p)) return lxb_dom_interface_element(p);
    return NULL;
}

lxb_dom_element_t *box_tree_parent(BoxTreeChild c)
{
    lxb_dom_element_t *box = bt_container(c), *cell = box != NULL ? bt_cell_holding(box, c) : NULL;

    return cell != NULL ? cell : box;
}

lxb_dom_element_t *box_tree_text_style(const lxb_dom_node_t *text)
{
    lxb_dom_node_t *p = flat_tree_parent(text);
    lxb_dom_element_t *el;

    DCHECK(p != NULL && p->type == LXB_DOM_NODE_TYPE_ELEMENT, "a text's style was asked of a node no element holds");
    el = lxb_dom_interface_element(p);
    if (!table_box_kind_is_tabular_container(table_box_kind(css_computed_display(el)))) return el;
    return box_tree_parent(box_tree_child_of_node((lxb_dom_node_t *)text));
}

bool box_tree_parent_ask(BoxTreeChild c)
{
    lxb_dom_element_t *box = bt_container(c);

    if (box == NULL) return true;
    if (!cssom_style_ask(box)) return false;
    return !table_box_kind_is_tabular_container(table_box_kind(css_computed_display(box))) ||
           box_tree_children_style_ask(box);
}

BoxTreeChild box_tree_first_child(lxb_dom_element_t *box)
{
    BoxTreeChild first;
    const PseudoElement *cell;

    DCHECK(box != NULL, "css-display-3 §2.5's spliced child sequence was asked for of no box");
    cell = pseudo_element_anonymous_cell(box);
    if (cell != NULL) return (BoxTreeChild){ cell->cell_first, (BoxTreeMember)cell->cell_kind };
    DCHECK(!bt_is_spliced(lxb_dom_interface_node(box)),
           "css-display-3 §2.5's spliced child sequence was asked for of an element whose own computed "
           "`display` is `contents` — it generates no box for these nodes to be the children OF, and §2.5 puts "
           "them in that element's own box parent's sequence instead. Ask the box parent, which "
           "core/css/css_computed_value.h's `css_box_parent_display` is the other direction of");
    /* css-lists-3 §3.1 "The ::marker Pseudo-Element": the marker box is "the list item’s first child", where
       css-lists-3 §3.2 "Generating Marker Contents" generates one at all, "before the ::before pseudo-element".
       Named residual. Not covered: a ::before or ::after that is itself a list item, whose ::marker css-lists-3
       §3.1 names ::before::marker. Next diff: a marker record whose originating element is a pseudo-element.
       Its absence shows as `display: list-item` on a ::before drawing no marker. */
    if (list_marker_is_outside(box)) return bt_marker_of(box);
    first = bt_wrap(box, bt_forward(box, (BtAt){ box, BT_AT_MARKER, NULL }, NULL));
    bt_require_answer_is_in_sequence(box, first);
    return first;
}

BoxTreeChild box_tree_next_sibling(lxb_dom_element_t *box, BoxTreeChild child)
{
    DCHECK(box != NULL && child.node != NULL,
           "css-display-3 §2.5's spliced child sequence was stepped with no box, or from no node");
    bt_require_in_sequence(box, child);
    DCHECK(box_tree_child_is_generated(child) || !bt_is_spliced(child.node),
           "css-display-3 §2.5's spliced child sequence was stepped FROM an element whose own computed "
           "`display` is `contents`. This sequence never yields one — §2.5 replaces it by its contents — so a "
           "caller holding one did not get it here, and is stepping a DOM child list with this entry");
    if (box_tree_child_is_table(child)) return bt_in_cell(box, bt_past_table(box, child, NULL));
    return bt_in_cell(box, bt_wrap(box, bt_forward(bt_sequence_box(box), bt_after_member(box, child), NULL)));
}

BoxTreeChild box_tree_prev_sibling(lxb_dom_element_t *box, BoxTreeChild child)
{
    BoxTreeChild prev;

    DCHECK(box != NULL && child.node != NULL,
           "css-display-3 §2.5's spliced child sequence was stepped backward with no box, or from no node");
    bt_require_in_sequence(box, child);
    if (box_tree_child_is_marker(child)) return bt_end();
    if (pseudo_element_anonymous_cell(box) != NULL && box_tree_child_same(child, box_tree_first_child(box))) return bt_end();
    DCHECK(box_tree_child_is_generated(child) || !bt_is_spliced(child.node),
           "css-display-3 §2.5's spliced child sequence was stepped BACKWARD from an element whose own "
           "computed `display` is `contents`. This sequence never yields one — §2.5 replaces it by its "
           "contents — so a caller holding one did not get it here, and is stepping a DOM child list with "
           "this entry");
    prev = bt_backward(bt_sequence_box(box), bt_before_member(child));
    /* A part before this member is the last of a run, whose anonymous table is the member. */
    if (box_tree_child_exists(prev) && bt_is_table_part(box, prev))
        prev = bt_table_ending_at(box, prev);
    /* Before the first content member stands the outside marker, where the list item has one. */
    if (!box_tree_child_exists(prev) && list_marker_is_outside(box)) prev = bt_marker_of(box);
    /* THE ROUND TRIP. The two directions descend into a spliced element at opposite ends, so they can be
       taught about a tree separately; this equality makes a disagreement a crash. */
    DCHECK(!box_tree_child_exists(prev) || box_tree_child_same(box_tree_next_sibling(box, prev), child),
           "css-display-3 §2.5's spliced child sequence disagreed with itself: the member BEFORE this one is "
           "not a member this one FOLLOWS. The backward step descends into an element §2.5 replaced by its "
           "contents at its LAST child and the forward step at its FIRST, so the two answers are one sequence "
           "only while both read the same splice");
    /* THE HEAD, which the round trip is blind to because its exemption is the answer "none". */
    DCHECK(box_tree_child_exists(prev) || box_tree_child_same(box_tree_first_child(box), child),
           "css-display-3 §2.5 \"Box Generation: the none and contents keywords\"' spliced child sequence "
           "answered NO PREDECESSOR for a member that is not its FIRST: the backward step says this box's "
           "content begins at this member and the forward step begins it at another");
    return prev;
}

const lxb_char_t *box_tree_text(lxb_dom_element_t *e, size_t *len)
{
    DCHECK(e != NULL && len != NULL && bt_has_text(e), "a text sequence was asked of an element with none");
    if (pseudo_element_from(e) != NULL) return generated_content_text(e, len);
    if (control_text_kind(e) != CONTROL_TEXT_NONE) return control_text(e, len);
    if (image_fallback_of(e) == IMAGE_FALLBACK_TEXT) return image_fallback_text(e, len);
    return button_label_generated(e) ? button_label_text(e, len) : list_box_option_label(e, len);
}

/* The node after `n` in a pre-order walk of `root`'s box subtree: `n`'s inside ::marker, its ::before box, flat-tree children and
   ::after box when `descend`, then the following place in its parent's content, climbing towards `root`. `ok`
   as `bt_forward`'s: each generated box's styles are asked before its read. */
static lxb_dom_node_t *bt_next_in(lxb_dom_node_t *n, lxb_dom_node_t *root, bool descend, bool *ok)
{
    BtAt at;

    DCHECK(n != NULL && root != NULL && root->type == LXB_DOM_NODE_TYPE_ELEMENT,
           "a box-tree pre-order step was asked with no node or no element root");
    if (descend && n->type == LXB_DOM_NODE_TYPE_ELEMENT) at = (BtAt){ lxb_dom_interface_element(n), BT_AT_MARKER, NULL };
    else if (n == root) return NULL;
    else at = bt_after_node(n);
    for (;;) {
        if (at.cand != NULL) return at.cand;
        switch (at.slot) {
        case BT_AT_MARKER:
            if (!bt_ask_marker(at.e, ok)) return NULL;
            at.cand = bt_inside_marker(at.e);
            at.slot = BT_AT_BEFORE;
            break;
        case BT_AT_BEFORE:
            if (!bt_ask_gc(at.e, BT_BEFORE, ok)) return NULL;
            at.cand = bt_generated(at.e, BT_BEFORE);
            at.slot = BT_AT_CONTENT;
            break;
        case BT_AT_CONTENT:
            at.cand = bt_content_end(at.e, true);
            at.slot = BT_AT_AFTER;
            break;
        case BT_AT_AFTER:
            if (!bt_ask_gc(at.e, BT_AFTER, ok)) return NULL;
            at.cand = bt_generated(at.e, BT_AFTER);
            at.slot = BT_AT_EXIT;
            break;
        case BT_AT_EXIT:
            if (lxb_dom_interface_node(at.e) == root) return NULL;
            at = bt_after_node(lxb_dom_interface_node(at.e));
            break;
        }
    }
}

/* The step in anonymous cell `cell`'s subtree, `n` itself where the walk opens at it: its container's, ended by the member
   past its run. */
static lxb_dom_node_t *bt_next_in_cell(lxb_dom_node_t *n, const PseudoElement *cell, bool descend, bool *ok)
{
    const lxb_dom_node_t *root = lxb_dom_interface_node((lxb_dom_element_t *)&cell->element);
    lxb_dom_element_t *box = cell->originating;
    BoxTreeChild c;

    if (n == root) return descend && cell->cell_kind != BOX_TREE_TEXT ? cell->cell_first : NULL;
    n = bt_next_in(n, lxb_dom_interface_node(box), descend, ok);
    if (n == NULL) return NULL;
    c = box_tree_child_of_node(n);
    return bt_container(c) == box && bt_cell_place(box, c) == BT_CELL_BOUNDARY ? NULL : n;
}

static lxb_dom_node_t *bt_step_in(lxb_dom_node_t *n, lxb_dom_node_t *root, bool descend, bool *ok)
{
    const PseudoElement *cell = root != NULL && root->type == LXB_DOM_NODE_TYPE_ELEMENT
                                    ? pseudo_element_anonymous_cell(lxb_dom_interface_element(root)) : NULL;

    return cell != NULL ? bt_next_in_cell(n, cell, descend, ok) : bt_next_in(n, root, descend, ok);
}

lxb_dom_node_t *box_tree_next_in(lxb_dom_node_t *n, lxb_dom_node_t *root, bool descend)
{
    return bt_step_in(n, root, descend, NULL);
}

bool box_tree_next_in_ask(lxb_dom_node_t *n, lxb_dom_node_t *root, bool descend)
{
    bool ok = true;

    bt_step_in(n, root, descend, &ok);
    return ok;
}
