/* CSS 2 §9.4.1 "Block formatting contexts": a box's position. See flow_position.h for the coordinate space,
   which boxes are placed by which section, and what is still refused. */
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/dom/dom.h>

#include "check.h"
#include "core/css/css_logical.h"
#include "core/dom/flat_tree.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_style_declaration.h"
#include "core/css/css_length.h"
#include "core/dom/document.h"
#include "core/frame/viewport.h"
#include "core/layout/block_flow.h"
#include "core/layout/box_subject.h"
#include "core/layout/box_tree.h"
#include "core/layout/button_layout.h"
#include "core/layout/control_text.h"
#include "core/layout/flow_placement.h"
#include "core/layout/flex_item.h"
#include "core/layout/flex_position.h"
#include "core/layout/grid_item_alignment.h"
#include "core/layout/grid_track.h"
#include "core/layout/intrinsic_size.h"
#include "core/layout/float_placement.h"
#include "core/layout/flow_position.h"
#include "core/layout/layout_job.h"
#include "core/layout/line_box.h"
#include "core/layout/replaced_element.h"
#include "core/layout/scroll_bars.h"
#include "core/layout/sizing_context.h"
#include "core/layout/table_border_collapse.h"
#include "core/layout/table_box.h"
#include "core/layout/table_column_box.h"
#include "core/layout/table_grid.h"
#include "core/layout/table_height.h"
#include "core/timing/thread_work.h"
#include "core/layout/table_width.h"
#include "core/layout/table_wrapper.h"
#include "core/layout/used_value.h"
#include <lexbor/core/base.h>   /* lexbor_realloc: the allocator the engine gives its refusal edge */

/* Every crash in this file names the box, not the call site: `flow_border_box_origin` is reached from many
   CSSOM View members, and one `element.scrollWidth` places every box in the document (core/layout/
   scrolling_area.c's descendant walk; core/dom/element_view.c's `ev_scroll_extent`), so a frame list does not
   say which box had no rule. A `__FILE__`/`__LINE__` threaded from callers would arrive through a few
   forwarding functions and still not name it. Every remedy names a computed `display`, `position`, `float` or
   `writing-mode`, so the message names the element and that value via core/layout/box_subject.h (which must
   be total; see there). Messages use `box_subject_computed`, whose read cannot abort in place of the reported
   defect, and never ask `replaced_element_of` (which aborts for several element kinds). The
   containing-block assert names a node (`box_subject_node`), since its question is the element's parent. */

/* §9.4.1's two rules are stated in physical axes ("laid out one after the other, vertically"; "each box's left
   outer edge touches the left edge of the containing block"), those of `horizontal-tb` only. css-writing-modes-4
   §3.2 "Block Flow Direction: the writing-mode property" makes the block flow direction a property, and §7.4
   "Flow-Relative Mappings" restates the rules over flow-relative axes. Another mode is refused rather than
   placed by the wrong rule. */
static void fp_require_horizontal_tb(lxb_dom_element_t *el)
{
    char nbuf[160], wbuf[64];

    if (!css_computed_keyword_is(el, "writing-mode", CSS_KEYWORD_HORIZONTAL_TB))
        DFAILF("%s, computed `writing-mode` `%s`: "
              "this box's computed `writing-mode` is not `horizontal-tb`, so its BLOCK FLOW DIRECTION is not "
              "downwards and its inline axis is not horizontal — css-writing-modes-4 §3.2 \"Block Flow "
              "Direction: the writing-mode property\" gives `vertical-rl` and `sideways-rl` a right-to-left "
              "block flow and `vertical-lr` and `sideways-lr` a left-to-right one. CSS 2 §9.4.1's two rules are "
              "written in the PHYSICAL axes of a horizontal-tb mode ('one after the other, vertically' and "
              "'each box's left outer edge touches the left edge of the containing block'), and this component "
              "implements them physically, so placing a vertical-mode box by them would answer a coordinate "
              "from the wrong axis rather than fail. BUILD css-writing-modes-4 §7.4 \"Flow-Relative Mappings\", "
              "which restates §9.4.1 over the block and inline axes, and then this file's stacking and "
              "touching become the flow-relative pair with §6.4 \"Abstract-to-Physical Mappings\" applied once "
              "at the end. core/layout/block_flow.c's own vertical walk is the same subproblem seen from the "
              "height side and lands with it",
              box_subject(el, nbuf, sizeof nbuf),
              box_subject_computed(el, "writing-mode", wbuf, sizeof wbuf));
}

/* "The containing block in which the root element lives is a rectangle called the initial containing block"
   (§10.1): the element whose parent is the Document, the same test core/layout/used_value.c uses as its base
   case. */
static bool fp_is_root(const lxb_dom_node_t *n)
{
    return n->parent != NULL && n->parent->type == LXB_DOM_NODE_TYPE_DOCUMENT;
}

/* The initial containing block's width, from the element's own document, never a running realm (an iframe's
   ICB is 300 CSS pixels wide, its parent's 1280). Having a box implies a presented document, so the viewport
   is asserted, not checked. */
static CssPx fp_icb_width(lxb_dom_element_t *el)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(el);
    char nbuf[160];
    JSContext *dctx;

    DCHECKF(n->owner_document != NULL,
           "%s: "
           "the initial containing block was asked for an element whose node has no owner document — every node "
           "this engine mints belongs to the document that created it",
           box_subject(el, nbuf, sizeof nbuf));
    dctx = document_active_realm_of(lxb_dom_interface_node(n->owner_document));
    DCHECKF(dctx != NULL && viewport_exists(dctx),
           "%s (realm %s): "
           "CSS 2 §9.4.1's placement was asked for an element whose document is not being presented, so there "
           "is no viewport and §10.1's INITIAL CONTAINING BLOCK does not exist. The caller's own first step is "
           "the has-a-box predicate (core/dom/element_view.h), which is defined over exactly that question — so "
           "the two answers have come apart",
           box_subject(el, nbuf, sizeof nbuf), dctx == NULL ? "absent" : "present but presenting no viewport");
    return scroll_bars_window_extent_px(lxb_dom_interface_node(n->owner_document), false);
}

/* Where the initial containing block of `el`'s document begins in the window (core/layout/scroll_bars.h). */
static CssPx fp_icb_leading(lxb_dom_element_t *el, bool vertical)
{
    return scroll_bars_window_leading_px(lxb_dom_interface_node(lxb_dom_interface_node(el)->owner_document), vertical);
}

/* The share of the room beside `el` that its containing block's `text-align` puts on its line-left side, or -1 for none:
   HTML §15.2's "align descendants", which Chrome 159.0.8154.112 gives the -webkit- values alone, over a block neither of
   whose margins is `auto` (fixture/flowhints.h). */
static double fp_align_descendants_share(lxb_dom_element_t *el)
{
    lxb_dom_element_t *cb = used_value_containing_block_mode_element(el);
    char *align;
    double share = -1.0;

    if (cb == el || css_computed_length_is(el, "margin-left", CSS_KEYWORD_AUTO) ||
        css_computed_length_is(el, "margin-right", CSS_KEYWORD_AUTO))
        return share;
    align = css_computed_value(cb, "text-align");
    if (strcmp(align, "-webkit-center") == 0) share = 0.5;
    else if (strcmp(align, "-webkit-left") == 0) share = 0.0;
    else if (strcmp(align, "-webkit-right") == 0) share = 1.0;
    free(align);
    return share;
}

/* §9.4.1's inline-axis rule, one rule with two answers: "each box's left outer edge touches the left edge of the
   containing block (for right-to-left formatting, right edges touch)", the containing block's inline-start side
   by css-writing-modes-4 §6.4 in the writing mode §7.4 names (`used_value_containing_block_ends_at_leading`).
   With the start on the left the border box begins one `margin-left` in; on the right, at the block's width less
   `margin-right` less the border box's width. Where §10.3.3's equation holds
   they coincide; an over-constrained `rtl` box differs exactly where the spec says. Its operands are the box's
   size's and its containing block's, which a caller under a resting job asks first
   (`used_value_offset_operands_ask`): an intrinsic `width` is a layout of the box's content. */
static CssPx fp_left_offset(lxb_dom_element_t *el, CssPx cb_width)
{
    FlowFloatAvoid avoid;
    bool from_right;
    double aligned;
    char nbuf[160], wbuf[64];

    if (css_logical_axis_is_vertical(used_value_containing_block_mode_element(el), CSS_LOGICAL_AXIS_INLINE))
        DFAILF("%s: its containing block's inline axis is vertical (css-writing-modes-4 §7.4 \"Flow-Relative "
               "Mappings\" reads the containing block's writing mode, here `%s`), so its horizontal offset is "
               "§9.4.1's block-axis stacking and not this inline-axis rule. BUILD that offset in "
               "core/layout/block_flow.c's walk from §6.4's block-start side",
               box_subject(el, nbuf, sizeof nbuf),
               box_subject_computed(used_value_containing_block_mode_element(el), "writing-mode", wbuf,
                                    sizeof wbuf));
    from_right = used_value_containing_block_ends_at_leading(el, false);
    aligned = fp_align_descendants_share(el);

    /* CSS 2.2 §9.5: a box placed beside the floats of its block formatting context takes the band they leave
       it, as its parent's walk recorded. Chrome for Testing 155.0.8059.84 resolves CSS 2.1 §10.3.3 within that
       band: `auto` margins centre the box or push it to the band's far side, and an over-constrained box in an
       `rtl` containing block touches the band's right edge (fixture/floatbfc.h rows a, b, c and f,
       fixture/floattable.h rows t4 and g). An `auto` width that fills the band leaves no slack. */
    if (flow_placement_float_avoid_read(el, &avoid)) {
        bool auto_left = css_computed_length_is(el, "margin-left", CSS_KEYWORD_AUTO);
        bool auto_right = css_computed_length_is(el, "margin-right", CSS_KEYWORD_AUTO);
        double share;

        if (aligned >= 0.0) share = aligned;
        else if (auto_left && auto_right) share = 0.5;
        else if (auto_left || auto_right) share = auto_left ? 1.0 : 0.0;
        else share = from_right ? 1.0 : 0.0;
        return css_px_add(avoid.left, css_px_scale(css_px_sub(avoid.width, used_value_border_edge_px(el, false)),
                                                   share));
    }
    if (aligned >= 0.0) {
        CssPx left = block_flow_band_margin_px(el, "margin-left");
        CssPx room = css_px_sub(css_px_sub(css_px_sub(cb_width, left), block_flow_band_margin_px(el, "margin-right")),
                                used_value_border_edge_px(el, false));

        if (room.px > 0.0) return css_px_add(left, css_px_scale(room, aligned));
        /* A box with no room starts at its containing block's start edge. */
    }
    if (!from_right) return used_value_px(el, "margin-left");
    return css_px_sub(css_px_sub(cb_width, used_value_px(el, "margin-right")),
                      used_value_border_edge_px(el, false));
}

CssPx flow_block_inline_offset(lxb_dom_element_t *el)
{
    DCHECK(el != NULL, "a block's inline offset was asked for no element");
    return fp_left_offset(el, used_value_containing_block_width(el));
}

/* CSS 2 §8.1's edges between a box's border, padding and content boxes on the leading side of one axis are
 * `used_value_leading_border_px` and `used_value_leading_edge_px`, read from core/layout/used_value.h rather
 * than composed from computed values here. CSS 2.1 §17 says some boxes lack them: §17.6.1 The separated
 * borders model gives row, row group, column and column group boxes no border, §8.4 "Padding properties:
 * 'padding-top', 'padding-right', 'padding-bottom', 'padding-left', and 'padding'" gives them no padding, and
 * §17.6.2 The collapsing border model says "in this model, a table does not have padding (but does have
 * margins)" with half-borders. Those entries route by box kind and border model, once for every caller. */

/* CSS 2.1 §17.5 Visual layout of table contents' placement of row, row group and cell boxes: rules 1, 2 and 5
 * with §17.6.1's spacing, not §9.4.1's rules ("Internal table elements do not have margins.").
 *
 * The edges are §17.5's last paragraph: "In the separated borders model, the edges coincide with the border
 * edges of cells. (And thus, in this model, there may be gaps between the rows, columns, row groups or column
 * groups, corresponding to the 'border-spacing' property.)" §17.6.1: "The distance between the table border
 * and the borders of the cells on the edge of the table is the table's padding for that side, plus the
 * relevant border spacing distance", so the first cell border is one spacing in from the content edge.
 * Spacings come from table_width.h's and table_height.h's answers, never the property, and are zero under
 * §17.6.2, where edges "coincide with the hypothetical grid lines on which the borders of the cells are
 * centered"; one arithmetic serves both models. The table box's origin is the wrapper's: §17.4 gives the
 * wrapper the element's margins and initial border and padding, and the table box the reverse, so the table
 * box's border edge is the wrapper's content edge (asserted below) moved down past its top captions. */

/* The one table layout every table placement reads, gathered once so columns (§17.5.2 Table width algorithms:
   the 'table-layout' property) and rows (§17.5.3 Table height algorithms) are built over the grid the rectangle
   came from. Built inside one placement and discarded with it: unlike core/layout/flow_placement.h, which
   holds answers under a pass with two ends and solver/dom_cow.h's number asserted across it, a table's layout
   has no such span, so nothing is kept. */
typedef struct {
    TableRef           table;
    lxb_dom_element_t *from;      /* the table element, or an anonymous table's container */
    FlowPoint          origin;    /* the TABLE box's border-box corner, inside §17.4's wrapper, from `from`'s */
    TableGrid          grid;
    TableUsedWidths    widths;
    TableUsedHeights   heights;
} FpTableFrame;


/* Where `el`'s in-flow content starts, from the corner of its border box. */
static bool fp_content_inset_ask(lxb_dom_element_t *el, FlowPoint *out)
{
    return flow_content_inset_ask(el, false, &out->x) && flow_content_inset_ask(el, true, &out->y);
}

/* The top-left corner of table box `table`'s border box, from the corner of `*from`: the table element's, below its top captions,
   or the container's. An anonymous table's wrapper has zero margins and holds no caption, so CSS 2.1 §10.3.3 "Block-level, non-replaced
   elements in normal flow" puts its border edge on its container's content edge, on the right under an `rtl`
   container, whose over-constrained equation is solved for `margin-left`, at the top its stack gave it. */
static bool fp_table_ref_offset_ask(TableRef table, lxb_dom_element_t **from, FlowPoint *out)
{
    FlowPoint p;
    CssPx top, w;
    char nbuf[160];

    *from = table.element != NULL ? table.element : table.container;
    if (table.element != NULL) {
        out->x = css_px(0.0);
        return block_flow_table_box_top_ask(table.element, &out->y);
    }
    if (css_computed_display_is(table.container, CSS_KEYWORD_INLINE))
        DFAILF("%s is an 'inline-table' on its container's line. BUILD its place there, as CSS 2.2 §10.8 places "
               "an atomic inline", table_ref_subject(table, nbuf, sizeof nbuf));
    if (!fp_content_inset_ask(table.container, &p) || !block_flow_anon_table_top_ask(table, &top)) return false;
    p.y = css_px_add(p.y, top);
    if (css_computed_keyword_is(table.container, "direction", CSS_KEYWORD_RTL)) {
        CssPx inner;

        if (!used_value_table_border_box_ask(table, false, &w) ||
            !used_value_content_ask(table.container, false, &inner))
            return false;
        p.x = css_px_add(p.x, css_px_sub(inner, w));
    }
    *out = p;
    return true;
}

/* Table box `table`'s leading border and padding on one axis (used_value_leading_edge_px for an element's): an
   anonymous table's are the initial zeroes, or under CSS 2.1 §17.6.2 its half-borders. */
static CssPx fp_table_leading_edge(TableRef table, bool vertical)
{
    TableCollapsedEdges e;

    if (table.element != NULL) return used_value_leading_edge_px(table.element, vertical);
    if (!table_border_collapse_selected(table)) return css_px(0.0);
    e = table_collapsed_table_edges(table);
    return vertical ? e.top : e.left;
}

/* `el` is the box being placed, not the table: the refusals below name it. False ("not yet") when the table
   box's origin or a walk §17.5.3 reads was deferred; nothing is then held. */
static bool fp_table_frame_of_ask(TableRef table, FpTableFrame *out)
{
    const TableUsedHeights *heights;
    CssPx w;

    out->table = table;
    if (!fp_table_ref_offset_ask(out->table, &out->from, &out->origin) || !used_value_table_border_box_ask(table, false, &w) ||
        !table_heights_question_ask(table, true, &heights))
        return false;
    table_grid_build(out->table, &out->grid);
    table_widths(out->table, &out->grid, &out->widths);
    table_heights(out->table, &out->grid, &out->heights);
    return true;
}

/* The frame of the table box internal box `el` is in. */
static bool fp_table_frame_build_ask(lxb_dom_element_t *el, FpTableFrame *out)
{
    TableRef table;

    return table_box_table_of_ask(el, &table) && fp_table_frame_of_ask(table, out);
}

static void fp_table_frame_release(FpTableFrame *f)
{
    table_heights_release(&f->heights);
    table_widths_release(&f->widths);
    table_grid_release(&f->grid);
}

/* Which end of the table §17.5's logical column 0 is painted at: rule 3, "The first column box may be either on
   the left or on the right, depending on the value of the 'direction' property of the table.", and rule 5,
   "(This constraint holds if the 'direction' property of the table is 'ltr'; if the 'direction' is 'rtl',
   interchange \"left\" and \"right\" in the previous two sentences.)"
   It is the table's own computed `direction`, not the containing block's
   (`used_value_containing_block_ends_at_leading` answers §9.4.1's question). `direction` is inherited
   (css-writing-modes-4 §2.1 "Specifying Directionality: the direction property"), so the two differ only where
   a document sets it on the table. */
static bool fp_table_direction_is_rtl(TableRef table)
{
    return css_computed_keyword_is(table_ref_inherited_style(table), "direction", CSS_KEYWORD_RTL);
}

/* One rectangle of grid cells turned into the border-box corner of the box occupying it: §17.5's rules 1, 2
 * and 5 as one arithmetic. A row is the rectangle `[0, ncols)` of its grid row ("one row of grid cells"); a cell
 * is core/layout/table_grid.h's rectangle ("one or more grid cells wide and high").
 *
 * Columns are numbered in logical order, and rules 3 and 5 put column 0 left under `ltr`, right under `rtl`
 * (`fp_table_direction_is_rtl`); rows always stack "from top to bottom in the order they occur in the source
 * document". The `rtl` arm mirrors the column index, summing the columns after the rectangle, rather than
 * subtracting from the table's `content` width: that would depend on `content` matching `columns`, which holds
 * only to rounding and fails for a zero-column table. Both arms then read `columns` and `spacing` alike, and a
 * row's x is identical under both values.
 *
 * The block coordinate is the anchor row's ("The top row of this rectangle is in the row specified by the
 * cell's parent"), since a cell's top border edge is its row's. */
static FlowPoint fp_table_grid_origin(const FpTableFrame *f, size_t row, size_t col, size_t colspan)
{
    FlowPoint p = { { 0.0, CSS_ENV_NONE, NULL }, { 0.0, CSS_ENV_NONE, NULL } };
    CssPx x, y;
    size_t j;

    DCHECK(row <= f->heights.nrows,
           "CSS 2.1 §17.5's rules 1, 2 and 5 placed a box at a grid LINE CSS 2.1 §17.5.3 Table height "
           "algorithms answered no row for. There are `nrows` rows and `nrows + 1` lines; rules 1 and 5 name a "
           "ROW and are strictly inside that range, and rule 2's union over ZERO rows names the last line for "
           "a trailing empty row group. `table_heights` answers one height per grid row of the grid it was "
           "given and asserts that count against the grid's own, so an index above the lines is those two "
           "arrays having been carried apart");
    DCHECK(col + colspan <= f->widths.ncols && col + colspan >= col,
           "CSS 2.1 §17.5's rules 1 and 5 placed a box at a rectangle reaching past the grid's own column "
           "count, or at one whose span wrapped. core/layout/table_grid.h grows `ncols` to `col + colspan` for "
           "every cell it places and gives a row every column of its grid row, and core/layout/table_width.c "
           "asserts its own column count against the grid's — so a rectangle outside it is a grid and a "
           "placement that were carried apart, and the prefix sum below would read a used width that is not "
           "this table's");
    /* §17.5.3's prefix sum, asked of core/layout/table_height.h's `table_row_used_block_offset` (row heights
       and §17.5.3's spacing term, zero under §17.6.2), not re-spelled here. */
    y = css_px_add(css_px_add(f->origin.y, fp_table_leading_edge(f->table, true)),
                   table_row_used_block_offset(&f->heights, row));
    /* The same on the inline axis, over the columns rules 3 and 5 put before this rectangle (under `rtl`, the
       ones logically after it). */
    x = css_px_add(css_px_add(f->origin.x, fp_table_leading_edge(f->table, false)), f->widths.spacing);
    if (fp_table_direction_is_rtl(f->table))
        for (j = col + colspan; j < f->widths.ncols; j++)
            x = css_px_add(css_px_add(x, f->widths.columns[j]), f->widths.spacing);
    else
        for (j = 0; j < col; j++)
            x = css_px_add(css_px_add(x, f->widths.columns[j]), f->widths.spacing);
    p.x = x;
    p.y = y;
    return p;
}

/* §17.5's rule 1, "Each row box occupies one row of grid cells": every column of the row's grid row. */
static bool fp_table_row_offset(lxb_dom_element_t *el, FlowOffset *out)
{
    FpTableFrame f;
    FlowPoint p = { { 0.0, CSS_ENV_NONE, NULL }, { 0.0, CSS_ENV_NONE, NULL } };
    size_t row = 0;
    char nbuf[160], tbuf[160];

    if (!fp_table_frame_build_ask(el, &f)) return false;
    if (!table_grid_row_of(&f.grid, el, &row)) {
        /* The frame is released before the crash (it owns no element, so `f.table` survives): `DFAILF` compiles
           out in release and this arm falls through to the zero point. */
        fp_table_frame_release(&f);
        DFAILF("%s: CSS 2.1 §17.5 Visual layout of table contents' rule 1 placed NO grid row for this ROW box "
               "in %s's grid, which is the table box CSS 2.1 §17.2's own nesting puts it inside. The two walks "
               "have come apart: core/layout/table_box.h reached this table by climbing the internal boxes "
               "above the row, and core/layout/table_grid.h reached the rows by descending the same table's row "
               "groups, so a box that is in one and not the other is a row this table's own box generation does "
               "not report as a row of it. There is no position to answer with — the grid in hand is not this "
               "row's",
               box_subject(el, nbuf, sizeof nbuf), table_ref_subject(f.table, tbuf, sizeof tbuf));
        *out = (FlowOffset){ .from = f.from, .by = p };
        return true;
    }
    *out = (FlowOffset){ .from = f.from, .by = fp_table_grid_origin(&f, row, 0, f.widths.ncols) };
    fp_table_frame_release(&f);
    return true;
}

/* §17.5's rule 5, "Each cell is thus a rectangular box, one or more grid cells wide and high", using
   core/layout/table_grid.h's rectangle. */
static bool fp_table_cell_offset(lxb_dom_element_t *el, FlowOffset *out)
{
    FpTableFrame f;
    FlowPoint p = { { 0.0, CSS_ENV_NONE, NULL }, { 0.0, CSS_ENV_NONE, NULL } };
    const TableGridCell *cell;
    char nbuf[160], tbuf[160];

    if (!fp_table_frame_build_ask(el, &f)) return false;
    cell = table_grid_cell_of(&f.grid, el);
    if (cell == NULL) {
        /* Released before the crash, as in `fp_table_row_offset`. */
        fp_table_frame_release(&f);
        DFAILF("%s: CSS 2.1 §17.5 Visual layout of table contents' rule 5 placed NO cell for this CELL box in "
               "%s's grid, which is the table box CSS 2.1 §17.2's own nesting puts it inside. The two walks "
               "have come apart: core/layout/table_box.h reached this table by climbing the internal boxes "
               "above the cell, and core/layout/table_grid.h reached the cells by descending the same table's "
               "rows, so a box that is in one and not the other hangs under a row §17.2.1 Anonymous table "
               "objects' box generation does not report as a row of this table. There is no position to answer "
               "with — the grid in hand is not this cell's",
               box_subject(el, nbuf, sizeof nbuf), table_ref_subject(f.table, tbuf, sizeof tbuf));
        *out = (FlowOffset){ .from = f.from, .by = p };
        return true;
    }
    *out = (FlowOffset){ .from = f.from, .by = fp_table_grid_origin(&f, cell->row, cell->col, cell->colspan) };
    fp_table_frame_release(&f);
    return true;
}

/* §17.5's rule 2, "A row group occupies the same grid cells as the rows it contains": every column of the
 * group's run of grid rows. A group and a row share their inline extent and x (rule 1 gives a row every column),
 * which is why core/layout/used_value.c answers both widths from one function.
 *
 * Rule 2's empty union is a recorded choice, made here. `<tbody></tbody>` has no cell, so §17.5's last
 * paragraph names it no edges. core/layout/table_grid.h's `table_grid_empty_row_group_line` gives the grid line
 * it stands on (a fact); this chooses that the line is the distance a row starting there would have
 * (`table_row_used_block_offset`), the next row's top border edge. The alternative, the previous row's bottom
 * border edge, is one `border-spacing` higher under §17.6.1 and identical under §17.6.2. This one keeps the
 * group in place when a row is added to it. A browser may differ only in `getBoundingClientRect().top` on an
 * empty `<tbody>` with a vertical `border-spacing`.
 * No refusal arm: `table_grid_row_group_of` asserts the wrong-table walk and `table_grid_empty_row_group_line`
 * asserts the group is this table's. */
static bool fp_table_row_group_offset(lxb_dom_element_t *el, FlowOffset *out)
{
    FpTableFrame f;
    const TableGridRowGroup *run;
    size_t line;

    if (!fp_table_frame_build_ask(el, &f)) return false;
    run = table_grid_row_group_of(&f.grid, el);
    line = (run != NULL) ? run->first : table_grid_empty_row_group_line(&f.grid, el);
    *out = (FlowOffset){ .from = f.from, .by = fp_table_grid_origin(&f, line, 0, f.widths.ncols) };
    fp_table_frame_release(&f);
    return true;
}

/* Whether a box is on a line box, asked here before §9.4.1's rules, which are written about block-level boxes
 * in a block formatting context. The UA sheet gives `inline-block` to `input`, `button`, `select`, `textarea`
 * and `marquee` and table-internal types to a table's children, none of which §9.4.1's two rules place. The
 * invariant is asserted here, at the child's own position question, rather than relying on block_flow.c
 * refusing the child at its parent's height walk.
 *
 * `none` and `contents` are a DCHECK (in `fp_require_placeable`): the caller has established a box exists. */
static bool fp_is_on_a_line_box(lxb_dom_element_t *el)
{
    /* The question is the box's level. CSS 2.1 §9.2.2 "Inline-level elements and inline boxes" puts both kinds on
       the line: a non-replaced `display: inline` element "generates an inline box", and inline-level boxes
       "such as replaced inline-level elements, inline-block elements, and inline-table elements" are atomic,
       participating "as a single opaque box". core/layout/line_box.h owns the fragment shape (two edge items,
       or one atomic item).
       An `inline-block` comes through here: line_box.h hangs its margin box from its own baseline, which
       §10.8.1 "Leading and half-leading" puts inside the box ("The baseline of an 'inline-block' is the
       baseline of its last line box in the normal flow, unless it has either no in-flow line boxes or if its
       'overflow' property has a computed value other than 'visible', in which case the baseline is the bottom
       margin edge"; `lb_atomic_extent`). A replaced `inline-block` is the same (CSS 2.2 §10.3.10: "Exactly as
       inline replaced elements."), sized by used_value.c's replaced arm first.
       An `inline-grid` and an `inline-flex` are the same shape with css-grid-1 §10.6's and css-flexbox-1 §8.5's
       baselines. `inline-table` leaves through `fp_require_placeable`, needing its first row's baseline. A
       replaced element with `display: block` is block-level (§9.2.1) and takes the induction, with §10.3.4's and
       §10.6.2's extents. */
    return css_computed_display_is(el, CSS_KEYWORD_INLINE) || css_computed_display_is(el, CSS_KEYWORD_INLINE_BLOCK) ||
           css_computed_display_is(el, CSS_KEYWORD_INLINE_GRID) || css_computed_display_is(el, CSS_KEYWORD_INLINE_FLEX) ||
           css_computed_display_is(el, CSS_KEYWORD_WEBKIT_INLINE_BOX);
}

/* CSS 2 §9.4.2 "Inline formatting contexts"' placement of a box on a line ("boxes are laid out horizontally,
   one after the other, beginning at the top of a containing block"), for a non-replaced inline box's fragments
   and an atomic inline-level box's one fragment (a replaced element, or either kind of `inline-block`, CSS 2.2
   §10.3.9 and §10.3.10). core/layout/line_box.h owns the difference.
   The frame is the establishing box's content box: its origin (this function, one level up) plus CSS 2 §8.1's
   leading border and padding, as §10.1's second case composes it below. CSSOM View §6's `getClientRects` asks
   core/layout/line_box.h for the whole list via core/dom/element_view.c. */
static CssPx fp_relative_offset(lxb_dom_element_t *el, bool vertical);
static bool fp_relative_offset_ask(lxb_dom_element_t *el);

bool flow_inline_shift_ask(lxb_dom_element_t *el, lxb_dom_element_t *style, CssPx out[2])
{
    lxb_dom_element_t *n;

    out[0] = out[1] = css_px(0.0);
    for (n = el; n != style; n = box_tree_parent(box_tree_child_of_node(lxb_dom_interface_node(n)))) {
        DCHECK(n != NULL, "an inline box's translation was asked over lines another box establishes");
        if (!fp_relative_offset_ask(n)) return false;
        out[0] = css_px_add(out[0], fp_relative_offset(n, false));
        out[1] = css_px_add(out[1], fp_relative_offset(n, true));
    }
    return true;
}

void flow_inline_shift(lxb_dom_element_t *el, lxb_dom_element_t *style, CssPx out[2])
{
    LAYOUT_READ(flow_inline_shift_ask(el, style, out));
}

/* `flow_inline_box_rects_ask`'s rectangles, with `el`'s own translation where `own`, from the corner of `*from`, the box that
   establishes its lines. */
static bool fp_inline_box_rects_ask(lxb_dom_element_t *el, bool own, lxb_dom_element_t **from, FlowRect **out, size_t *count)
{
    lxb_dom_element_t *style = NULL;
    LineBoxFragment *frags = NULL;
    FlowRect *rects;
    FlowPoint o;
    lxb_dom_element_t *over;
    CssPx shift[2];
    char ebuf[160], sbuf[160];
    size_t n, i;

    DCHECK(el != NULL && out != NULL,
           "CSS 2 §9.4.2's fragment rectangles were asked for with no element or nowhere to report them");
    if (!line_box_inline_boxes_ask(el, &style, &frags, &n)) return false;
    over = box_tree_parent(box_tree_child_of_node(lxb_dom_interface_node(el)));
    DCHECKF(n >= 1 && frags != NULL && style != NULL,
           "%s, establishing box %s, %zu fragment(s) reported%s: "
           "CSS 2 §9.4.2's fragments were reported as none for an inline-level box that generates one. That "
           "entry's own asserts make a zero count impossible — an inline box's two edge items and an atomic "
           "inline-level box's one item are alike content the fill partitions — so this is that contract "
           "having been broken between the two files",
           box_subject(el, ebuf, sizeof ebuf), box_subject(style, sbuf, sizeof sbuf), n,
           frags == NULL ? " and no fragment array" : "");
    /* §10.1's second case, as the block-level arm composes it: where the establishing box's in-flow content
       starts (its origin, where a float, an out-of-flow ancestor or a vertical mode crashes by its own section),
       which line_box.h measures from. */
    if (!fp_content_inset_ask(style, &o) || !flow_inline_shift_ask(own ? el : over, style, shift)) {
        layout_job_scratch_free(frags);
        return false;
    }
    o.x = css_px_add(o.x, shift[0]);
    o.y = css_px_add(o.y, shift[1]);
    rects = layout_job_scratch_alloc(n * sizeof *rects);
    CHECK(rects != NULL, "out of memory placing CSS 2 §9.4.2's box fragments — one entry per fragment of one "
                         "inline box, so a failure here is the physical floor");
    for (i = 0; i < n; i++) {
        rects[i].x = css_px_add(o.x, frags[i].inline_start);
        rects[i].y = css_px_add(o.y, frags[i].block_start);
        rects[i].width = css_px_sub(frags[i].inline_end, frags[i].inline_start);
        rects[i].height = css_px_sub(frags[i].block_end, frags[i].block_start);
    }
    layout_job_scratch_free(frags);
    *from = style;
    *out = rects;
    *count = n;
    return true;
}

bool flow_text_fragment_rects_ask(const lxb_dom_node_t *text, uint32_t start, uint32_t end, FlowRect **out,
                                  size_t *count)
{
    lxb_dom_element_t *style = NULL;
    LineBoxFragment *frags = NULL;
    FlowRect *rects;
    CssPx shift[2];
    FlowPoint o;
    size_t n, i;

    DCHECK(text != NULL && out != NULL && count != NULL,
           "CSSOM View §9's text rectangles were asked for with no Text node or nowhere to report them");
    if (!line_box_text_fragments_ask(text, start, end, &style, &frags, &n)) return false;
    /* §10.1's second case over the establishing box, as `flow_inline_box_rects_ask` composes it. */
    if (!flow_content_origin_ask(style, &o) || !flow_inline_shift_ask(box_tree_parent(box_tree_child_of_node((lxb_dom_node_t *)text)),
                                                                      style, shift)) {
        layout_job_scratch_free(frags);
        return false;
    }
    o.x = css_px_add(o.x, shift[0]);
    o.y = css_px_add(o.y, shift[1]);
    rects = layout_job_scratch_alloc((n ? n : 1) * sizeof *rects);
    CHECK(rects != NULL, "out of memory placing CSSOM View §9's text rectangles");
    for (i = 0; i < n; i++) {
        rects[i].x = css_px_add(o.x, frags[i].inline_start);
        rects[i].y = css_px_add(o.y, frags[i].block_start);
        rects[i].width = css_px_sub(frags[i].inline_end, frags[i].inline_start);
        rects[i].height = css_px_sub(frags[i].block_end, frags[i].block_start);
    }
    layout_job_scratch_free(frags);
    *out = rects;
    *count = n;
    return true;
}

bool flow_inline_box_rects_within_ask(lxb_dom_element_t *el, lxb_dom_element_t *frame, FlowRect **out, size_t *count)
{
    lxb_dom_element_t *from;
    FlowPoint o;

    if (!fp_inline_box_rects_ask(el, true, &from, out, count)) return false;
    if (!flow_origin_within_ask(from, frame, &o)) {
        layout_job_scratch_free(*out);
        *out = NULL;
        *count = 0;
        return false;
    }
    for (size_t i = 0; i < *count; i++) {
        (*out)[i].x = css_px_add(o.x, (*out)[i].x);
        (*out)[i].y = css_px_add(o.y, (*out)[i].y);
    }
    return true;
}

bool flow_inline_box_rects_ask(lxb_dom_element_t *el, FlowRect **out, size_t *count)
{
    return flow_inline_box_rects_within_ask(el, NULL, out, count);
}

size_t flow_inline_box_rects(lxb_dom_element_t *el, FlowRect **out)
{
    size_t n = 0;

    LAYOUT_READ(flow_inline_box_rects_ask(el, out, &n));
    return n;
}

/* The origin of a box §9.4.2 places, before its own translation, which its question's body adds: its first fragment's corner,
   which is also an atomic inline-level box's only one ("single opaque box"), so callers need not know which they hold. */
static bool fp_line_box_offset(lxb_dom_element_t *el, FlowOffset *out)
{
    FlowRect *rects = NULL;
    size_t n = 0;

    if (!fp_inline_box_rects_ask(el, false, &out->from, &rects, &n)) return false;
    out->by = (FlowPoint){ rects[0].x, rects[0].y };
    layout_job_scratch_free(rects);
    return true;
}

/* CSS 2.1 §17.4 "Tables in the visual formatting model"'s caption: "rendered as normal block boxes inside the
   table wrapper box", so §9.4.1 places it on the wrapper's stack (core/layout/block_flow.c walks that list) and
   §10.1's second case composes the wrapper's origin with the stack position. The wrapper is the table element's
   principal box and has no border or padding (§17.4 puts them on the table box), so its origin is the table
   element's and its content edge adds nothing. */
/* Whether `el` is an in-flow flex item: css-flexbox-1 §4 "Flex Items", "each in-flow child of a flex container
   becomes a flex item". The caller has already sent an out-of-flow box to its own section. */
static bool fp_is_flex_item(lxb_dom_element_t *el)
{
    lxb_dom_element_t *parent = box_tree_parent(box_tree_child_of_node(lxb_dom_interface_node(el)));

    return parent != NULL && flex_item_display_is_flex_container(css_computed_display(parent));
}

/* A grid item: an in-flow box-tree child of a grid container (css-grid-1 §6 "Grid Items"). */
static bool fp_is_grid_item(lxb_dom_element_t *el)
{
    lxb_dom_element_t *parent = box_tree_parent(box_tree_child_of_node(lxb_dom_interface_node(el)));

    return parent != NULL && (css_computed_display_is(parent, CSS_KEYWORD_GRID) ||
                              css_computed_display_is(parent, CSS_KEYWORD_INLINE_GRID));
}

/* css-grid-1 §3.3 "Grid Areas": the item is laid out in its grid area, so its border-box origin is the
   container's content box's corner, plus the area's offset (core/layout/grid_track.h), plus the margin box's
   self-alignment offset in the area (core/layout/grid_item_alignment.h), plus the item's own leading margin,
   asked: an `auto` one is §10.2's share of the area the item's size leaves. */
static bool fp_grid_item_offset(lxb_dom_element_t *el, FlowOffset *out)
{
    lxb_dom_element_t *container = box_tree_parent(box_tree_child_of_node(lxb_dom_interface_node(el)));
    FlowPoint o;
    CssPx ax, ay, aw, ah, dx, dy, ml, mt;

    if (!fp_content_inset_ask(container, &o) ||
        !grid_item_area_origin_ask(container, lxb_dom_interface_node(el), &ax, &ay) ||
        !grid_item_area_extents_ask(container, lxb_dom_interface_node(el), &aw, &ah) ||
        !grid_item_self_alignment_offset_ask(container, el, aw, false, &dx) ||
        !grid_item_self_alignment_offset_ask(container, el, ah, true, &dy) ||
        !used_value_px_ask(el, "margin-left", &ml) || !used_value_px_ask(el, "margin-top", &mt))
        return false;
    out->from = container;
    out->by.x = css_px_add(o.x, css_px_add(css_px_add(ax, dx), ml));
    out->by.y = css_px_add(o.y, css_px_add(css_px_add(ay, dy), mt));
    return true;
}

/* A flex item's border-box offset: its container's content box's corner (the leading border and padding) plus css-flexbox-1 §9.5's and §9.6's placement inside it (core/layout/flex_position.h).
   False ("not yet") when a placement operand was deferred. */
static bool fp_flex_item_offset(lxb_dom_element_t *el, FlowOffset *out)
{
    lxb_dom_element_t *container = box_tree_parent(box_tree_child_of_node(lxb_dom_interface_node(el)));
    FlowPoint o;
    CssPx dx, dy;

    if (!fp_content_inset_ask(container, &o) || !flex_position_operands_ask(container)) return false;
    flex_position_item_offset(container, el, &dx, &dy);
    out->from = container;
    out->by.x = css_px_add(o.x, dx);
    out->by.y = css_px_add(o.y, dy);
    return true;
}

static bool fp_caption_offset(lxb_dom_element_t *el, FlowOffset *out)
{
    CssPx top;

    if (!block_flow_child_top_ask(el, &top) || !used_value_offset_operands_ask(el, false)) return false;
    out->from = used_value_stacking_container(el);
    out->by.x = fp_left_offset(el, used_value_containing_block_width(el));
    out->by.y = top;
    return true;
}

/* CSS 2.1 §17.5's rules 3 and 4: a column or column group box over the grid columns it occupies, in every row. One past the grid's
   columns stands at the table's end. */
static bool fp_table_column_offset(lxb_dom_element_t *el, FlowOffset *out)
{
    size_t first = 0, span = 0;
    TableColumnBoxMap boxes;
    FpTableFrame f;

    if (!fp_table_frame_build_ask(el, &f)) return false;
    table_column_boxes_build(f.table, f.widths.ncols, &boxes);
    while (first < f.widths.ncols && boxes.cols[first].column != el && boxes.cols[first].column_group != el) first++;
    while (first + span < f.widths.ncols &&
           (boxes.cols[first + span].column == el || boxes.cols[first + span].column_group == el))
        span++;
    table_column_boxes_release(&boxes);
    *out = (FlowOffset){ .from = f.from, .by = fp_table_grid_origin(&f, 0, first, span) };
    fp_table_frame_release(&f);
    return true;
}

static void fp_require_placeable(lxb_dom_element_t *el)
{
    CssDisplay d = css_computed_display(el);
    char nbuf[160];
    bool inline_level;

    DCHECKF(d.kind != CSS_DISPLAY_BOX,
           "%s: "
           "CSS 2 §9.4.1's placement was asked for an element that GENERATES NO BOX — css-display-3 §2.5 "
           "\"Box Generation: the none and contents keywords\" gives `contents` no box of its own and `none` "
           "no box at all (\"The element and its descendants generate no boxes or text sequences.\"), and "
           "core/dom/element_view.h's one box "
           "predicate reads exactly those two values. The caller's own step establishes the box exists before "
           "asking where it is, so this is that predicate and this test disagreeing",
           box_subject(el, nbuf, sizeof nbuf));
    /* `inline` and `inline-block` are placed by §9.4.2 (`fp_line_box_offset`) before this is asked. What is left
       is atomic inline-level boxes (CSS 2.1 §9.2.2 "Inline-level elements and inline boxes") whose module
       outside CSS 2.1 §10 owns a number the line needs. */
    inline_level = css_display_spells(d, CSS_KEYWORD_INLINE_TABLE);
    if (inline_level)
        DFAILF("%s: an `inline-table`, an atomic inline-level box (CSS 2.1 §9.2.2 \"Inline-level elements and "
               "inline boxes\") that §9.4.2 places on a line once core/layout/line_box.c collects it. BUILD CSS 2.2 "
               "§10.8.1's first-row baseline for it, as css-grid-1 §10.6 is built for an `inline-grid`",
               box_subject(el, nbuf, sizeof nbuf));
    /* What is left is block-level (CSS 2.1 §9.2.1 'Block-level elements and block boxes'), which §9.4.1's rules
       describe. A `table` stays here: §17.4 'Tables in the visual formatting model' makes the wrapper
       block-level for `display: table`, so its origin is §9.4.1's and §17.5 owns what is inside it. */
}

/* ---- CSS 2.1 §10.3.7's and §10.6.4's static position, as a coordinate --------------------------------------
 * core/layout/block_flow.h answers where §9.4.1's stack would have put the hypothetical box, in its own
 * containing block's frame; the sections want that distance from §10.1's third or fourth rectangle, so the
 * static position is a difference of two origins.
 *
 * Only the vertical rule is a stack; the horizontal rule ("each box's left outer edge touches the left edge of
 * the containing block") puts the margin edge at the block's content edge whatever the siblings did. `trailing`
 * is §10.3.7's `right` with its sign, for an `rtl` containing block only, never on the block axis.
 *
 * Named residual: the hypothetical box's inline size is not solved. Exact while its margin edge touches the
 * containing block's edge (no width needed; `rtl` uses the block's `used_value_content_px`). Not covered: an
 * `auto` horizontal margin, which §10.3.3's rules 2 and 4 turn into slack that centres the box. Next: §10.3.3's
 * solve over the hypothetical box with its in-flow `width`. Absence shows as an absolutely positioned box with
 * `margin-left: auto` and no declared `left` sitting at the leading content edge, where a browser centres it. */

/* How far `el`'s padding box's leading edge is from its border box's. */
static bool fp_padding_inset_ask(lxb_dom_element_t *el, bool vertical, CssPx *out)
{
    if (!scroll_bars_leading_ask(el)) return false;
    *out = css_px_add(used_value_leading_border_px(el, vertical), scroll_bars_leading_px(el, vertical));
    return true;
}

bool flow_padding_box_origin_within_ask(lxb_dom_element_t *el, lxb_dom_element_t *frame, FlowPoint *out)
{
    FlowPoint p, d;

    if (!flow_origin_within_ask(el, frame, &p) || !fp_padding_inset_ask(el, false, &d.x) || !fp_padding_inset_ask(el, true, &d.y))
        return false;
    out->x = css_px_add(p.x, d.x);
    out->y = css_px_add(p.y, d.y);
    return true;
}

/* `flow_padding_box_origin` without a drive: false ("not yet") as `flow_border_box_origin_ask` answers it. */
bool flow_padding_box_origin_ask(lxb_dom_element_t *el, FlowPoint *out) { return flow_padding_box_origin_within_ask(el, NULL, out); }

bool flow_content_inset_ask(lxb_dom_element_t *el, bool vertical, CssPx *out)
{
    CssPx offset, text, cell;

    DCHECK(el != NULL && out != NULL, "an in-flow content inset was asked for with no element or no out");
    if (!button_layout_content_offset_ask(el, vertical, &offset) || !control_text_offset_ask(el, vertical, &text) ||
        !table_cell_content_offset_ask(el, vertical, &cell))
        return false;
    *out = css_px_add(used_value_leading_edge_px(el, vertical), css_px_add(css_px_add(offset, text), cell));
    return true;
}

CssPx flow_content_inset(lxb_dom_element_t *el, bool vertical)
{
    CssPx px;

    LAYOUT_READ(flow_content_inset_ask(el, vertical, &px));
    return px;
}

bool flow_content_origin_within_ask(lxb_dom_element_t *el, lxb_dom_element_t *frame, FlowPoint *out)
{
    FlowPoint p, d;

    if (!flow_origin_within_ask(el, frame, &p) || !fp_content_inset_ask(el, &d)) return false;
    out->x = css_px_add(p.x, d.x);
    out->y = css_px_add(p.y, d.y);
    return true;
}

bool flow_content_origin_ask(lxb_dom_element_t *el, FlowPoint *out) { return flow_content_origin_within_ask(el, NULL, out); }

/* §10.1's third and fourth cases as a coordinate: the leading edge, on the axis asked, of the rectangle an absolutely positioned
   box's offsets are stated against, from the corner of `*from`'s border box, NULL for the ICB. The extent is the caller's
   (`used_value_containing_block_width`, or §10.6.4's block-axis twin). False ("not yet") when an inline ancestor's rectangle was
   deferred; `*out` is then unwritten. */
static bool fp_abs_cb_leading_ask(lxb_dom_element_t *el, bool vertical, lxb_dom_element_t **from, CssPx *out)
{
    lxb_dom_element_t *anc = NULL;
    char nbuf[160];

    *from = NULL;
    switch (used_value_abs_containing_block(el, &anc)) {
    case USED_VALUE_ABS_CB_INITIAL:
        /* §10.1: the initial containing block is "anchored at the canvas origin", this component's origin, but for a gutter
           before it. */
        *out = fp_icb_leading(el, vertical);
        return true;
    case USED_VALUE_ABS_CB_VIEWPORT:
        /* css-position-3 §2.1 "Containing Blocks of Positioned Boxes": a fixed box's containing block is "the
           layout viewport … as a result, fixed boxes do not move when the document is scrolled". Its place is
           stated where the viewport stands before any scroll, at the initial containing block, whose "dimensions
           of the viewport" it has, and no reader takes the window's scroll from it
           (core/dom/element_scroll_position.h). §10.3.7 has the static position there in its own words: "the
           containing block of fixed positioned elements is the initial containing block instead of the viewport,
           and all scrollable boxes should be assumed to be scrolled to their origin". */
        *out = fp_icb_leading(el, vertical);
        return true;
    case USED_VALUE_ABS_CB_PADDING_EDGE: {
        /* §10.1's fourth case: "the containing block is formed by the padding edge of the ancestor". */
        DCHECKF(anc != NULL,
               "%s: §10.1's FOURTH case names \"the padding edge of the ancestor\" and `uv_cb` reported that "
               "case with no ancestor. The tag and the element are written together out of one walk, so a "
               "NULL here is that walk having produced a case it has no box for",
               box_subject(el, nbuf, sizeof nbuf));
        *from = anc;
        return fp_padding_inset_ask(anc, vertical, out);
    }
    case USED_VALUE_ABS_CB_INLINE: {
        /* The same case over an inline ancestor: its rectangle sits in the establishing block's content box,
           placed as `flow_inline_box_rects_ask` places a fragment. */
        lxb_dom_element_t *est = NULL;
        UsedValueInlineCb r;
        CssPx shift[2];
        FlowPoint o;

        if (!used_value_inline_cb_ask(anc, &est, &r) || !fp_content_inset_ask(est, &o) ||
            !flow_inline_shift_ask(anc, est, shift))
            return false;
        *from = est;
        *out = vertical ? css_px_add(css_px_add(o.y, shift[1]), r.top) : css_px_add(css_px_add(o.x, shift[0]), r.left);
        return true;
    }
    }
    DFAILF("%s: §10.1 gives an absolutely positioned box one of four rectangles and this is a fifth",
           box_subject(el, nbuf, sizeof nbuf));
    *out = css_px(0.0);
    return true;
}

bool flow_static_position_ask(lxb_dom_element_t *el, bool vertical, StaticPositionEdge edge, CssPx *out)
{
    lxb_dom_element_t *spcb, *cb_from;   /* both edges are measured from `cb_from`, so neither turns on where that is */
    FlowPoint o, c;
    CssPx edge_at, cb_edge, cb_extent, top;
    char nbuf[160];

    DCHECK(el != NULL, "CSS 2.1 §10.3.7's static position was asked for with no element");
    DCHECKF(edge == static_position_edge(el, vertical),
            "%s: the static position was asked at an edge css-position-3 §3.5.1 does not give it",
            box_subject(el, nbuf, sizeof nbuf));
    /* The root's hypothetical static box is in the initial containing block, §10.1's first case, which is
       also its containing block as an absolutely positioned box: the static position is that rectangle's own
       edge on every arm. */
    if (fp_is_root(lxb_dom_interface_node(el))) {
        *out = css_px(0.0);
        return true;
    }
    spcb = block_flow_static_position_containing_block(el);
    /* The release arm of that entry's DFAIL (an element outside a rendered tree) answers no block container;
       the static position is then the containing block's own edge. */
    if (spcb == NULL) {
        *out = css_px(0.0);
        return true;
    }
    if (!fp_abs_cb_leading_ask(el, vertical, &cb_from, &cb_edge)) return false;
    if (block_flow_is_flex_or_grid_container(spcb)) {
        /* css-position-3 §3.5.3's Flex and Grid Layout: the margin box is aligned in the static-position
           rectangle, so the position is the rectangle's edge or centre that `edge` names. */
        CssPx lo, extent;

        if (!flow_origin_within_ask(spcb, cb_from, &o) || !static_position_rect_ask(el, spcb, vertical, &lo, &extent))
            return false;
        edge_at = css_px_add(vertical ? o.y : o.x, lo);
        if (edge == STATIC_POSITION_CENTER) edge_at = css_px_add(edge_at, css_px_scale(extent, 0.5));
        if (edge == STATIC_POSITION_AFTER) edge_at = css_px_add(edge_at, extent);
    } else if (block_flow_static_box_on_line(el)) {
        /* css-position-3 §3.5.3's Inline Layout: an inline-level hypothetical box's static-position rectangle
           spans the line-over and line-under sides of its line box "and [is] positioned at its inline-start
           static position", both measured from the block container's content box, so its §8.1 leading border
           and padding are added as below. */
        lxb_dom_element_t *establishing;
        CssPx lx, ly;

        DCHECKF(edge == STATIC_POSITION_BEFORE,
                "%s: CSS 2.1 §10.3.7's `rtl` static position was asked of a hypothetical box on a line. BUILD "
                "the inline-start position of a right-to-left line from the fill's placeholder",
                box_subject(el, nbuf, sizeof nbuf));
        if (!line_box_static_position_ask(el, &establishing, &lx, &ly) || !flow_content_origin_within_ask(spcb, cb_from, &c))
            return false;
        DCHECKF(establishing == spcb,
                "%s: the line holding its placeholder is in a different block container from CSS 2.1 §10.3.7's "
                "static-position containing block; both are the nearest block container ancestor",
                box_subject(el, nbuf, sizeof nbuf));
        edge_at = vertical ? css_px_add(c.y, ly) : css_px_add(c.x, lx);
    } else if (vertical) {
        DCHECKF(edge == STATIC_POSITION_BEFORE,
                "%s: CSS 2.1 §10.6.4 states a static position for `top` only, and a block container's "
                "hypothetical box was asked another", box_subject(el, nbuf, sizeof nbuf));
        /* §9.4.1's vertical rule from the walk that implements it, measured from where the static-position
           containing block's in-flow content starts, as §10.1's second case does for an in-flow box. */
        if (!block_flow_static_child_top_ask(el, &top) || !flow_content_origin_within_ask(spcb, cb_from, &c)) return false;
        edge_at = css_px_add(c.y, top);
    } else if (edge == STATIC_POSITION_BEFORE) {
        /* §9.4.1's horizontal rule: "each box's left outer edge touches the left edge of the containing block".
           The outer edge is §8.1's margin edge, what §10.3.7 asks for, so it is the block's left content edge. */
        if (!flow_content_origin_within_ask(spcb, cb_from, &c)) return false;
        edge_at = c.x;
    } else {
        /* "(for right-to-left formatting, right edges touch)": the right margin edge is at the block's right
           content edge, its left one plus its content width. */
        CssPx inner;

        if (!flow_content_origin_within_ask(spcb, cb_from, &c) || !used_value_content_ask(spcb, false, &inner)) return false;
        edge_at = css_px_add(c.x, inner);
    }
    if (edge != STATIC_POSITION_AFTER) {
        *out = css_px_sub(edge_at, cb_edge);
        return true;
    }
    /* §10.3.7's `right` is measured from the containing block's right edge, positive leftwards, so the
       subtraction is reversed and the rectangle's extent (the ancestor's padding box under §10.1's fourth
       case) is added to reach that edge; the block axis reads its height the same way. */
    if (vertical) {
        bool definite;

        if (!used_value_abs_cb_height_ask(el)) return false;
        cb_extent = css_px(0.0);
        definite = used_value_containing_block_height(el, &cb_extent);
        DCHECKF(definite, "%s: §10.1 gave an absolutely positioned box a containing block with no height",
                box_subject(el, nbuf, sizeof nbuf));
    } else {
        cb_extent = used_value_containing_block_width(el);
    }
    *out = css_px_sub(css_px_add(cb_edge, cb_extent), edge_at);
    return true;
}

CssPx flow_static_position(lxb_dom_element_t *el, bool vertical, StaticPositionEdge edge)
{
    CssPx v;

    LAYOUT_READ(flow_static_position_ask(el, vertical, edge, &v));
    return v;
}

/* CSS 2 §9.3.2 "Box offsets: `top`, `right`, `bottom`, `left`"' placement of an absolutely positioned box:
   §10.3.7's equation puts its leading border edge at the containing block's leading edge plus the used offset
   plus the used margin. No ancestor border or padding is added, because §10.1's fourth case is already the
   padding edge (`fp_abs_cb_leading_ask`); that is the difference from §10.1's second case below.
   The operands §10.3.7's and §10.6.4's solve reads on both axes are asked first
   (`used_value_abs_solve_ask`), so a deferred stack walk answers false ("not yet") before anything is computed
   and the solve then finds them answered. */
static bool fp_abs_offset_ask(lxb_dom_element_t *el, FlowOffset *out)
{
    CssPx x0, y0, ml, mt;

    if (!used_value_abs_solve_ask(el, false) || !used_value_abs_solve_ask(el, true) ||
        !used_value_px_ask(el, "margin-left", &ml) || !used_value_px_ask(el, "margin-top", &mt))
        return false;
    if (!fp_abs_cb_leading_ask(el, false, &out->from, &x0) || !fp_abs_cb_leading_ask(el, true, &out->from, &y0))
        return false;
    out->by.x = css_px_add(css_px_add(x0, used_value_abs_offset_px(el, false)), ml);
    out->by.y = css_px_add(css_px_add(y0, used_value_abs_offset_px(el, true)), mt);
    return true;
}

/* CSS 2.2 §9.4.3 "Relative positioning"'s translation on one axis, or zero where the section does not apply.
   §9.4.3 is stated over a box that "has been laid out according to the normal flow or floated" and is then
   "shifted relative to this position"; a box whose `position` is not `relative` is not shifted by it. The
   composition and `fp_origin_agrees` below must add the same term, so it is asked in one place. */
static CssPx fp_relative_offset(lxb_dom_element_t *el, bool vertical)
{
    if (!css_computed_keyword_is(el, "position", CSS_KEYWORD_RELATIVE)) return css_px(0.0);
    return used_value_rel_offset_px(el, vertical);
}

/* The used lengths `fp_relative_offset` reads of `el` on both axes, asked. False ("not yet") when one was
   deferred. */
static bool fp_relative_offset_ask(lxb_dom_element_t *el)
{
    return !css_computed_keyword_is(el, "position", CSS_KEYWORD_RELATIVE) ||
           (used_value_insets_ask(el, false, false) && used_value_insets_ask(el, true, false));
}

/* §10.1's second case re-derived from the record, for an assertion only (the check core/layout/
   flow_placement.h's §10.1 section is written around). It reads the containing block's recorded point, the
   box's stack position from core/layout/block_flow.c's record, the edges from the cascade, and §9.4.3's
   translation from core/layout/used_value.h, so it can disagree with the recorded point. A disagreement means
   the record answered for a box it does not hold, or a computed value moved inside the pass.
   It peeks rather than asks (`flow_placement_origin_peek` counts and recurses nowhere), keeping it O(1):
   asking would trigger the ancestor's check, exponential in depth. It answers true where it cannot speak (no
   pass, another arm's point, an ancestor or stack position not held), which `derived_from` being NULL
   records. */
/* Whether one of `el`'s two insets on an axis is a percentage or a math function that may hold one. */
static bool fp_inset_has_percentage(lxb_dom_element_t *el, bool vertical)
{
    CssLength a = css_computed_length(el, vertical ? "top" : "left");
    CssLength b = css_computed_length(el, vertical ? "bottom" : "right");

    return a.kind == CSS_LENGTH_PERCENTAGE || a.kind == CSS_LENGTH_CALCULATED || b.kind == CSS_LENGTH_PERCENTAGE ||
           b.kind == CSS_LENGTH_CALCULATED;
}

static bool fp_origin_agrees(lxb_dom_element_t *el, const lxb_dom_element_t *cb, FlowPoint rec)
{
    FlowPoint o;
    CssPx     top, x, y;
    bool      side, bottom;

    if (cb == NULL) return true;
    /* A block an inline box is broken around is moved by that box too, whose lengths may not be held. */
    if (box_tree_parent(box_tree_child_of_node(lxb_dom_interface_node(el))) != cb) return true;
    /* A button's and a table cell's content offsets are asks (core/layout/button_layout.h, table_height.h), which this peek
       may not make. */
    if (button_layout_flow_root((lxb_dom_element_t *)cb) ||
        table_box_kind(css_computed_display((lxb_dom_element_t *)cb)) == TABLE_BOX_CELL)
        return true;
    if (sizing_context_tried(lxb_dom_interface_node((lxb_dom_element_t *)cb), &side, &bottom))
        o = (FlowPoint){ css_px(0.0), css_px(0.0) };
    else if (!flow_placement_origin_peek(cb, &o, NULL)) return true;
    if (!flow_placement_peek(el, &top)) return true;
    /* The used lengths the composition reads are peeked, never asked: a check inside an assert takes no question,
       and a shed may have released them. A relative box's percentage offset reads its containing block's. */
    if (!used_value_containing_block_width_held(el, &x) || !used_value_px_held(el, "margin-left") ||
        !used_value_px_held(el, "margin-right") || !used_value_px_held(el, "width") ||
        !used_value_px_held(el, "padding-left") || !used_value_px_held(el, "padding-right") ||
        !used_value_px_held((lxb_dom_element_t *)cb, "padding-left") ||
        !used_value_px_held((lxb_dom_element_t *)cb, "padding-top") ||
        (css_computed_keyword_is(el, "position", CSS_KEYWORD_RELATIVE) &&
         (fp_inset_has_percentage(el, false) || fp_inset_has_percentage(el, true))))
        return true;
    /* The offset first, as the question adds it up, so the two sums round alike. */
    x = css_px_add(used_value_leading_edge_px((lxb_dom_element_t *)cb, false), fp_left_offset(el, used_value_containing_block_width(el)));
    y = css_px_add(used_value_leading_edge_px((lxb_dom_element_t *)cb, true), top);
    /* CSS 2.2 §9.4.3's term is part of the equation: the recorded point includes this box's relative
       translation (see `flow_border_box_origin`). The ancestor's needs no term: `o` is its recorded point,
       which carries it. */
    x = css_px_add(o.x, css_px_add(x, fp_relative_offset(el, false)));
    y = css_px_add(o.y, css_px_add(y, fp_relative_offset(el, true)));
    return layout_example_same(x, rec.x) && layout_example_same(y, rec.y);
}

/* CSS 2.2 §9.5.1's placement of float `el` (core/layout/float_placement.h), which is in its context root's
   content-box frame, from that root's corner. §9.4.3's relative translation shifts a box "once
   [it] has been laid out according to the normal flow or floated", so the translations of the boxes between the
   root and the float move it too; the root's own is in its origin, and the float's is added by the caller. */
static bool fp_float_offset(lxb_dom_element_t *el, FlowOffset *out)
{
    lxb_dom_element_t *n, *parent = box_tree_parent(box_tree_child_of_node(lxb_dom_interface_node(el))), *root;
    FlowFloatBox b;
    FlowPoint o;
    CssPx ml, mt;
    char nbuf[160];

    DCHECKF(parent != NULL, "%s floats with no element parent", box_subject(el, nbuf, sizeof nbuf));
    root = block_flow_context_root(parent);
    if (!float_placement_ask(el, &b) || !fp_content_inset_ask(root, &o) ||
        !used_value_px_ask(el, "margin-left", &ml) || !used_value_px_ask(el, "margin-top", &mt))
        return false;
    for (n = parent; n != root; n = box_tree_parent(box_tree_child_of_node(lxb_dom_interface_node(n))))
        if (!fp_relative_offset_ask(n)) return false;
    out->from = root;
    out->by.x = css_px_add(o.x, css_px_add(b.left, ml));
    out->by.y = css_px_add(o.y, css_px_add(b.top, mt));
    for (n = parent; n != root; n = box_tree_parent(box_tree_child_of_node(lxb_dom_interface_node(n)))) {
        out->by.x = css_px_add(out->by.x, fp_relative_offset(n, false));
        out->by.y = css_px_add(out->by.y, fp_relative_offset(n, true));
    }
    return true;
}

/* CSS 2 §8.1 "Box dimensions"' border box, placed through §10.1's cases from the box that places it. Answers false ("not yet") when
   §9.4.1's walk or a length deferred a question; `*out` is then unwritten. */
static bool fp_border_box_offset_compute(lxb_dom_element_t *el, FlowOffset *out)
{
    FlowPoint p = { { 0.0, CSS_ENV_NONE, NULL }, { 0.0, CSS_ENV_NONE, NULL } };
    lxb_dom_node_t *n;
    lxb_dom_element_t *cb;
    FlowPoint o;
    CssPx top, shift[2];
    /* `vbuf` holds a computed value at two sites and a node name at the third, so it is sized for the wider. */
    char nbuf[160], vbuf[160];

    DCHECK(el != NULL, "a border box's position was asked for with no element");
    n = lxb_dom_interface_node(el);

    /* §9.4.1 places boxes in normal flow; §9.3's positioning scheme sends other boxes to their own sections
       first. */
    /* CSS 2 §9.3.1 takes an absolutely positioned box out of normal flow: its position is §9.3.2's offsets over
       §10.1's third or fourth case, solved by §10.3.7 and §10.6.4, whose `auto` cases use the static
       position, so this consumes §9.4.1's flow layout. */
    if (css_computed_keyword_is(el, "position", CSS_KEYWORD_ABSOLUTE) || css_computed_keyword_is(el, "position", CSS_KEYWORD_FIXED))
        return fp_abs_offset_ask(el, out);
    /* CSS 2 §9.5.1's placement for the root, the one float whose containing block (the initial containing
       block) holds no other box: "a floating box's outer top may not be higher than the top of its containing
       block" and "must be placed as high as possible", and "a left-floating box must be put as far to the left
       as possible, a right-floating box as far to the right as possible", so its outer edges are the ICB's. */
    if (block_flow_is_floated(el) && fp_is_root(n)) {
        if (!used_value_offset_operands_ask(el, false) || !used_value_px_ask(el, "margin-top", &p.y)) return false;
        if (!block_flow_float_is_right(el)) {
            p.x = used_value_px(el, "margin-left");
        } else {
            p.x = css_px_sub(css_px_sub(fp_icb_width(el), used_value_px(el, "margin-right")),
                             used_value_border_edge_px(el, false));
        }
        p.x = css_px_add(p.x, fp_icb_leading(el, false));
        *out = (FlowOffset){ .by = p };
        return true;
    }
    if (block_flow_is_floated(el)) return fp_float_offset(el, out);
    fp_require_horizontal_tb(el);
    /* §9.4's two normal-flow contexts are alternatives chosen by level, so a box on a line leaves through
       §9.4.2 here, like floats and out-of-flow boxes above. */
    if (fp_is_on_a_line_box(el)) return fp_line_box_offset(el, out);
    /* CSS 2.1 §17.5 Visual layout of table contents places row, cell and row group boxes, which must not fall
       through to §9.4.1's rules; all go through `fp_table_grid_origin`. The three row group displays are
       tested as keywords rather than routed through `table_box_kind_is_row_group`'s enum. */
    if (css_computed_display_is(el, CSS_KEYWORD_TABLE_ROW)) return fp_table_row_offset(el, out);
    if (css_computed_display_is(el, CSS_KEYWORD_TABLE_CELL)) return fp_table_cell_offset(el, out);
    if (css_computed_display_is(el, CSS_KEYWORD_TABLE_ROW_GROUP) ||
        css_computed_display_is(el, CSS_KEYWORD_TABLE_HEADER_GROUP) ||
        css_computed_display_is(el, CSS_KEYWORD_TABLE_FOOTER_GROUP))
        return fp_table_row_group_offset(el, out);
    if (css_computed_display_is(el, CSS_KEYWORD_TABLE_COLUMN) || css_computed_display_is(el, CSS_KEYWORD_TABLE_COLUMN_GROUP))
        return fp_table_column_offset(el, out);
    if (css_computed_display_is(el, CSS_KEYWORD_TABLE_CAPTION)) return fp_caption_offset(el, out);
    if (fp_is_flex_item(el)) return fp_flex_item_offset(el, out);
    if (fp_is_grid_item(el)) return fp_grid_item_offset(el, out);
    fp_require_placeable(el);

    /* §10.1's first case, §9.4.1's base case: the root's containing block is the ICB, "anchored at the canvas
       origin", so both rules reduce to its own margins. With no preceding sibling it begins at the ICB's top,
       and "margins of the root element's box do not collapse" (§8.3.1 'Collapsing margins'), so the vertical
       distance is its own used `margin-top`. */
    if (fp_is_root(n)) {
        /* §9.4.1's vertical rule at the top of the containing block, with §8.3.1's root-element exception. */
        if (!used_value_offset_operands_ask(el, false) || !used_value_px_ask(el, "margin-top", &p.y)) return false;
        p.x = css_px_add(fp_left_offset(el, fp_icb_width(el)), fp_icb_leading(el, false));
        *out = (FlowOffset){ .by = p };
        return true;
    }

    /* §10.1's second case, §9.4.1's inductive step: the containing block is "the content edge of the nearest
       block container ancestor box", so the offset is that box's leading border and padding
       (§8.1) plus §9.4.1's offsets: horizontally the same touching rule over the containing block's width,
       vertically core/layout/block_flow.h's stack (preceding in-flow siblings' used heights with §8.3.1's
       collapsing). It terminates at the root, whose containing block (the ICB) is no element's box. */
    cb = used_value_containing_block(el);
    DCHECKF(cb != NULL,
           "%s, parent %s: "
           "CSS 2.1 §10.1 answered NULL — its first case, the initial containing block — for an element that is "
           "not the root. The two tests are the same test (a node whose parent is the Document), so they have "
           "come apart",
           box_subject(el, nbuf, sizeof nbuf), box_subject_node(n->parent, vbuf, sizeof vbuf));
    if (!fp_content_inset_ask(cb, &o) || !block_flow_child_top_ask(el, &top) ||
        !used_value_offset_operands_ask(el, false) ||
        !flow_inline_shift_ask(box_tree_parent(box_tree_child_of_node(n)), cb, shift))
        return false;
    /* CSS 2.2 §9.2.1.1 "Anonymous block boxes": "When such an inline box is affected by relative positioning, any resulting
       translation also affects the block-level box contained in the inline box." */
    p.x = css_px_add(css_px_add(o.x, shift[0]), fp_left_offset(el, used_value_containing_block_width(el)));
    p.y = css_px_add(css_px_add(o.y, shift[1]), top);
    *out = (FlowOffset){ .from = cb, .by = p, .stacked = true };
    return true;
}

bool flow_offset_ask(lxb_dom_element_t *el, FlowOffset *out)
{
    const LayoutQuestion q = layout_question(LAYOUT_Q_OFFSET, el, 1u);
    LayoutAnswer a;

    LAYOUT_QUESTION_REPEAT_CHECK(q,
        "A box's offset asked for itself: a term of its own placement read the offset being derived. Fix it at the rule that "
        "re-enters, never by a limit.");
    if (!cssom_style_ask(el) || !layout_job_ask(q, &a)) return false;
    *out = a.offset;
    return true;
}

bool flow_position_offset_question_run(LayoutQuestion q, LayoutAnswer *a)
{
    lxb_dom_element_t *el = q.element;
    FlowOffset o;

    DCHECKF(q.kind == LAYOUT_Q_OFFSET && el != NULL && q.code == 1u,
            "a border-box offset body was handed a question of kind %d with parameter %u", (int)q.kind, q.code);
    if (!fp_relative_offset_ask(el) || !fp_border_box_offset_compute(el, &o)) return false;
    /* CSS 2.2 §9.4.3 "Relative positioning", applied once here because it shifts any placement: "Once a box has
       been laid out according to the normal flow or floated, it may be shifted relative to this position."
       What is placed from this box is moved with it, so descendants inherit the translation through §10.1's second case, and a
       `position: absolute` child of a relative parent moves too.
       "Offsetting a box (B1) in this way has no effect on the box (B2) that follows" holds because
       `block_flow_child_top_ask` derives from used heights and §8.3.1 and calls nothing in this file; a stack walk
       that read a border-box origin would break it without this file changing.
       Table-internal boxes take the term too: §9.3.1 says "The effect of 'position:relative' on
       table-row-group, table-header-group, table-footer-group, table-row, table-column-group, table-column,
       table-cell, and table-caption elements is undefined", which permits it, as browsers do. */
    o.by.x = css_px_add(o.by.x, fp_relative_offset(el, false));
    o.by.y = css_px_add(o.by.y, fp_relative_offset(el, true));
    a->offset = o;
    return true;
}

/* Whether what `n` is placed from is asked before `frame` is, in climbing both to a box they share. */
static bool fp_climbs_first(const lxb_dom_element_t *n, const lxb_dom_element_t *frame)
{
    if (n == NULL) return false;
    return frame == NULL || !flat_tree_is_descendant(lxb_dom_interface_node((lxb_dom_element_t *)frame),
                                                     lxb_dom_interface_node((lxb_dom_element_t *)n));
}

bool flow_origin_within_ask(lxb_dom_element_t *el, lxb_dom_element_t *frame, FlowPoint *out)
{
    FlowPoint p = { css_px(0.0), css_px(0.0) };
    FlowOffset o;

    DCHECK(el != NULL && out != NULL, "a box's place in another was asked for with no element or no out");
    if (frame == NULL) return flow_border_box_origin_ask(el, out);
    /* A float is placed from its context's root and a cell from its table, past boxes they are in: such a box's own place from there
       is taken off. */
    while (el != frame) {
        if (fp_climbs_first(el, frame)) {
            if (!flow_offset_ask(el, &o)) return false;
            p.x = css_px_add(p.x, o.by.x);
            p.y = css_px_add(p.y, o.by.y);
            el = o.from;
        } else {
            DCHECK(frame != NULL, "two boxes' places were climbed past the initial containing block");
            if (!flow_offset_ask(frame, &o)) return false;
            p.x = css_px_sub(p.x, o.by.x);
            p.y = css_px_sub(p.y, o.by.y);
            frame = o.from;
        }
    }
    *out = p;
    return true;
}

/* CSS 2 §8.1 "Box dimensions"' border-box origin, a stacked question (LAYOUT_Q_ORIGIN). The cost removed is a
   recursion: §10.1's second case climbs the containing-block chain, so the body asks its containing block's
   origin and the drive computes the chain one question per ancestor, never one C frame per level. The pass's
   placement record serves a box already derived; outside a pass nothing is held, so `offsetTop` between two
   renders derives afresh. The census counts an ask at the attempt that answers it: a "not yet" attempt is asked
   again. */
bool flow_border_box_origin_ask(lxb_dom_element_t *el, FlowPoint *out)
{
    FlowPoint                p;
    const lxb_dom_element_t *cb = NULL;
    LayoutQuestion           q;
    LayoutAnswer             a;

    DCHECK(el != NULL && out != NULL, "a border box's position was asked for with no element or no out");
    /* While its scroll bars are found out a container is at the origin, since they turn on no box around it. */
    if (!cssom_style_ask(el)) return false;
    if (scroll_bars_are_tried(el)) {
        *out = (FlowPoint){ css_px(0.0), css_px(0.0) };
        return true;
    }
    if (flow_placement_origin_peek(el, &p, &cb)) {
        (void)flow_placement_origin_ask(el, &p, &cb);
        DCHECKF(fp_origin_agrees(el, cb, p),
                "CSS 2 §10.1's second case puts this box's border-box origin at its containing block's "
                "origin plus that block's leading border and padding plus §9.4.1's stack position, and CSS "
                "2.2 §9.4.3 \"Relative positioning\" then SHIFTS that point by this box's own used `left` and "
                "`top`; the point this pass recorded for it no longer satisfies that equation — recorded "
                "(%g, %g). The FOUR operands come from four places: the containing block's own recorded "
                "point, core/layout/block_flow.c's placement record, the CASCADE, and "
                "core/layout/used_value.h's §9.4.3 pair. So this is one of two things "
                "and they take opposite work. EITHER the record answered for a box it does not hold — read "
                "core/layout/flow_placement.c's probe, which is the only code that decides which entry a key "
                "reaches — OR a computed value moved INSIDE the pass, which is the axis the pass's tree "
                "version cannot see and which solver/dom_cow.c's attribute chokepoint exists to make "
                "impossible. If that chokepoint did not fire, the change arrived by a route it does not own "
                "and the route is the finding",
                p.x.px, p.y.px);
        *out = p;
        return true;
    }
    q = layout_question(LAYOUT_Q_ORIGIN, el, 1u);
    LAYOUT_QUESTION_REPEAT_CHECK(q,
        "A box's border-box origin asked for itself: a term of its own placement read the origin being derived. "
        "Fix it at the rule that re-enters, never by a limit.");
    if (!layout_job_ask(q, &a)) return false;
    *out = a.origin;
    return true;
}

bool flow_position_origin_question_run(LayoutQuestion q, LayoutAnswer *a)
{
    lxb_dom_element_t *el = q.element;
    FlowOffset         o;
    FlowPoint          p = { css_px(0.0), css_px(0.0) };

    DCHECKF(q.kind == LAYOUT_Q_ORIGIN && el != NULL && q.code == 1u,
            "a border-box origin body was handed a question of kind %d with parameter %u", (int)q.kind, q.code);
    if (!flow_offset_ask(el, &o) || (o.from != NULL && !flow_border_box_origin_ask(o.from, &p))) return false;
    /* A trial of a scroll container's bars this question asked for may have placed the box, and recorded it. */
    if (flow_placement_origin_ask(el, &p, NULL)) {
        a->origin = p;
        return true;
    }
    p.x = css_px_add(p.x, o.by.x);
    p.y = css_px_add(p.y, o.by.y);
    flow_placement_origin_record(el, p, o.stacked ? o.from : NULL);
    a->origin = p;
    return true;
}

FlowPoint flow_border_box_origin(lxb_dom_element_t *el)
{
    FlowPoint p;

    LAYOUT_READ(flow_border_box_origin_ask(el, &p));
    return p;
}

/* CSS 2 §8.1 "Box dimensions"' padding box origin: the border box origin moved inward by the leading border on
   each axis, derived from `flow_border_box_origin` so an unplaceable box crashes there first. */
bool flow_table_box_origin_ask(lxb_dom_element_t *table, FlowPoint *out)
{
    FlowPoint p;
    CssPx top;

    DCHECK(!table_wrapper_owns_property("border-top-width") && !table_wrapper_owns_property("padding-top") &&
               !table_wrapper_owns_property("padding-left") && table_wrapper_owns_property("margin-top"),
           "CSS 2.1 §17.4 Tables in the visual formatting model's declaration split is what puts the table "
           "box's border edge on the table wrapper box's content edge: the wrapper takes the table "
           "element's `margin-*` and the INITIAL value of its border and padding, and the table box takes the "
           "border and padding and the initial `margin-*`. This arithmetic reads the table element's own border "
           "and padding as the TABLE BOX's and adds nothing for the wrapper — so if that list has moved, the "
           "two boxes no longer coincide and every box below is offset by a border nobody accounted for");
    /* §17.4's wrapper is what §9.4.1 stacks, so the table element's origin is an ordinary recursion, and the
       table box sits below the wrapper's top captions on the wrapper's own stack. */
    if (!flow_border_box_origin_ask(table, &p) || !block_flow_table_box_top_ask(table, &top)) return false;
    p.y = css_px_add(p.y, top);
    *out = p;
    return true;
}

FlowPoint flow_table_box_origin(lxb_dom_element_t *table)
{
    FlowPoint p;

    LAYOUT_READ(flow_table_box_origin_ask(table, &p));
    return p;
}

FlowPoint flow_padding_box_origin(lxb_dom_element_t *el)
{
    FlowPoint p;

    LAYOUT_READ(flow_padding_box_origin_ask(el, &p));
    return p;
}
