/* CSS 2.1 §10 — the used value of a box-model length. See used_value.h for the contract, for why the BOX TYPE
   is the first question, and for what the root element's `width: auto` is blocked on. */
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>

#include <lexbor/dom/dom.h>

#include "check.h"
#include "core/css/container_selector.h"
#include "core/css/css_aspect_ratio.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_length.h"
#include "core/css/css_logical.h"
#include "core/css/css_property_applies.h"
#include "core/css/css_style_declaration.h"
#include "core/dom/document.h"
#include "core/dom/flat_tree.h"
#include "core/frame/display.h"
#include "core/frame/viewport.h"
#include "core/layout/block_flow.h"
#include "core/layout/box_subject.h"
#include "core/layout/box_tree.h"
#include "core/layout/containment.h"
#include "core/css/css_transform.h"
#include "core/layout/flex_cross_size.h"
#include "core/layout/flex_item.h"
#include "core/layout/flex_line.h"
#include "core/layout/grid_track.h"
#include "core/layout/flex_position.h"
#include "core/layout/flow_placement.h"
#include "core/layout/flow_position.h"
#include "core/layout/intrinsic_size.h"
#include "core/layout/item_edges.h"
#include "core/layout/layout_job.h"
#include "core/layout/line_box.h"
#include "core/layout/replaced_element.h"
#include "core/layout/table_border_collapse.h"
#include "core/layout/table_box.h"
#include "core/layout/table_column_width.h"
#include "core/layout/table_grid.h"
#include "core/layout/table_height.h"
#include "core/layout/table_width.h"
#include "core/layout/table_wrapper.h"
#include "core/timing/thread_work.h"
#include "core/layout/scroll_container.h"
#include "core/layout/scrolling_area.h"
#include "core/layout/used_value.h"

/* CSS 2.1 §10.3's OWN LIST OF BOX TYPES, which is the list of algorithms `width` has. The names are the
   spec's, and there is one member per section because the sections DISAGREE at exactly the arms this component
   computes. §10.3.5 and §10.3.7 used to be one member here on the ground that a non-auto size and a non-auto
   margin read the same in both; that is true and it was still the wrong shape, because a computed `auto`
   MARGIN does not — §10.3.5 and §10.3.9 both say outright that its used value is 0, while §10.3.7 solves it
   from a constraint equation between `left` and `right`. One member for the two turned a rule this component
   can state into a crash it had no way to tell apart from one it cannot.
   AND THE LIST IS NOT §10's ALONE, WHICH IS WHY THE LAST ARM OF THE CLASSIFICATION CANNOT BE AN `else` THAT
   MEANS "BLOCK-LEVEL". A box type §10 never heard of that falls to §10.3.3's member does not crash — it runs
   the constraint equation and RETURNS A NUMBER, which is the one failure this file has no way to notice. The
   inline-level flex and grid containers arrived exactly that way: css-flexbox-1 §3 "Flex Containers: the flex
   and inline-flex display values" and css-grid-1 §5.1 "Establishing Grid Containers: the grid and inline-grid
   display values" each define their pair so that only the OUTER display type differs — "a flex container box
   that is block-level when placed in flow layout" against one "that is inline-level" — and matching neither
   `inline` nor `inline-block` is not the same fact as being block-level.
   THE PAIR IS SPLIT AND ONLY THE INLINE-LEVEL HALF IS A MEMBER, which is a derivation and not an oversight to
   be tidied away later. Both modules state the container's own size the same way — css-grid-1 §5.2 "Sizing
   Grid Containers" ("A grid container is sized using the rules of the formatting context in which it
   participates"), css-flexbox-1 §9.2 "Line Length Determination" ("Determine the main size of the flex
   container using the rules of the formatting context in which it participates") — and §5.2 then spells both
   halves out: a block-level one "is sized like a block box that establishes a formatting context, with an auto
   inline size CALCULATED AS FOR NON-REPLACED BLOCK BOXES", which IS §10.3.3 and is why `display: flex` and
   `display: grid` belong on `UV_BOX_BLOCK_FLOW` rather than on a member of their own; an inline-level one "is
   sized as an ATOMIC INLINE-LEVEL BOX (such as an inline-block)", which is §10.3.9's shape over intrinsic
   sizes §10 cannot measure. The block-level half's one genuine disagreement is its `auto` BLOCK size (§5.2:
   "in both inline and block formatting contexts, the grid container's auto block size is its max-content
   size"), and that arm already leaves through core/layout/block_flow.c's own crash naming the module. */
typedef enum {
    UV_BOX_INLINE = 0,       /* §10.3.1 / §10.6.1 — an inline box; `width` and `height` do not apply to it */
    UV_BOX_BLOCK_FLOW,       /* §10.3.3 / §10.6.3 — block-level, in normal flow: the constraint equation's box */
    UV_BOX_FLOAT,            /* §10.3.5 — floating: shrink-to-fit when auto, `auto` margins are 0 */
    UV_BOX_ABS,              /* §10.3.7 — absolutely positioned: the equation between `left`, `width`, `right` */
    UV_BOX_INLINE_BLOCK,     /* §10.3.9 — shrink-to-fit when auto, `auto` margins are 0 */
    UV_BOX_INLINE_FLEX_GRID, /* an INLINE-LEVEL flex or grid container: §10.3.9's shape (an atomic inline-level
                                box, so `auto` margins are 0 and an `auto` width shrink-to-fits) over the
                                intrinsic sizes its OWN module defines — css-flexbox-1 §9.9.1 "Flex Container
                                Intrinsic Main Sizes", css-grid-1 §5.2 "Sizing Grid Containers" — which are not
                                the ones §10.3.5's formula reads */
    UV_BOX_TABLE,            /* CSS 2.1 §17.5 — the table's own width and height algorithms, not §10's */
    UV_BOX_ITEM              /* a flex or grid item, whose used sizes come from its container:
                                css-flexbox-1 §9.7 "Resolving Flexible Lengths" or css-grid, not CSS 2.1 §10 */
} UvBox;

/* css-display §2.4's table display types, plus the two `<display-inside>`/`<display-legacy>` spellings that
   generate a table box. CSS 2.1 §17.5 owns every one of their sizes. */
static bool uv_display_is_table(CssDisplay d)
{
    static const CssKeyword TABLE[] = {
        CSS_KEYWORD_TABLE, CSS_KEYWORD_INLINE_TABLE, CSS_KEYWORD_TABLE_ROW_GROUP, CSS_KEYWORD_TABLE_HEADER_GROUP,
        CSS_KEYWORD_TABLE_FOOTER_GROUP, CSS_KEYWORD_TABLE_ROW, CSS_KEYWORD_TABLE_CELL, CSS_KEYWORD_TABLE_COLUMN_GROUP,
        CSS_KEYWORD_TABLE_COLUMN, CSS_KEYWORD_TABLE_CAPTION,
    };
    unsigned i;

    for (i = 0; i < sizeof(TABLE) / sizeof(TABLE[0]); i++)
        if (css_display_spells(d, TABLE[i])) return true;
    return false;
}

/* THE FOUR VALUES css-flexbox-1 §3 AND css-grid-1 §5.1 ADD TO `display`, which is the question asked of a
   PARENT to decide whether this box is an ITEM and of the box ITSELF to decide whether it is a CONTAINER. */
static bool uv_display_is_flex_or_grid(CssDisplay d)
{
    return css_display_spells(d, CSS_KEYWORD_FLEX) || css_display_spells(d, CSS_KEYWORD_INLINE_FLEX) ||
           css_display_spells(d, CSS_KEYWORD_GRID) || css_display_spells(d, CSS_KEYWORD_INLINE_GRID);
}

/* The box type, in the order the questions have to be asked; each answered test makes the later ones
   inapplicable:
     - there is a box at all. css-display-3 §2.7 "Automatic Box Type Transformations" says blockification "has
       no effect on display types that generate no box at all, such as none or contents", so `none` and
       `contents` survive every transformation below and are refused before any other fact (a `position:
       absolute` or an item parent) can classify a box that does not exist;
     - a box CSS 2.1 §17.5 sizes, which is nine of §17.2's ten box types: §17.4 puts the caption in the table
       wrapper box, where it is "rendered as normal block boxes", so it is §10.3.3's;
     - out of flow (css-position-3 §2), which precedes the item test because an absolutely positioned child of a
       flex container is not a flex item (css-flexbox-1 §4.1);
     - an item, which precedes the float test because `float` does not apply to one (css-flexbox-1 §3);
     - and then the pair. §2.7 has blockified it for a float, an absolutely positioned box and an item, so what
       is left is in normal flow, and CSS 2.1 §10.3 selects its section by the outer display type, the inner one
       deciding only whether an inline-level box is atomic. The tail is closed by crashes rather than an `else`:
       a box nothing here sizes aborts naming the module that does, never reaching §10.3.3's equation. */
static UvBox uv_box_kind(lxb_dom_element_t *el)
{
    CssDisplay display = css_computed_display(el);
    CssDisplay parent_display;
    char dbuf[64];
    /* The release continuation of every `DFAIL` below: the classification the crashes replace, so release
       geometry does not change under an arm no dev build reaches. */
    UvBox kind = UV_BOX_BLOCK_FLOW;

    if (display.kind == CSS_DISPLAY_BOX) {
        DFAILF("CSS 2.1 §10 was asked which of its `width` algorithms sizes an element whose computed `display` "
               "is `%s`, and css-display-3 §2.5 \"Box Generation: the none and contents keywords\" says "
               "\"Elements with either of these values do not have inner or outer display types, because they "
               "don't generate any boxes at all\". The defect is at the caller, which must first establish "
               "CSSOM §9 \"Resolved Values\"' box conjunct: core/css/css_computed_value.c's "
               "`resolved_display_generates_a_box` guards §9's arm and core/dom/element_view.h's "
               "`element_view_has_box` guards CSSOM View's. A layout walk over children wants neither: §2.5 "
               "makes a `contents` element's children the boxes in its place, a box-tree splice",
               css_display_name(display, dbuf, sizeof dbuf));
        return kind;
    }
    if (uv_display_is_table(display) && table_box_kind(display) != TABLE_BOX_CAPTION) {
        return UV_BOX_TABLE;
    }
    if (css_computed_keyword_is(el, "position", CSS_KEYWORD_ABSOLUTE) ||
        css_computed_keyword_is(el, "position", CSS_KEYWORD_FIXED)) {
        return UV_BOX_ABS;
    }
    if (css_box_parent_display(lxb_dom_interface_node(el), &parent_display) &&
        uv_display_is_flex_or_grid(parent_display))
        return UV_BOX_ITEM;
    if (block_flow_is_floated(el)) return UV_BOX_FLOAT;
    if (display.kind == CSS_DISPLAY_INTERNAL && display.keyword == CSS_KEYWORD_TABLE_CAPTION)
        return UV_BOX_BLOCK_FLOW;
    if ((display.kind == CSS_DISPLAY_PAIR && display.inner == CSS_KEYWORD_RUBY) ||
        display.kind == CSS_DISPLAY_INTERNAL) {
        /* §17.2's other internal types left through `UV_BOX_TABLE`, so an internal box here is a ruby one. */
        DCHECKF(display.kind == CSS_DISPLAY_PAIR || !uv_display_is_table(display),
                "computed `display: %s` is a layout-internal box that is neither a table nor a ruby one",
                css_display_name(display, dbuf, sizeof dbuf));
        DFAILF("this element's computed `display` is `%s`, a ruby box: CSS Ruby Annotation Layout Module Level 1 "
               "sizes it and CSS 2.1 §10 has no algorithm for it. css-display-3 §2.2 \"Inner Display Layout "
               "Models: the flow, flow-root, table, flex, grid, and ruby keywords\" defaults a bare `ruby` to an "
               "inline outer type, so it is inline-level. What to build, in order: css-ruby-1 §2.2 \"Anonymous "
               "Ruby Box Generation\" (the box tree, written against core/layout/table_box.h's CSS 2.1 §17.2.1), "
               "§2.3 \"Annotation Pairing\", and §3.1.1 \"Inline-axis Interlinear Layout\" for the sizing. "
               "css-ruby-1 §3.3 \"Styling Ruby Boxes\" then splits the five: \"Ruby bases and ruby containers are "
               "treated as inline boxes\" (CSS 2.1 §10.3.1), while base and annotation containers take fewer "
               "properties still. The UA stylesheet's `ruby` and `ruby-text` rows, omitted with a reason in "
               "core/css/css_style_declaration.c, belong with that module",
               css_display_name(display, dbuf, sizeof dbuf));
        return kind;
    }
    DCHECKF(display.kind == CSS_DISPLAY_PAIR, "computed `display: %s` is of a kind css_display.h does not declare",
            css_display_name(display, dbuf, sizeof dbuf));
    switch (display.outer) {
    /* css-display-3 §2.1: "The element generates a box that is block-level when placed in flow layout" — a block
       container for `flow`, `flow-root` and a list item, and for `flex` and `grid` a container css-grid-1 §5.2
       "Sizing Grid Containers" sizes "like a block box that establishes a formatting context, with an auto inline
       size calculated as for non-replaced block boxes", which is §10.3.3. */
    case CSS_KEYWORD_BLOCK:
        return UV_BOX_BLOCK_FLOW;
    case CSS_KEYWORD_INLINE:
        switch (display.inner) {
        case CSS_KEYWORD_FLOW:      return UV_BOX_INLINE;
        case CSS_KEYWORD_FLOW_ROOT: return UV_BOX_INLINE_BLOCK;
        /* §5.2: an inline-level container "is sized as an atomic inline-level box (such as an inline-block)". */
        case CSS_KEYWORD_FLEX:
        case CSS_KEYWORD_GRID:      return UV_BOX_INLINE_FLEX_GRID;
        default:
            DFAILF("computed `display: %s` is an inline-level pair whose inner type no arm takes; `table` and "
                   "`ruby` left above", css_display_name(display, dbuf, sizeof dbuf));
            return kind;
        }
    case CSS_KEYWORD_RUN_IN:
        DFAILF("this element's computed `display` is `%s`, and css-display-3 §2.1 \"Outer Display Roles for Flow "
               "Layout: the block, inline, and run-in keywords\" makes it \"a type of inline-level box with "
               "special behavior that attempts to merge it into a subsequent block container\". What to build is "
               "a box-tree step, not a section of §10: css-display-3 §5 \"Run-In Layout\" inserts the run-in as "
               "inline-level content of the following block, so this element has no box of its own for §10 to "
               "size. It is one construction with core/layout/block_flow.c's `contents` flattening. A "
               "blockified run-in computes to `block` and never reaches here",
               css_display_name(display, dbuf, sizeof dbuf));
        return kind;
    default:
        DFAILF("computed `display: %s` has an outer type that is no `<display-outside>`",
               css_display_name(display, dbuf, sizeof dbuf));
        return kind;
    }
}

/* WHETHER THIS BOX'S HORIZONTAL MARGINS ARE STATED OVER ITS USED `width` — one question, asked of the box type
 * and answered in one place, because three sites used to ask it and one of them asked a DIFFERENT one.
 * CSS 2.2 §10.3 "Calculating widths and margins" splits its ten sections into two kinds, and the split is not
 * about the width at all — it is about whether the section SOLVES AN EQUATION containing it:
 *   · §10.3.1 "Inline, non-replaced elements" states both facts in two sentences and neither is an equation —
 *     "The 'width' property does not apply. A computed value of 'auto' for 'margin-left' or 'margin-right'
 *     becomes a used value of '0'." §10.3.5 "Floating, non-replaced elements" opens with the same rule ("If
 *     'margin-left', or 'margin-right' are computed as 'auto', their used value is '0'") and §10.3.9
 *     "'Inline-block', non-replaced elements in normal flow" closes with it. A non-`auto` margin on any of the
 *     three is its computed value, because none of them has an equation to be over-constrained BY. AN
 *     INLINE-LEVEL FLEX OR GRID CONTAINER IS ON THIS SIDE TOO, by the delegation its own module makes rather
 *     than by resemblance: css-grid-1 §5.2 "Sizing Grid Containers" says it "is sized as an ATOMIC
 *     INLINE-LEVEL BOX (such as an inline-block)" and css-flexbox-1 §9.2 "Line Length Determination" sends it
 *     to "the rules of the formatting context in which it participates", which for CSS 2.2 §9.2.2's atomic
 *     inline-level box is §10.3.9 — the section above, whose margin sentence is therefore this box's too. Note
 *     what that delegation does NOT carry: §10.3.9's shrink-to-fit reads §10.3.5's two intrinsic terms, and
 *     THOSE are the module's own (css-flexbox-1 §9.9.1, §5.2's track sums), which is why the width crashes in
 *     `uv_pass_size` while the margin answers here.
 *   · §10.3.3 "Block-level, non-replaced elements in normal flow" and §10.3.7 "Absolutely positioned,
 *     non-replaced elements" each state a CONSTRAINT among the used values with 'width' as a term, so every
 *     one of their margin rules — §10.3.3's rules 2, 4, 5 and 6 and its over-constrained case, §10.3.7's
 *     equal-margins and solve-for-that-value rules — reads it. So do the two box types §10 does not own,
 *     over a width their own algorithm produces (CSS 2.2 §17.5.2 "Table width algorithms: the 'table-layout'
 *     property"; css-flexbox-1 §9.5 "Main-Axis Alignment" over the container's free space).
 * THE REPLACED PAIRS FALL ON THE SAME SIDES AS THEIR NON-REPLACED TWINS, which is why this asks the box type
 * and not `replaced_element_of`: §10.3.2, §10.3.6 and §10.3.10 repeat the 0-outright sentence (§10.3.10
 * "Exactly as inline replaced elements"), while §10.3.4 sends a block-level replaced box to "the rules for
 * non-replaced block-level elements … to determine the margins" and §10.3.8 keeps §10.3.7's equation.
 * IT IS A `false` HERE THAT MAKES §10.3.1's FIRST SENTENCE TRUE. An inline non-replaced box HAS no used width
 * — asking for one runs §10.3.3's constraint equation on a box whose section says the property does not apply,
 * which is a question with no answer rather than an answer this engine has not built. For a float and an
 * inline-block it also declines to run §10.3.5's shrink-to-fit, an intrinsic measurement over the box's whole
 * content, to produce a number the margin rules never look at. */
static bool uv_margin_reads_width(UvBox box)
{
    return box != UV_BOX_INLINE && box != UV_BOX_FLOAT && box != UV_BOX_INLINE_BLOCK &&
           box != UV_BOX_INLINE_FLEX_GRID && box != UV_BOX_ITEM;
}

/* TWO QUESTIONS OVER ONE FACT, AND `UV_BOX_ITEM` IS THE BOX WHERE THEY COME APART — which is why this is a
   second predicate over the same `box` rather than a second list. They are:
     (1) does resolving this margin need a used WIDTH?           `uv_margin_reads_width`
     (2) does this box's section state a horizontal `auto` margin as a FLAT 0?   this one
   For §10.3.1's inline box, §10.3.5's float and inline-block and §10.3.9's inline-level flex or grid
   container the answers coincide — no equation to read a width from IS a section that states the margin
   outright — and one predicate answered both for as long as those four were the whole population.
   A FLEX ITEM ANSWERS `no` TO BOTH, and no single bit can say that. css-flexbox-1 §9.5 "Main-Axis
   Alignment" does not state a flat 0: "If the remaining free space is positive and at least one main-axis
   margin on this line is auto, distribute the free space equally among these margins" — so (2) is `false`
   and the §9.5 crash below must stay reachable. And it needs no width: a non-`auto` margin is its declared
   length, and a percentage one already resolves against `used_value_containing_block_width` rather than
   against the pass's `size_len` — so (1) is `false` too.
   WHAT THE ONE BIT COST WAS NOT A WRONG ANSWER BUT A CRASH, and not this engine's kind: with `UV_BOX_ITEM`
   absent from (1), a flex item's margin resolved a width, `uv_flex_item_main_size` asked
   `flex_line_used_main_size`, `fl_collect` reached `fl_fill` and `fl_main_margins` asked for the same margin
   again — an eight-frame cycle with no assert anywhere on it, SIGSEGV rather than `@WHY`. MEASURED at
   `112d7c03`: 1708 frames over 239 turns on a two-item witness declaring NO margins at all (the width is
   resolved unconditionally, so a `0` margin cycles exactly as an `auto` one does), and 1709 frames over 238
   turns on `helixapp.com`, a real site. Deterministic, 5 of 5 runs across two artifacts.
   ADDING `UV_BOX_ITEM` TO (1) ALONE WOULD HAVE BEEN WRONG, WHICH IS WHY (2) EXISTS: the early return below
   is spelled over (1)'s negation, so a one-line widening would have routed a flex item's `auto` margin to
   §10.3.1/§10.3.5/§10.3.9's flat 0 — a plausible datum from three sections that do not govern that box —
   and SILENTLY DELETED the §9.5 crash that names what to build. */
static bool uv_margin_is_flat_zero(UvBox box)
{
    return box == UV_BOX_INLINE || box == UV_BOX_FLOAT || box == UV_BOX_INLINE_BLOCK ||
           box == UV_BOX_INLINE_FLEX_GRID;
}

/* `auto` is the answer three of §10.3's rules and two of §10.6's branch on, and it is also what CSS 2.1
   §10.4/§10.7 SUBSTITUTE AWAY — so the question is asked of the length a pass is RUNNING WITH and never of the
   property, which is why it takes a `CssLength` and not a name. */
static bool uv_len_is_auto(CssLength len)
{
    return css_length_is_keyword(len, CSS_KEYWORD_AUTO);
}

/* css-sizing-3 §3.2's `min-content`, `max-content` or `fit-content` (core/layout/intrinsic_size.h). */
static bool uv_len_is_intrinsic_keyword(CssLength len)
{
    return len.kind == CSS_LENGTH_KEYWORD && intrinsic_size_keyword(len.keyword);
}

/* A LENGTH THAT IS A `CssPx` — CSS 2.1 §10.4's "using the computed value of 'max-width' as the computed value
   for 'width'", which is a substitution into the very parameter §10.3's rules are run with. It is the ONE
   place a used value re-enters the pipeline as a computed one, and it carries the `CssPx` whole rather than
   its number: the substituted limit is a joint function of every environment fact that decided the clamp
   BOUND, not only of the fact the winning operand happened to carry (css_length.h). */
static CssLength uv_len_px(CssPx px)
{
    CssLength len = { CSS_LENGTH_ABSOLUTE, css_px(0.0), 0.0, CSS_KEYWORD_INVALID };

    len.px = px;
    return len;
}

/* ---- CSS 2.1 §8.1's FOUR SIDES, AND WHICH OF THEM A BOX ACTUALLY HAS ---------------------------------------
   CSS 2.1 §8.1 "Box dimensions" nests four boxes inside one another and names the perimeters between them —
   "The perimeter of each of the four areas (content, padding, border, and margin) is called an "edge", so each
   box has four edges" — so the distance between a box's BORDER edge and its CONTENT edge on one side is that
   side's border width plus that side's padding. EVERY conversion in this file is stated over that pair, which
   is why it is computed in ONE place: two spellings of one four-term sum are two places for the terms to come
   to disagree, and the disagreement is invisible because both answers are a real width of a real box.
 *
 * THE PAIR IS NOT ALWAYS THE CASCADE'S, AND THAT IS THIS COMPONENT'S QUESTION RATHER THAN §17's. What stood
 * here read `padding-*` and `border-*-width` off the computed style unconditionally, and CSS 2.1 §17 Tables
 * denies one or both of them to FIVE of §17.2 The CSS table model's ten box types — for two of which the
 * answer differs BETWEEN THE TWO BORDER MODELS. A read that cannot ask has no way to be right: `uv_edge_px`
 * ADDS the terms to a used size and `uv_content_size` SUBTRACTS them from it, so a term the box does not have
 * corrupts the derived rectangle in one direction or the other whatever `box-sizing` says, and the number
 * leaves through CSSOM VIEW as a rectangle no reader can tell from a measured one.
 *
 * THE FIVE, WITH THE SENTENCE THAT DECIDES EACH:
 *   - A ROW, ROW GROUP, COLUMN or COLUMN GROUP box has NEITHER TERM, in BOTH models. The padding is CSS 2.1
 *     §8.4 "Padding properties: 'padding-top', 'padding-right', 'padding-bottom', 'padding-left', and
 *     'padding'"' own Applies-to line — "all elements except table-row-group, table-header-group,
 *     table-footer-group, table-row, table-column-group and table-column" — which core/css/css_property_applies.h
 *     owns and which is ASKED below rather than restated, so the day the two classifications disagree is a day
 *     this file stops. §17.5 Visual layout of table contents' opening says the same in its own words,
 *     "Internal table elements generate rectangular boxes with content and borders. Cells have padding as
 *     well." The border is TWO sentences, one per model, and they arrive at the same zero by different routes:
 *     §17.6.1 The separated borders model refuses the declaration outright ("Rows, columns, row groups, and
 *     column groups cannot have borders (i.e., user agents must ignore the border properties for those
 *     elements)"), while §17.6.2 The collapsing border model ADMITS it as an input to §17.6.2.1 Border
 *     conflict resolution and then puts the box's own edges ON the resolved line — §17.5's last normative
 *     paragraph, "The edges of the rows, columns, row groups and column groups in the collapsing borders model
 *     coincide with the hypothetical grid lines on which the borders of the cells are centered" — so the
 *     resolved width is already inside the cells' boxes and the row has no border AREA of its own. Adding the
 *     declared value INVENTS it under §17.6.1 and DOUBLE-COUNTS it under §17.6.2.
 *   - A TABLE box under §17.6.2 has NO PADDING and a border that is not its own declared width. Both are that
 *     section's own sentences: "Also, in this model, a table does not have padding (but does have margins)",
 *     and "The left border width of the table is half of the first cell's collapsed left border, and the right
 *     border width of the table is half of the last cell's collapsed right border" with "The top border width
 *     of the table is equal to half of the maximum collapsed top border" for the other axis.
 *     core/layout/table_border_collapse.h answers all four whole, and it is the SAME entry
 *     core/layout/table_width.c already converts a declared border-box width through — so the two files now
 *     add and subtract one number instead of two that differed by the declared padding plus the difference
 *     between a declared border and half a resolved one.
 *   - A CELL under §17.6.2 keeps its padding (§17.5's "Cells have padding as well" is not about the model) and
 *     loses the same half: §17.6.2 centres each border on the grid line between two cells, so a cell carries
 *     half of the resolved border at each INTERIOR line and none at all at the table's perimeter, where the
 *     table box above carries it. That is `table_collapsed_cell_edges`, which is where the two halves are
 *     stated once and therefore cannot fail to meet at the line.
 * A CAPTION IS NOT ONE OF THE FIVE and takes the declared arm like any other block box: §17.4 Tables in the
 * visual formatting model renders it "as normal block boxes inside the table wrapper box", §8.4's Applies-to
 * line does not exclude it, and neither border model says anything about it.
 *
 * THE COLLAPSING ARMS ARE ROUTES AND NOT ARITHMETIC, which is what keeps this from being a second reading of
 * §17.6.2 beside core/layout/table_border_collapse.c's. Nothing here halves anything or resolves any conflict;
 * it asks WHICH sentence covers this box and reads the answer. */
typedef enum {
    /* Every box outside §17's exceptions, and a TABLE or CELL box under §17.6.1 — the computed `padding-*` and
       `border-*-width`, which is what CSS 2.1 §8.4 and css-backgrounds-3 §3.3 give the box. */
    UV_EDGES_DECLARED = 0,
    /* §17.5's row, row group, column and column group boxes, in BOTH border models — neither term. */
    UV_EDGES_INTERNAL_NONE,
    /* A TABLE box under §17.6.2 — no padding, and §17.6.2's own four halves for the border. */
    UV_EDGES_COLLAPSED_TABLE,
    /* A CELL box under §17.6.2 — the declared padding, and §17.6.2's half at each interior grid line. */
    UV_EDGES_COLLAPSED_CELL
} UvEdgeModel;

/* WHICH OF THE FOUR SENTENCES ABOVE COVERS `el`, from the ONE fact that decides it: the computed `display`
   §17.2 classifies (core/layout/table_box.h), and for the two kinds whose answer is model-dependent, §17.6's
   `border-collapse` read off the TABLE (core/layout/table_border_collapse.h owns that read, including that the
   property is asked of the table and never of a cell).
   EVERY ENUMERATOR IS LISTED AND THERE IS NO `default`, so a box type added to §17.2's ten fails to compile
   here rather than falling silently into the declared arm — which is the arm that is wrong for five of them. */
static UvEdgeModel uv_edge_model(lxb_dom_element_t *el)
{
    TableBoxKind kind = table_box_kind(css_computed_display(el));
    UvEdgeModel model = UV_EDGES_DECLARED;

    switch (kind) {
    case TABLE_BOX_ROW:
    case TABLE_BOX_ROW_GROUP:
    case TABLE_BOX_HEADER_GROUP:
    case TABLE_BOX_FOOTER_GROUP:
    case TABLE_BOX_COLUMN:
    case TABLE_BOX_COLUMN_GROUP:
        model = UV_EDGES_INTERNAL_NONE;
        break;
    case TABLE_BOX_TABLE:
    case TABLE_BOX_INLINE_TABLE:
        if (table_border_collapse_selected(table_ref_of_element(el))) model = UV_EDGES_COLLAPSED_TABLE;
        break;
    case TABLE_BOX_CELL:
        if (table_border_collapse_selected(table_box_table_of(el))) model = UV_EDGES_COLLAPSED_CELL;
        break;
    case TABLE_BOX_CAPTION:
    case TABLE_BOX_NOT_A_TABLE_BOX:
        break;
    }
    return model;
}

static bool uv_edge_model_is_collapsed(UvEdgeModel model)
{
    return model == UV_EDGES_COLLAPSED_TABLE || model == UV_EDGES_COLLAPSED_CELL;
}

/* §17.6.2's FOUR WIDTHS for whichever of its two boxes this is, asked ONCE per surround rather than once per
   side: both entries gather the table's boxes and build its grid per call (core/layout/table_border_collapse.h
   names that cost), so a per-side ask would do it twice for one axis and four times for a box. */
static TableCollapsedEdges uv_collapsed_edges(lxb_dom_element_t *el, UvEdgeModel model)
{
    DCHECK(model == UV_EDGES_COLLAPSED_TABLE || model == UV_EDGES_COLLAPSED_CELL,
           "CSS 2.1 §17.6.2 The collapsing border model's border widths were asked for of a box this file "
           "classified as being in neither of that section's two arms — the routing above answers four cases "
           "and only these two have a collapsed border width to read");
    if (model == UV_EDGES_COLLAPSED_TABLE) return table_collapsed_table_edges(table_ref_of_element(el));
    return table_collapsed_cell_edges(el);
}

/* THE TWO TERMS ON ONE SIDE. `side` indexes the four in the order every four-side rule in CSS states them —
   top, right, bottom, left — which is also `TableCollapsedEdges`' own field order, so the two cannot come
   apart by a rotation. */
typedef struct {
    CssPx padding;
    CssPx border;
} UvSide;

static CssPx uv_collapsed_side(const TableCollapsedEdges *e, int side)
{
    switch (side) {
    case 0: return e->top;
    case 1: return e->right;
    case 2: return e->bottom;
    default: return e->left;
    }
}

static UvSide uv_side(lxb_dom_element_t *el, UvEdgeModel model, const TableCollapsedEdges *collapsed, int side)
{
    static const char *const PADDINGS[4] = {
        "padding-top", "padding-right", "padding-bottom", "padding-left",
    };
    static const char *const BORDERS[4] = {
        "border-top-width", "border-right-width", "border-bottom-width", "border-left-width",
    };
    UvSide s = { css_px(0.0), css_px(0.0) };

    DCHECK(side >= 0 && side < 4, "a box side outside CSS 2.1 §8.1 \"Box dimensions\"' four");
    if (model == UV_EDGES_INTERNAL_NONE) {
        /* §8.4's Applies-to line is ASKED of the component that owns it rather than restated, so the two
           classifications cannot come apart silently: `css_property_applies` decides §8.4's exclusion list from
           the computed `display`, and `uv_edge_model` above decides §17.2's box kind from the same value. A
           disagreement means one of them read a `display` the other did not. */
        DCHECK(!css_property_applies(el, PADDINGS[side]),
               "CSS 2.1 §8.4 \"Padding properties: 'padding-top', 'padding-right', 'padding-bottom', "
               "'padding-left', and 'padding'\"' Applies-to line — \"all elements except table-row-group, "
               "table-header-group, table-footer-group, table-row, table-column-group and table-column\" — now "
               "COVERS a box CSS 2.1 §17.2 The CSS table model classifies as a row, a row group, a column or a "
               "column group, so this file is dropping a padding the cascade gives the box and every rectangle "
               "derived from its edges is short by it");
        return s;
    }
    if (uv_edge_model_is_collapsed(model)) {
        s.border = uv_collapsed_side(collapsed, side);
    } else {
        CssLength len = css_computed_length(el, BORDERS[side]);

        DCHECK(len.kind == CSS_LENGTH_ABSOLUTE,
               "a `border-*-width` computed to something that is not an absolute length. css-backgrounds-3 "
               "§3.3 \"Line Thickness: the border-width properties\"' `Computed value:` line is `absolute "
               "length, snapped as a border width` and every arm of that derivation produces one — 0 for a "
               "`none`/`hidden` style, 1/3/5px for the three keywords, the absolutized length otherwise — so a "
               "percentage or a keyword here is a rule that did not run");
        s.border = len.px;
    }
    /* §17.6.2's "a table does not have padding (but does have margins)" is the ONE arm with a border and no
       padding; a CELL under the same model keeps §17.5's "Cells have padding as well". */
    if (model != UV_EDGES_COLLAPSED_TABLE) s.padding = used_value_px(el, PADDINGS[side]);
    return s;
}

/* THE FOUR TERMS OF css-sizing-3 §3.3's CONVERSION BETWEEN THE TWO BOXES, on one axis. css-sizing-3 §3.3
   converts a border box into a content box by subtracting "the border and padding in the corresponding axis",
   and every arm below needs that sum or half of it — the `border-box` size ADDS it, the padding edge subtracts
   it and adds the paddings back. It is the two SIDES above summed, so which terms a box has is decided in the
   one place that decides it and never here. */
typedef struct {
    CssPx padding;   /* padding-left + padding-right, or padding-top + padding-bottom */
    CssPx border;    /* border-left-width + border-right-width, or the top/bottom pair */
} UvSurround;

static UvSurround uv_surround(lxb_dom_element_t *el, bool vertical)
{
    TableCollapsedEdges collapsed = { { 0.0, CSS_ENV_NONE, NULL }, { 0.0, CSS_ENV_NONE, NULL },
                                      { 0.0, CSS_ENV_NONE, NULL }, { 0.0, CSS_ENV_NONE, NULL } };
    UvEdgeModel model = uv_edge_model(el);
    UvSide before, after;
    UvSurround s;

    if (uv_edge_model_is_collapsed(model)) collapsed = uv_collapsed_edges(el, model);
    before = uv_side(el, model, &collapsed, vertical ? 0 : 3);
    after  = uv_side(el, model, &collapsed, vertical ? 2 : 1);
    s.padding = css_px_add(before.padding, after.padding);
    s.border  = css_px_add(before.border, after.border);
    DCHECK(s.padding.px >= 0.0 && s.border.px >= 0.0,
           "css-sizing-3 §3.3's conversion between the content box and the border box was handed a NEGATIVE "
           "surround. CSS 2.1 §8.4 states outright that \"Unlike margin properties, values for padding values "
           "cannot be negative\" and css-backgrounds-3 §3.3's <line-width> is a non-negative <length>, so lexbor drops "
           "either declaration — a negative here is a used value this component derived rather than one an "
           "author wrote, and every box it is a term of would be smaller than the box it contains");
    return s;
}

/* THE SAME PAIR ON THE AXIS'S LEADING SIDE — the LEFT one for `vertical` false and the TOP one for true, which
   is the side CSS 2.1 §10.1's second case and §9.4.1's placement both measure from ("the content edge of the
   nearest block container ancestor box"). It is an ENTRY rather than two reads at the caller for the reason
   the extents above are: which terms the box has is §17's question, and a caller holding the two property
   names cannot answer it — core/layout/flow_position.c read them directly and placed every row of a collapsed
   table by the table's DECLARED border and padding, neither of which §17.6.2 gives it. */
static UvSide uv_leading_side(lxb_dom_element_t *el, bool vertical)
{
    TableCollapsedEdges collapsed = { { 0.0, CSS_ENV_NONE, NULL }, { 0.0, CSS_ENV_NONE, NULL },
                                      { 0.0, CSS_ENV_NONE, NULL }, { 0.0, CSS_ENV_NONE, NULL } };
    UvEdgeModel model = uv_edge_model(el);

    if (uv_edge_model_is_collapsed(model)) collapsed = uv_collapsed_edges(el, model);
    return uv_side(el, model, &collapsed, vertical ? 0 : 3);
}

/* §5's SUM, as one function rather than as the expression `s.padding + s.border` written twice. That is not
   tidiness: one direction of the conversion ADDS this sum and the other SUBTRACTS it, and IEEE addition is not
   associative, so two spellings of the same sum can differ by an ulp and leave a content box a few times 10^-17
   below zero — a real disagreement and a rounding artifact then look identical, and the assert that is supposed
   to catch the first would be tripped by the second. Subtracting the very number that was added cancels
   exactly, which is what makes that assert mean what it says. */
static CssPx uv_surround_total(UvSurround s)
{
    return css_px_add(s.padding, s.border);
}

/* css-sizing-3 §3.3's `box-sizing`, asked as the ONE question both directions of its conversion turn on. The
   grammar is `content-box | border-box` and lexbor validates the declaration against it, so a third value is a
   cascade layer that answered without one — asserted HERE, at the classification, rather than by whichever arm
   a not-content-box value happened to fall into. */
static bool uv_is_border_box(lxb_dom_element_t *el)
{
    return css_computed_keyword_is(el, "box-sizing", CSS_KEYWORD_BORDER_BOX);
}

/* css-sizing-3 §3.3 "Box Edges for Sizing: the box-sizing property", and the one sentence in it that decides
   what this function returns: "Used values of the sizing properties, as exposed for instance through
   getComputedStyle(), also refer to the border box."
 * THE SECTION IS §3.3 AND NOT §5, AND THE STANDARD IS WRITTEN LEVELLED, because both halves of the old spelling
 * were unresolvable: css-sizing-3 §5 is "Intrinsic Size Determination", which decides nothing about box-sizing,
 * and an unlevelled `css-sizing` names no document, so every bare § in this comment fell to whatever this file
 * cites most and was read against CSS 2.1's numbering instead.
 * SO THE ANSWER IS THE BORDER BOX'S SIZE, NOT THE CONTENT BOX'S. What stood here said the opposite — that
 * "CSS 2.1 §10.2 and CSSOM §9 both mean the CONTENT width", so the used value was the declared one minus the
 * paddings and the border widths — and it crashed rather than computing that. Both halves were wrong. The
 * subtraction css-sizing-3 §3.3 describes ("the content box width and height are calculated by subtracting the
 * border and padding in the corresponding axis from the specified <length-percentage>, and flooring the result
 * at zero") produces the CONTENT box, which is
 * the number CSS 2.1 §10.3.3's equation and CSSOM VIEW's padding edge want; the number CSSOM §9 exposes is the
 * border box, which is why `getComputedStyle(el).width` is `100px` and not `80px` for a `box-sizing:
 * border-box; width: 100px; padding: 10px` box in every user agent. A crash there took out most of the modern
 * web, which sets `box-sizing: border-box` on `*`.
 * IT IS STILL NOT THE DECLARED LENGTH VERBATIM, and the exception is the one css-sizing-3 §3.3 spells out with
 * its own example: the content box floors at zero, so when the paddings and borders alone exceed the declared
 * border-box size the border box GROWS to hold them — "the border-box size ends up at 120px, even though
 * width: 100px is specified for the border box". The used border-box size is therefore the LARGER of the two,
 * and computing it needs exactly the four terms §10.3.3 was waiting on, two of which are the border widths. */
static CssPx uv_border_box_size(lxb_dom_element_t *el, CssPx declared, bool vertical)
{
    UvSurround s = uv_surround(el, vertical);

    DCHECK(uv_is_border_box(el),
           "css-sizing-3 §3.3's border-box arm was reached for a box whose `box-sizing` is `content-box` — the "
           "declared length is then the CONTENT box's and this function would report it as the border box's");
    return css_px_max(declared, uv_surround_total(s));
}

/* THE CONTENT BOX'S EXTENT on one axis, which is css-sizing-3 §3.3's conversion run in the one direction two
   callers need it in: CSSOM VIEW §6's padding edge, and §10.1's containing block (the content EDGE of the
   nearest block container ancestor). Under `content-box` the used size already IS the content box; under
   `border-box` it is the border box, and §5 converts by "subtracting the border and padding widths of the
   respective sides".
   `s` IS THE CALLER'S OWN SURROUND, passed in rather than recomputed, so the sum subtracted here is byte-
   identical to the one the caller adds back — see the note on uv_surround_total for why that is the difference
   between an assert that means what it says and one a rounding artifact can trip. */
static CssPx uv_content_size(lxb_dom_element_t *el, bool vertical, UvSurround s)
{
    CssPx used = used_value_px(el, vertical ? "height" : "width");

    if (!uv_is_border_box(el)) return used;
    return css_px_sub(used, uv_surround_total(s));
}

/* CSS 2.1 §17.5.2 Table width algorithms: the 'table-layout' property, as the one thing §10 has to say about a
   TABLE box's width: nothing. §17.5.2's own second paragraph is the handover — "Note that this section
   OVERRIDES the rules that apply to calculating widths as described in section 10.3" — and its next sentence is
   the handback, "once the calculated value of 'width' for the table is found using the algorithms given below …
   then the other parts of section 10.3 do apply". So this is a ROUTE and not an algorithm: the width comes from
   core/layout/table_width.h and the two `auto` margins that centre a table are still §10.3.3's, over the slack
   this number leaves.
   THE GRID IS BUILT PER CALL AND NOT CACHED, for the reason core/layout/block_flow.h states of every layout in
   this directory: a layout is per-flow state, so a cached grid is shared state solver/dom_cow.h's delta does
   not swap and a stale one is another flow's document.
   THE RESULT IS CONVERTED BY css-sizing-3 §3.3 EXACTLY AS EVERY OTHER ARM'S IS. §17.5.2 answers CSS 2.1's own
   `width` — CSS 2.1 §17.6.1 The separated borders model's "distance from the left inner padding edge to the
   right inner padding edge", which is the CONTENT box — and §3.3 decides which box a used value is exposed in.
   §17.6.1's other sentence, that an HTML `<table>`'s declared width is its BORDER-edge distance, is applied
   where the declaration is READ (core/layout/table_width.c) and not here, because it is a rule about the
   author's input rather than about which box `getComputedStyle` reports. */
static CssPx uv_table_used_width(lxb_dom_element_t *el)
{
    TableGrid grid;
    TableUsedWidths widths;
    CssPx content;

    table_grid_build(table_ref_of_element(el), &grid);
    table_widths(table_ref_of_element(el), &grid, &widths);
    content = widths.content;
    table_widths_release(&widths);
    table_grid_release(&grid);
    if (uv_is_border_box(el)) return css_px_add(content, uv_surround_total(uv_surround(el, false)));
    return content;
}

/* WHICH of §17.2 The CSS table model's box types this element generates, as the ONE question every arm below
   that reaches `UV_BOX_TABLE` has to ask: `uv_display_is_table` covers all ten of them and each has its own
   owner. §17.5.2 is stated over exactly two ("the 'table' or 'inline-table' element"); a CELL's used width is
   the used width of the columns its rectangle covers, which is a DERIVATION over §17.5.2's answer rather than
   that answer; a CAPTION is not in the table box at all (§17.4 Tables in the visual formatting model puts it
   in the wrapper beside it); and the row, row-group and column boxes are §17.5's own rules. So the box type is
   read ONCE per arm, through this one entry, and the arm then ROUTES or CRASHES on the KIND rather than on a
   second read of `display`. A `uv_generates_table_box` predicate stood beside this and is deleted with it: it
   answered one of the five questions the kind answers, so an arm asking it still had to re-read `display` to
   tell a cell from a caption, and the two reads were free to see different values of one property. */
static TableBoxKind uv_table_box_kind(lxb_dom_element_t *el)
{
    return table_box_kind(css_computed_display(el));
}

/* CSS 2.1 §10.3.7's and §10.6.4's population, an absolutely positioned box. A table is one through its §17.4
   wrapper, which takes the table element's `position` ("the computed values of properties 'position', 'float',
   'margin-*', 'top', 'right', 'bottom', and 'left' on the table element are used on the table wrapper box"); its
   size stays §17.5's (`UV_BOX_TABLE`), and the solve takes that size as given. */
static bool uv_abs_positioned(lxb_dom_element_t *el, UvBox box)
{
    if (box == UV_BOX_ABS) return true;
    if (box != UV_BOX_TABLE || !table_box_kind_generates_table_box(uv_table_box_kind(el))) return false;
    return css_computed_keyword_is(el, "position", CSS_KEYWORD_ABSOLUTE) ||
           css_computed_keyword_is(el, "position", CSS_KEYWORD_FIXED);
}

/* CSS 2.1 §17.5 Visual layout of table contents' USED WIDTH OF ONE CELL, which the section states as a fact
   about the GRID rather than about the cell — "Each cell is thus a rectangular box, one or more grid cells
   wide and high" — so the number is the used width of the columns that rectangle covers and §17.5.2's own
   answer is what holds them. THIS IS A ROUTE AND NOT AN ALGORITHM, exactly as `uv_table_used_width` above is:
   the table box is found (core/layout/table_box.h), §17.5.2 is run over its grid, and the cell is read out of
   the result.
   THE GRID AND THE WIDTHS ARE BUILT PER CALL for the reason core/layout/block_flow.h states of every layout in
   this directory: a layout is per-flow state, so a cached one is shared state solver/dom_cow.h's delta does
   not swap and a stale one is another flow's document.
   §17.5.2's ANSWER IS IN THE BORDER BOX AND CSS 2.1's `width` IS NOT, which is the one conversion this
   function owns. core/layout/table_column_width.h measured each cell's own padding and border INTO the column
   (that header records the choice and the reasons), so the content box is that same sum taken back OUT — and
   it is taken out through `table_cell_border_edges`, the identical spelling that put it in, never through
   `uv_surround` beside it. The two are four reads of the same four properties and would still be two
   different questions: this file's resolves a percentage padding against §10.1's containing block, and a
   CELL's containing block is a rectangle §10.1 cannot name, so the two would come apart on exactly the
   document where the difference shows.
   THE FLOOR IS css-sizing-3 §3.3 "Box Edges for Sizing: the box-sizing property"'s OWN, in its own words —
   "the content box width and height are calculated by subtracting the border and padding in the corresponding
   axis from the specified <length-percentage>, and flooring the result at zero (as the inner size of a box
   cannot be negative)" — and it is REACHABLE here rather than decorative: §17.5.2.1 Fixed table layout divides
   the declared table width over the columns and never consults a cell's edges, so a `table-layout: fixed`
   table declared narrower than one cell's own padding and border leaves that cell no content box at all. */
static CssPx uv_table_cell_used_width(lxb_dom_element_t *el)
{
    TableRef table = table_box_table_of(el);
    TableGrid grid;
    TableUsedWidths widths;
    const TableGridCell *cell;
    CssPx border_box, content;
    char nbuf[160], tbuf[160];

    table_grid_build(table, &grid);
    table_widths(table, &grid, &widths);
    cell = table_grid_cell_of(&grid, el);
    if (cell == NULL)
        DFAILF("%s: CSS 2.1 §17.5 Visual layout of table contents placed NO cell for this box in %s's grid, "
               "which is the table box CSS 2.1 §17.2's own nesting puts it inside. The two walks have come "
               "apart: core/layout/table_box.h reached this table by climbing the internal boxes above the "
               "cell, and core/layout/table_grid.h reached the cells by descending the same table's rows, so "
               "a box that is in one and not the other is a row this cell hangs under that §17.2.1 Anonymous "
               "table objects' box generation does not report as a row of this table. There is no width to "
               "answer with — the columns in hand belong to a grid this cell is not in",
               box_subject(el, nbuf, sizeof nbuf), table_ref_subject(table, tbuf, sizeof tbuf));
    border_box = table_cell_used_border_box(&widths, cell);
    /* A percentage padding entered the columns as zero (table_cell_border_edges); its used value is resolved
       against the row now that the columns are known, and leaves the content box. */
    content = css_px_sub(border_box, table_cell_border_edges(el));
    if (css_computed_length(el, "padding-left").kind == CSS_LENGTH_PERCENTAGE)
        content = css_px_sub(content, used_value_px(el, "padding-left"));
    if (css_computed_length(el, "padding-right").kind == CSS_LENGTH_PERCENTAGE)
        content = css_px_sub(content, used_value_px(el, "padding-right"));
    content = css_px_max(content, css_px(0.0));
    table_widths_release(&widths);
    table_grid_release(&grid);
    if (uv_is_border_box(el)) return border_box;
    return content;
}

/* CSS 2.1 §17.5 Visual layout of table contents' USED WIDTH OF A ROW BOX AND OF A ROW GROUP BOX, WHICH IS ONE
   ANSWER AND NOT TWO. Rules 1 and 2 give the two boxes the same extent on THIS axis — "Each row box occupies
   one row of grid cells" and "A row group occupies the same grid cells as the rows it contains" — because every
   row occupies the WHOLE grid row, so the union rule 2 takes over a group's rows is that same whole row. They
   are two answers on the BLOCK axis, where a group covers a RUN of grid rows and a row covers one, and that is
   §17.5.3 Table height algorithms' question. The section's last normative paragraph does mention gaps between
   ROW GROUPS as well as between rows, and that is not a second horizontal question: rows are stacked on the
   block axis and so are row groups, so those gaps are the VERTICAL `border-spacing`, and only the column and
   column-group ones are horizontal. That is the whole reason this function reads no row at all and needs no run
   of grid rows to answer a group.
   THE EDGES ARE THE CELLS' AND THAT IS WHAT MAKES THIS NOT THE TABLE'S CONTENT WIDTH — the reading an earlier
   form of the crash this replaces got wrong, kept here rather than deleted so that nobody re-derives it. §17.5's
   last normative paragraph places the edges in the two border models separately, and this is the separated one:
   "In the separated borders model, the edges coincide with the border edges of cells." So a row's left
   edge is the left BORDER EDGE of the leftmost cell and its right edge the right border edge of the rightmost,
   while §17.6.1 The separated borders model counts a spacing OUTSIDE each of those — "The distance between the
   table border and the borders of the cells on the edge of the table is the table's padding for that side, plus
   the relevant border spacing distance" — into the number it calls the table's own width, "the distance from the
   left inner padding edge to the right inner padding edge (including the border spacing but excluding padding
   and border)". The row therefore stands INSIDE both outer spacings and is narrower than the table's content
   width by exactly two of them.
   THE COLLAPSING MODEL IS THE SAME ARITHMETIC AND NOT A SECOND ARM, WHICH IS A PROPERTY OF THE OPERAND RATHER
   THAN A COINCIDENCE. §17.5's last paragraph gives that model its own placement — the edges of the rows and row
   groups "coincide with the hypothetical grid lines on which the borders of the cells are centered", and "the
   rows together exactly cover the table, leaving no gaps" — so under §17.6.2 The collapsing border model a row
   IS the table's content width, which is what the sentence above denies for §17.6.1. The sum below answers both
   because `TableUsedWidths.spacing` is the algorithm's own cell-spacing TERM and never the `border-spacing`
   property: §17.6.2 gives that property no meaning ("Borders are centered on the grid lines between the cells"
   — adjoining cell borders have no distance between them to specify), so the term is ZERO there, the N-1
   spacings vanish, and the sum collapses to the used column widths, which core/layout/table_width.c's own
   boundary assert states IS the table's content width under that model. AN EARLIER FORM OF THIS PARAGRAPH SAID
   THE COLLAPSING MODEL WAS REFUSED AT §17.5.2's ENTRY AND COULD NOT REACH HERE; that refusal is gone and the
   model lays out, so the reason is recorded as retired rather than deleted — a reader who re-derives "the two
   models need two arms" from a bare sum would add the branch this operand exists to make unnecessary.
   IT IS BUILT UP FROM THE COLUMNS RATHER THAN SUBTRACTED FROM THE TABLE, and the zero-column table is why: a
   table with no columns takes NO spacing at all (core/layout/table_width.h says so of its own `content`), so
   `content` there is the table's declared width or CAPMIN with no spacing in it and subtracting two spacings
   would report a NEGATIVE row. The sum is the same reading `table_cell_used_border_box` takes for a cell
   spanning N columns — N used widths and N-1 spacings, because the columns inside one rectangle have no
   adjoining cell borders between them — taken over the whole grid row instead of over one cell's rectangle.
   AN EMPTY ROW GROUP TAKES THE WHOLE GRID ROW TOO, AND THAT IS A RECORDED CHOICE RATHER THAN A DERIVATION.
   Rule 2's union over a `<tbody>` holding no rows is EMPTY, and §17.5's last paragraph names no edges for a box
   occupying no grid cells, so CSS 2.1 does not answer this and a crash here would refuse a document the standard
   declines to decide. The alternative reading is zero, and it is declined for one reason: it would make the
   INLINE extent of a row group a function of HOW MANY ROWS IT HOLDS, which is the fact rule 2 uses to place it
   on the BLOCK axis and the one this axis never consults — an empty `<tbody>` and a `<tbody>` holding a single
   `<tr></tr>` would then differ in width by the whole table. Reading no row is what makes that choice one line
   of reasoning rather than a branch.
   IT IS THE BOX'S EXTENT AND NOT A RESOLVED `width`, and for these two kinds those are different questions where
   for every other box they are one. CSS 2.1 §10.2 Content width: the 'width' property's own line is "all
   elements but non-replaced inline elements, table rows, and row groups", so CSSOM §9's first conjunct is FALSE
   for both kinds and core/css/css_computed_value.c breaks out to the COMPUTED value before `used_value_px` is
   asked at all — which is what stops this number ever being reported as `getComputedStyle(tr).width`. What does
   reach it is this file's own edge derivation: `uv_content_size` asks `used_value_px` for a width whatever the
   Applies-to line says, because CSSOM VIEW's `getBoundingClientRect` and core/layout/flow_position.c are asking
   for a RECTANGLE, which §17.5 does define for both boxes. */
static CssPx uv_table_row_used_width(lxb_dom_element_t *el)
{
    TableRef table = table_box_table_of(el);
    TableGrid grid;
    TableUsedWidths widths;
    CssPx w;
    size_t i;

    table_grid_build(table, &grid);
    table_widths(table, &grid, &widths);
    /* The N-1 spacings BETWEEN the columns, and none of the two §17.6.1 puts outside the end cells' border
       edges. `ncols - 1` is guarded rather than clamped because `ncols` is a `size_t`: the zero case is a real
       table (`<table></table>`, or one whose only child is a caption) and the subtraction would wrap. */
    w = widths.ncols == 0 ? css_px(0.0) : css_px_scale(widths.spacing, (double) (widths.ncols - 1));
    for (i = 0; i < widths.ncols; i++) w = css_px_add(w, widths.columns[i]);
    table_widths_release(&widths);
    table_grid_release(&grid);
    DCHECK(w.px >= 0.0,
           "CSS 2.1 §17.5's rules 1 and 2 produced a NEGATIVE extent for a row box or row group box. Every term "
           "is a used column width or a `border-spacing`, and core/layout/table_width.c asserts both "
           "non-negative where it answers them — §17.6.1 The separated borders model states the second outright "
           "(\"Lengths may not be negative\") — so a negative here is arithmetic that lost a sign, and the "
           "rectangle it would put through CSSOM VIEW is one no reader can tell from a measured one");
    /* THE SURROUND IS NOT ASSERTED HERE AND THE TWO ASSERTS THAT STOOD HERE ARE GONE, WHICH IS A FIX AND NOT A
       RELAXATION — kept as a paragraph rather than deleted so that nobody re-derives the reading that made
       them necessary. They said that `uv_surround` was reading a DECLARED `padding-left`/`padding-right` and
       `border-*-width` off a box CSS 2.1 §8.4 "Padding properties: 'padding-top', 'padding-right',
       'padding-bottom', 'padding-left', and 'padding'" and §17.6.1 The separated borders model deny it, so
       `uv_edge_px` added a phantom term to this extent and `uv_content_size` subtracted one from it. That was
       true, and the remedy they named — build both sections' readings into `uv_surround`, the one place the
       four terms are computed — is BUILT: `uv_edge_model` asks §17.2 The CSS table model which box this is and
       answers neither term for a row, a row group, a column or a column group, in BOTH border models. So the
       invariant now holds at its ORIGIN, where it covers every consumer of a row's edges and not only this
       one, and a check here would be this file asserting its own arithmetic two functions later. */
    return w;
}

/* THE TABLE BOXES WHOSE USED WIDTH IS STILL UNANSWERED, which after the cell's route and the row's is ONE
   question and no longer two — the COLUMN axis's, so the crash names the box and says which section owns it. It
   is ONE function called from the declared arm and the `auto` arm because for the kind below the DECLARATION IS
   NOT THE ANSWER either way, so two copies would be two places for that to stop being true silently.
   A CAPTION IS NOT ONE OF THEM AND ITS ARM IS DELETED RATHER THAN LEFT STANDING. `uv_box_kind` no longer
   classifies a `table-caption` as `UV_BOX_TABLE` at all — §17.4 Tables in the visual formatting model renders
   it as a normal block box in the WRAPPER, so §10.3.3's constraint equation over §10.1's containing block is
   its section and `used_value_containing_block_width` answers that rectangle from §17.4's own sentence. The
   arm that stood here told its reader to build the wrapper as a box §10.1 can name; that is what the walk
   below now answers, so the instruction is retired with the code it guarded.
   THE SITE TRAVELS AS THE BOX AND NOT AS A LINE: `box_subject` prints the element and its computed `display`,
   which is the address a reader of this abort needs — the file and line would name this helper for both. */
static void uv_table_non_cell_width_fail(lxb_dom_element_t *el, TableBoxKind kind)
{
    char nbuf[160];

    DCHECK(kind != TABLE_BOX_CAPTION,
           "a CAPTION box reached CSS 2.1 §17.5's refusals. §17.4 Tables in the visual formatting model takes "
           "it out of the table box — \"rendered as normal block boxes inside the table wrapper box\" — and "
           "`uv_box_kind` classifies it as block-level in normal flow for exactly that reason, so it can no "
           "longer be a `UV_BOX_TABLE` and no arm of §17.5 can be asked for its width. A caption here is that "
           "classification and core/layout/table_box.h's ten box types having come apart");
    DCHECK(kind != TABLE_BOX_ROW && !table_box_kind_is_row_group(kind),
           "a ROW box or a ROW GROUP box reached CSS 2.1 §17.5's width refusals. `uv_pass_size` answers both "
           "of them before `len` is looked at, exactly as it answers a cell — §17.5 Visual layout of table "
           "contents' rules 1 and 2 give each the whole grid row and that section's last paragraph puts its "
           "edges at the end cells' border edges — so a box here is that route having stopped answering, and "
           "the extent this function would refuse is one core/layout/table_width.h already holds every term "
           "of. The crash that stood here told its reader to build that sum; `uv_table_row_used_width` above "
           "is it, so the instruction is retired with the code it guarded");
    DFAILF("%s: a COLUMN box's or COLUMN GROUP box's used width, which CSS 2.1 §17.5 Visual layout of table "
           "contents' rules 3 and 4 state as a PLACEMENT and not as a size — \"A column box occupies one or "
           "more columns of grid cells\" and \"A column group box occupies the same grid cells as the columns "
           "it contains\" — and which core/layout/table_grid.h states outright that it does not place. So the "
           "used width is the sum of the grid columns the box covers once something assigns them, and the "
           "assignment is the missing piece rather than the arithmetic. §17.2 The CSS table model is why this "
           "is not urgent and is also why it must not be answered with a guess: these boxes \"are not "
           "rendered (exactly as if they had 'display: none')\", so nothing paints this rectangle and the "
           "only consumer of the number is a reader asking CSSOM for it, which is exactly the reader a "
           "fabricated width would mislead",
           box_subject(el, nbuf, sizeof nbuf));
}

/* CSS 2.1 §17.5.3 Table height algorithms, as the one thing §10.6 has to say about a TABLE box's height:
   nothing. §17.5.2's handover sentence is written about widths — "this section overrides the rules that apply
   to calculating widths as described in section 10.3" — and §17.5.3 needs no such sentence because it simply
   states the height itself: "The height of a table is given by the 'height' property for the 'table' or
   'inline-table' element. A value of 'auto' means that the height is the sum of the row heights plus any cell
   spacing or borders. Any other value is treated as a minimum height." So this is a ROUTE and not an algorithm,
   exactly as `uv_table_used_width` above is, and it answers BOTH arms — the declared value is an input to
   §17.5.3's own comparison rather than the used value, so there is nothing left here for a declared-height arm
   to do and there is none.
   THE GRID IS BUILT PER CALL AND NOT CACHED, for the reason core/layout/block_flow.h states of every layout in
   this directory: a layout is per-flow state, so a cached grid is shared state solver/dom_cow.h's delta does
   not swap and a stale one is another flow's document.
   THE RESULT IS CONVERTED BY css-sizing-3 §3.3 EXACTLY AS EVERY OTHER ARM'S IS. §17.5.3 answers CSS 2.1's own
   `height` — the table box's content extent on this axis — and §3.3 decides which box a used value is exposed
   in. §17.6.1 The separated borders model's border-edge exception does NOT apply on this axis and that is its
   own wording rather than a reading taken here: "in HTML and XHTML1, the WIDTH of the <table> element is the
   distance from the left border edge to the right border edge" says nothing about the height. */
static CssPx uv_table_used_height(lxb_dom_element_t *el)
{
    TableGrid grid;
    TableUsedHeights heights;
    CssPx content;

    table_grid_build(table_ref_of_element(el), &grid);
    table_heights(table_ref_of_element(el), &grid, &heights);
    content = heights.content;
    table_heights_release(&heights);
    table_grid_release(&grid);
    if (uv_is_border_box(el)) return css_px_add(content, uv_surround_total(uv_surround(el, true)));
    return content;
}

static bool uv_grid_item_fits_content(lxb_dom_element_t *el, lxb_dom_element_t *container, bool vertical);

/* The flex or grid container whose item `table`'s wrapper box is, or NULL: an in-flow box whose box parent is
   one. An absolutely positioned table's wrapper is out of flow (css-flexbox-1 §4.1). */
static lxb_dom_element_t *uv_table_item_container(lxb_dom_element_t *table)
{
    lxb_dom_element_t *parent;

    if (uv_abs_positioned(table, UV_BOX_TABLE)) return NULL;
    parent = box_tree_parent(box_tree_child_of_node(lxb_dom_interface_node(table)));
    if (parent == NULL || !uv_display_is_flex_or_grid(css_computed_display(parent))) return NULL;
    return parent;
}

/* css-flexbox-1 §4 "Flex Items": a table item's wrapper is the item and the table box is sized "as if the
   distance between the table wrapper box's edges and the table box's content edges were all part of the table
   box's border+padding area", so the container's content-box answer is the table box's content size. A flex
   container answers its main size always, and its cross size when the cross size property is `auto` (step
   11). A grid container answers a stretched axis (css-grid-1 §6.2 "Grid Item Sizing"), with the area less the
   item's margins and those edges. Every other axis is the table's own. */
bool used_value_table_item_size(lxb_dom_element_t *table, bool vertical, CssPx *content)
{
    lxb_dom_element_t *container;
    bool auto_size;

    DCHECK(table != NULL && table_wrapper_generates(css_computed_display(table)),
           "a table item's assigned size was asked of an element that generates no table wrapper box");
    container = uv_table_item_container(table);
    if (container == NULL) return false;
    auto_size = vertical ? used_value_height_behaves_as_auto(table)
                         : css_computed_length_is(table, "width", CSS_KEYWORD_AUTO);
    if (!flex_item_display_is_flex_container(css_computed_display(container))) {
        lxb_dom_element_t *grid = container;
        CssPx area, margins;
        bool definite = true;

        if (!auto_size || uv_grid_item_fits_content(table, grid, vertical)) return false;
        if (vertical) definite = used_value_containing_block_height(table, &area);
        else area = used_value_containing_block_width(table);
        DCHECK(definite, "a grid area's height came back indefinite; css-grid-1 §11 makes it definite");
        margins = vertical ? css_px_add(used_value_px(table, "margin-top"), used_value_px(table, "margin-bottom"))
                           : css_px_add(used_value_px(table, "margin-left"), used_value_px(table, "margin-right"));
        *content = css_px_max(css_px_sub(css_px_sub(area, margins), item_edges_border_padding(table, vertical)),
                              css_px(0.0));
        return true;
    }
    if (flex_container_axis_is_vertical(container, FLEX_AXIS_MAIN) == vertical) {
        *content = flex_line_used_main_size(container, lxb_dom_interface_node(table));
        return true;
    }
    if (!auto_size) return false;
    *content = flex_cross_size_used_item_cross(container, table);
    return true;
}

bool used_value_table_ref_item_size(TableRef table, bool vertical, CssPx *content)
{
    char nbuf[160];

    if (table.element != NULL) return used_value_table_item_size(table.element, vertical, content);
    /* An anonymous table's `position` is the initial `static`, so it is an item of a flex or grid container. */
    if (uv_display_is_flex_or_grid(css_computed_display(table.container)))
        DFAILF("%s is a flex or grid item. BUILD the size its container assigns an anonymous table's box, as "
               "used_value_table_item_size answers an element's", table_ref_subject(table, nbuf, sizeof nbuf));
    (void) nbuf;
    return false;
}

/* css-tables-3 §3.9.1 "Computing the table width" and §3.10.1 "Computing the table height" run without any
   size a container assigns: the table's own answer, which a flex or grid container measures it by. A content
   extent. */
CssPx used_value_table_unassigned_px(lxb_dom_element_t *el, bool vertical)
{
    TableGrid grid;
    CssPx content;

    table_grid_build(table_ref_of_element(el), &grid);
    if (vertical) {
        TableUsedHeights heights;

        table_heights_unassigned(table_ref_of_element(el), &grid, &heights);
        content = heights.content;
        table_heights_release(&heights);
    } else {
        TableUsedWidths widths;

        table_widths_unassigned(table_ref_of_element(el), &grid, &widths);
        content = widths.content;
        table_widths_release(&widths);
    }
    table_grid_release(&grid);
    return content;
}

bool used_value_table_unassigned_height_ask(lxb_dom_element_t *el, CssPx *out)
{
    const TableUsedHeights *heights;

    if (!intrinsic_inline_sizes_ask(el) || !table_heights_question_ask(table_ref_of_element(el), false, &heights))
        return false;
    *out = heights->content;
    return true;
}

/* CSS 2.1 §17.5 Visual layout of table contents' USED HEIGHT OF ONE CELL — the block-axis twin of
   `uv_table_cell_used_width` above, and a fact about the GRID for the same reason: "Each cell is thus a
   rectangular box, one or more grid cells wide and high", and §17.5's own last paragraph puts the row edges at
   the cell border edges in the separated model, so a cell box fills the rows its rectangle covers. §17.5.3
   states the same thing from the cell's side — "Cell boxes that are smaller than the height of the row receive
   extra top or bottom padding".
   THE DECLARED `height` IS NOT THE USED VALUE HERE AND §17.5.3 SAYS SO IN ONE SENTENCE: "The table cell's
   'height' property can influence the height of the row (see above), but it does not increase the height of the
   cell box." So the declaration is an input to the ROW's maximum, inside the algorithm this function runs, and
   both of §10's arms route here — which is why `uv_pass_size` answers a cell before `len` is looked at, exactly
   as it does on the inline axis.
   §17.5.3's ANSWER IS IN THE BORDER BOX AND CSS 2.1's `height` IS NOT, which is the one conversion this
   function owns, and it is taken out through `table_cell_vertical_edges` — the identical spelling
   core/layout/table_height.c put it in with, never through `uv_surround` beside it, for the reason the inline
   twin states: this file's surround resolves a percentage padding against §10.1's containing block, and a
   CELL's containing block is a rectangle §10.1 cannot name. */
static CssPx uv_table_cell_used_height(lxb_dom_element_t *el)
{
    TableRef table = table_box_table_of(el);
    TableGrid grid;
    TableUsedHeights heights;
    const TableGridCell *cell;
    CssPx border_box, content;
    char nbuf[160], tbuf[160];

    table_grid_build(table, &grid);
    table_heights(table, &grid, &heights);
    cell = table_grid_cell_of(&grid, el);
    if (cell == NULL)
        DFAILF("%s: CSS 2.1 §17.5 Visual layout of table contents placed NO cell for this box in %s's grid, "
               "which is the table box CSS 2.1 §17.2's own nesting puts it inside. The two walks have come "
               "apart: core/layout/table_box.h reached this table by climbing the internal boxes above the "
               "cell, and core/layout/table_grid.h reached the cells by descending the same table's rows, so "
               "a box that is in one and not the other is a row this cell hangs under that §17.2.1 Anonymous "
               "table objects' box generation does not report as a row of this table. There is no height to "
               "answer with — the rows in hand belong to a grid this cell is not in",
               box_subject(el, nbuf, sizeof nbuf), table_ref_subject(table, tbuf, sizeof tbuf));
    border_box = table_cell_used_border_box_height(&heights, cell);
    content = css_px_max(css_px_sub(border_box, table_cell_vertical_edges(el)), css_px(0.0));
    table_heights_release(&heights);
    table_grid_release(&grid);
    if (uv_is_border_box(el)) return border_box;
    return content;
}

/* CSS 2.1 §17.5.3's ROW HEIGHT, read back out of the same answer — "The height of a 'table-row' element's box
   is calculated once the user agent has all the cells in the row available", which is why it is a read of the
   whole table's answer rather than a rule this function could apply to one row.
   IT IS A BORDER-BOX NUMBER AND A ROW HAS NO BORDER TO SUBTRACT: §17.6.1 The separated borders model says
   outright that "Rows, columns, row groups, and column groups cannot have borders (i.e., user agents must
   ignore the border properties for those elements)", so the row's border box and its content box coincide on
   this axis and css-sizing-3 §3.3's conversion is the identity for it.
   THAT USED TO BE ASSERTED HERE AND IS NOW TRUE BY CONSTRUCTION, which is why the assert is gone. The check
   that stood below said this row reports a non-zero vertical padding or border and named the two ways that
   could happen — the sentence above not being enforced where the properties are read, or §17.5.3's row height
   being measured in a different box from the one it is reported in. The first is now impossible: `uv_surround`
   asks §17.2 The CSS table model which box it is being asked about and answers neither term for a row box,
   under §17.6.1 and §17.6.2 The collapsing border model alike, so the identity holds at the ORIGIN of the pair
   rather than at this one consumer of it. The assert also carried a `!uv_is_border_box(el) ||` guard the
   inline twin did not, which made it silent on exactly the `box-sizing` value where `uv_edge_px` ADDS the
   phantom term — so replacing it with the routing is strictly more coverage and not less. */
static CssPx uv_table_row_used_height(lxb_dom_element_t *el)
{
    TableRef table = table_box_table_of(el);
    TableGrid grid;
    TableUsedHeights heights;
    CssPx h = css_px(0.0);
    bool found;
    size_t row = 0;
    char nbuf[160], tbuf[160];

    table_grid_build(table, &grid);
    table_heights(table, &grid, &heights);
    /* §17.5's RULE 1 IS THE MAPPING AND IT IS READ, NOT RE-DERIVED. "Each row box occupies one row of grid
       cells", numbered in the order core/layout/table_box.h reports the rows, and core/layout/table_grid.h now
       reports that placement back per row element. THE SEARCH THAT STOOD HERE WAS NOT MERELY SLOWER: it reached
       a row only through the cells anchored in it, so `<tr></tr>` — a real row, with a real grid row and a real
       height, §17.5.3's maximum over no cell — was reported as a row this grid does not contain, and the abort
       below fired for a document nothing is wrong with. That is why the mapping had to be built where the rows
       are placed rather than inferred from where the cells are. */
    found = table_grid_row_of(&grid, el, &row);
    if (found) {
        DCHECK(row < heights.nrows,
               "CSS 2.1 §17.5's rule 1 placed a row box at a grid row CSS 2.1 §17.5.3 answered no height for. "
               "`table_heights` answers one height per grid row of the grid it was given and asserts that count "
               "against the grid's own, so the two arrays have been carried apart since it answered");
        h = heights.rows[row];
    }
    table_heights_release(&heights);
    table_grid_release(&grid);
    if (!found)
        DFAILF("%s: CSS 2.1 §17.5 Visual layout of table contents' rule 1 placed NO grid row for this ROW box "
               "in %s's grid, which is the table box CSS 2.1 §17.2's own nesting puts it inside. The two walks "
               "have come apart, exactly as they can for a cell: core/layout/table_box.h reached this table by "
               "climbing the internal boxes above the row, and core/layout/table_grid.h reached the rows by "
               "descending the same table's row groups, so a box that is in one and not the other is a row this "
               "table's own box generation does not report as a row of it. There is no height to answer with — "
               "the rows in hand belong to a grid this row is not in",
               box_subject(el, nbuf, sizeof nbuf), table_ref_subject(table, tbuf, sizeof tbuf));
    return h;
}

/* A ROW GROUP box's block-axis extent: CSS 2.1 §17.5 Visual layout of table contents' rule 2, "A row group
   occupies the same grid cells as the rows it contains", read through core/layout/table_height.h's
   `table_row_group_used_extent`. It is a placement and never a used `height` (§17.5.3 Table height algorithms:
   "CSS 2.1 does not define the meaning of 'height' on row groups"), so only the edge queries below ask it. */
static CssPx uv_table_row_group_extent(lxb_dom_element_t *el)
{
    TableRef table = table_box_table_of(el);
    TableGrid grid;
    TableUsedHeights heights;
    CssPx h;

    table_grid_build(table, &grid);
    table_heights(table, &grid, &heights);
    h = table_row_group_used_extent(&heights, table_grid_row_group_of(&grid, el));
    table_heights_release(&heights);
    table_grid_release(&grid);
    return h;
}

/* THE TABLE BOXES WHOSE USED HEIGHT IS STILL UNANSWERED, which after §17.5.3's own three routes is two
   different questions and not one leftover — so the crash NAMES the box and says which section owns it. It is
   ONE function reached from the one place the block axis is decided, for the reason its inline twin is one:
   for every kind below the DECLARATION IS NOT THE ANSWER either way.
   A CAPTION IS NOT ONE OF THEM, for the reason its inline twin above states: §17.4 Tables in the visual
   formatting model renders it as a normal block box in the WRAPPER, so its height is §10.6.3's ordinary
   content-based one and `uv_box_kind` no longer routes it here at all. The arm that stood here was right that
   the height needed no rule of its own and wrong about what was blocking it — it named the wrapper as a box
   §10.1 cannot name, and the walk below now names it.
   THE SITE TRAVELS AS THE BOX AND NOT AS A LINE: `box_subject` prints the element and its computed `display`,
   which is the address a reader of this abort needs — the file and line would name this helper for both. */
static void uv_table_non_cell_height_fail(lxb_dom_element_t *el, TableBoxKind kind)
{
    char nbuf[160];

    DCHECK(kind != TABLE_BOX_CAPTION,
           "a CAPTION box reached CSS 2.1 §17.5.3 Table height algorithms' refusals. §17.4 Tables in the "
           "visual formatting model renders it as a normal block box in the table wrapper box, so §10.6.3's "
           "content-based height is its section and `uv_box_kind` classifies it as block-level in normal flow "
           "— a caption here is that classification and core/layout/table_box.h's ten box types having come "
           "apart");
    if (kind == TABLE_BOX_ROW || table_box_kind_is_row_group(kind))
        DFAILF("%s: a ROW GROUP box's used height, which CSS 2.1 §17.5.3 Table height algorithms DECLINES TO "
               "DEFINE in its own words: \"CSS 2.1 does not define the meaning of 'height' on row groups.\" "
               "This is therefore NOT a missing algorithm and must not be built as one — it is a case with no "
               "answer in this standard, and a number returned here would be this engine deciding it. WHAT "
               "CSS 2.1 DOES SAY about the box is where it sits: §17.5 Visual layout of table contents' rule 2 "
               "gives it the grid rows of the rows it contains (\"A row group occupies the same grid cells as "
               "the rows it contains\"), so its EXTENT is the sum of those rows' heights plus the "
               "`border-spacing` between them — the same reading `table_cell_used_border_box_height` takes for "
               "a row-spanning cell, over a group's rows instead. THAT IS A PLACEMENT AND NOT A USED `height`, "
               "and the difference is the whole reason this crashes rather than answering: reporting the "
               "extent as the used value of `height` would answer a CSSOM reader with a number no cascade "
               "produced. A ROW reaches this arm only if `uv_pass_size`'s own route above stopped answering "
               "for it, since §17.5.3 states a row's height outright",
               box_subject(el, nbuf, sizeof nbuf));
    DFAILF("%s: a COLUMN box's or COLUMN GROUP box's used height, which CSS 2.1 §17.5 Visual layout of table "
           "contents' rules 3 and 4 state as a PLACEMENT and not as a size — \"A column box occupies one or "
           "more columns of grid cells\" and \"A column group box occupies the same grid cells as the columns "
           "it contains\" — and which core/layout/table_grid.h states outright that it does not place. §10.7 "
           "\"Minimum and maximum heights: 'min-height' and 'max-height'\" excludes these two boxes from its "
           "own Applies-to line by name (\"all elements but non-replaced inline elements, table columns, and "
           "column groups\"), which is the standard treating them as boxes with no block-axis size question at "
           "all. §17.2 The CSS table model is why this is not urgent and is also why it must not be answered "
           "with a guess: these boxes \"are not rendered (exactly as if they had 'display: none')\", so "
           "nothing paints this rectangle and the only consumer of the number is a reader asking CSSOM for "
           "it, which is exactly the reader a fabricated height would mislead",
           box_subject(el, nbuf, sizeof nbuf));
}

/* ---- CSS 2.1 §10.1's CONTAINING BLOCK ---------------------------------------------------------------------
   Every percentage in §8.3, §8.4 and §10.2 and every `auto` §10.3.3 solves for is stated against this one
   rectangle's WIDTH, so it is the recursion the whole of §10.3 stands on and its base case is the reason the
   recursion terminates. */


/* "The containing block in which the ROOT ELEMENT lives is a rectangle called the initial containing block" —
   the element whose parent is the Document itself. */
static bool uv_is_root(const lxb_dom_node_t *n)
{
    return n->parent != NULL && n->parent->type == LXB_DOM_NODE_TYPE_DOCUMENT;
}

/* §10.1's FIRST CASE, and the base case of the recursion above: "For continuous media, it has the dimensions
   of the VIEWPORT and is anchored at the canvas origin." core/frame/viewport.h owns both halves — the number
   and the fact that the number is a PICKED environment choice rather than a derived one — so what this
   function does is find the realm the viewport is answered per and ask it. The realm is the ELEMENT'S own
   document's, never the running one: a layout is a fact about the document the element is in, and an iframe's
   ICB is 300 CSS pixels wide while its parent's is 1280.
   BOTH DIMENSIONS COME THROUGH THIS ONE FUNCTION. §10.1's sentence is about the RECTANGLE, so its height is
   the same case as its width and the escape below is the same escape — a document no navigable presents has
   no ICB on either axis. CSS 2.1 §10.7's percentage `min-height`/`max-height` is what asks for the height,
   and a second copy of the no-viewport crash beside it would be one fact answered from two places. */
static CssPx uv_icb(lxb_dom_element_t *el, bool vertical)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(el);
    JSContext *dctx;

    DCHECK(n->owner_document != NULL,
           "the initial containing block was asked for an element whose node has no owner document — every "
           "node this engine mints belongs to the document that created it");
    dctx = document_active_realm_of(lxb_dom_interface_node(n->owner_document));
    if (dctx == NULL || !viewport_exists(dctx))
        DFAIL("CSS 2.1 §10.1's INITIAL CONTAINING BLOCK 'has the dimensions of the VIEWPORT', and this "
              "element's document is not being presented by any navigable — a DOMParser document, an XHR "
              "`responseXML`, a `<template>`'s contents owner, or the document of a navigable that has been "
              "destroyed. There is no viewport, so there is no ICB, so §10's used values have no rectangle to "
              "resolve against and no LAYOUT ran to produce one. CSSOM §9 does not state this escape: its two "
              "conjuncts are the property's `Applies to:` line and the element's OWN computed `display`, and "
              "both are true here, yet every user agent answers the COMPUTED value (`auto`) because the "
              "element generates no box. BUILD §9's missing conjunct over the predicate that already decides "
              "it — core/dom/element_view.h's `element_view_has_box`, which is defined over exactly this "
              "question — so the resolved value takes §9's computed-value escape before §10 is ever asked");
    return vertical ? viewport_icb_height(dctx) : viewport_icb_width(dctx);
}

CssPx used_value_initial_containing_block_px(lxb_dom_element_t *el, bool vertical)
{
    return uv_icb(el, vertical);
}

/* ---- §10.1's ANSWER IS A BOX, AND A BOX IS NOT ALWAYS AN ELEMENT ------------------------------------------
   AN ELEMENT MAY GENERATE MORE THAN ONE BOX, so WHICH ELEMENT and WHICH OF THAT ELEMENT'S BOXES are two
   facts and a bare `lxb_dom_element_t *` states only the first. CSS 2.1 §17.4 Tables in the visual formatting
   model is where they come apart in this tree: "the table generates a principal block box called the table
   wrapper box that contains the table box itself and any caption boxes (in document order)", so ONE table
   element generates TWO boxes with two different content edges — the wrapper's, whose width §17.4 gives
   outright as "the border-edge width of the table box inside it", and the table box's own, which §17.5.2
   Table width algorithms: the 'table-layout' property computes and which is strictly inside the first.
   THE WRAPPER IS NOT AN ANONYMOUS BOX AND CALLING IT ONE IS WHAT KEPT IT UNNAMEABLE. Four crash sites in this
   directory said §10.1 could not name it because it was an anonymous box no element names, and CSS 2 §9.2.1.1
   Anonymous block boxes — the section that defines that term — settles the opposite twice. Its boxes are
   generated around content that no element wraps, and its own last paragraph orders every percentage past
   them, in §9.2.1.1's own words: "Anonymous block boxes are ignored when resolving percentage values that
   would refer to it: the closest non-anonymous ancestor box is used instead." So they need no name here,
   and the wrapper is not one of them — §17.4 calls it the table's PRINCIPAL block box, generated by an
   element that this walk is standing on. It was never nameless; the return type had nowhere to put the role.
   SO THE WALK ANSWERS A TAGGED BOX AND THE THREE PUBLIC ENTRIES ARE VIEWS OVER IT. That is the split
   used_value.h states one level up, taken one level further because the callers genuinely differ: §10's
   percentages want the rectangle's WIDTH, §10.3.3's over-constrained case wants its `direction`, and
   core/layout/flow_position.c, core/layout/block_flow.c and
   core/intersection_observer/intersection_observer.c want the BOX — its origin, its child list, or its place
   in the chain. One fact, three questions asked of it; a second walk for any of them would be §10.1's four
   cases implemented twice, free to disagree about which ancestor the rectangle belongs to. */
typedef enum {
    UV_CB_INITIAL = 0,      /* §10.1's FIRST case: the initial containing block. No box, no element. */
    UV_CB_PRINCIPAL,        /* the CONTENT EDGE of `element`'s own principal box — §10.1's second case. */
    UV_CB_VIEWPORT,         /* §10.1's THIRD case: the VIEWPORT, for a `position: fixed` box. No element. */
    UV_CB_POSITIONED_PADDING, /* the PADDING EDGE of `element`'s principal box — §10.1's fourth case. */
    UV_CB_POSITIONED_INLINE,  /* the fourth case over an INLINE `element`: `used_value_inline_cb_ask`'s rectangle. */
    UV_CB_TABLE_WRAPPER,    /* §17.4's TABLE WRAPPER BOX, generated by the table element `element`. */
    UV_CB_ANON_TABLE_WRAPPER, /* the wrapper of CSS 2.1 §17.2.1's anonymous table in `element`'s sequence, which
                                 inherits `element`'s properties (CSS 2 §9.2.1.1) */
    UV_CB_GRID_AREA,        /* css-grid-1 §3.3's GRID AREA of the item, inside the grid container `element`. */
    UV_CB_ANON_CELL         /* CSS 2.1 §17.2.1's anonymous cell in `element`'s sequence that holds `member` */
} UvCbBox;

/* THE TAG IS WHICH EDGE AS WELL AS WHICH BOX, WHICH §10.1's FOURTH CASE IS WHAT MAKES LOAD-BEARING. Every
   case above the fourth names a CONTENT edge, so for as long as those were the only answers a bare element
   named the rectangle completely and the tag only had to separate the wrapper from a principal box. The
   fourth case names the PADDING edge of its ancestor in the section's own words, so the same element now
   stands for two different rectangles depending on the case that produced it — and the difference is exactly
   that ancestor's border, which is a real number on any bordered box. A view that reads `element` without
   reading `box` is therefore not approximate, it is wrong by a length the page chose. */
typedef struct {
    UvCbBox box;
    lxb_dom_element_t *element;   /* NULL exactly for UV_CB_INITIAL and UV_CB_VIEWPORT, whose rectangles are
                                     no element's box */
    lxb_dom_node_t *member;       /* UV_CB_ANON_CELL's member of `element`'s sequence, as box_tree.h's position
                                     node, that the box is in; NULL for every other tag */
} UvCb;

/* ---- css-position-3 §2.1 "Containing Blocks of Positioned Boxes": what establishes §10.1's third and fourth
   rectangles. §2.1's Notes list the properties and end in an ellipsis: "Properties that can cause a box to
   establish an absolute positioning containing block include position, transform, will-change, contain…", and
   the same without `position` for a fixed positioning containing block. Each row is one such property and the
   module that says so. ------------------------------------------------------------------------------------- */
typedef struct {
    const char *name;
    bool fixed;                            /* it establishes a fixed positioning containing block as well */
    bool (*could)(lxb_dom_element_t *el); /* some non-initial value would, on this element */
    bool (*does)(lxb_dom_element_t *el);  /* its computed value does */
} UvCbProperty;

static bool uv_cb_any(lxb_dom_element_t *el)
{
    (void)el;
    return true;
}

/* css-position-3 §2: a box whose `position` is not `static` establishes an absolute positioning containing
   block. */
static bool uv_cb_positioned(lxb_dom_element_t *el)
{
    return !css_computed_keyword_is(el, "position", CSS_KEYWORD_STATIC);
}

/* css-contain-2 §3.3 "Layout Containment" and §3.5 "Paint Containment": each box "establishes an absolute
   positioning containing block and a fixed positioning containing block". */
static bool uv_cb_contained(lxb_dom_element_t *el)
{
    return containment_layout(el) || containment_paint(el);
}

/* filter-effects-1 §5 "Graphic filters: the filter property": "A value other than none for the filter property
   results in the creation of a containing block for absolute and fixed positioned descendants unless the element
   it applies to is document root element in the current browsing context"; filter-effects-2 §2 "Backdrop
   filters: the backdrop-filter property" states the same of `backdrop-filter`. */
static bool uv_cb_not_root(lxb_dom_element_t *el)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(el);

    return !(n->parent != NULL && n->parent->type == LXB_DOM_NODE_TYPE_DOCUMENT);
}

static bool uv_cb_filter(lxb_dom_element_t *el)
{
    return uv_cb_not_root(el) && !css_computed_filter_is_none(el, "filter");
}

static bool uv_cb_backdrop_filter(lxb_dom_element_t *el)
{
    return uv_cb_not_root(el) && !css_computed_filter_is_none(el, "backdrop-filter");
}

/* css-transforms-1 §2 "The Transform Rendering Model" for `transform`, and css-transforms-2's three individual
   transforms (§5 "Individual Transform Properties: the translate, scale, and rotate properties": every value
   but `none` creates "a stacking context and containing block for all descendants"), §7 "The transform-style
   Property" (`preserve-3d` "on a transformable element") and §8 "The perspective Property" ("just like the
   transform property does"). The transform, transform-style and perspective rows answer one fact,
   core/css/css_transform.h's; each keeps its own row for will-change, which names the property. */
static const UvCbProperty UV_CB_PROPERTIES[] = {
    { "position",        false, uv_cb_any,                              uv_cb_positioned },
    { "transform",       true,  css_transform_is_css_box_transformable, css_transform_creates_context },
    { "contain",         true,  containment_layout_paint_applies,       uv_cb_contained },
    { "translate",       true,  css_transform_is_css_box_transformable, css_transform_creates_context },
    { "rotate",          true,  css_transform_is_css_box_transformable, css_transform_creates_context },
    { "scale",           true,  css_transform_is_css_box_transformable, css_transform_creates_context },
    { "transform-style", true,  css_transform_is_css_box_transformable, css_transform_creates_context },
    { "perspective",     true,  css_transform_is_css_box_transformable, css_transform_creates_context },
    { "filter",          true,  uv_cb_not_root,                         uv_cb_filter },
    { "backdrop-filter", true,  uv_cb_not_root,                         uv_cb_backdrop_filter },
};

/* Whether `anc` establishes css-position-3 §2.1's absolute (`fixed` false) or fixed positioning containing
   block. css-will-change-1 §2 "Hinting at Future Behavior: the will-change property" makes a named property
   count as set: "If any non-initial value of a property would cause the element to generate a containing block
   for absolutely positioned elements, specifying that property in will-change must cause the element to
   generate a containing block for absolutely positioned elements", and the same for fixed ones. */
static bool uv_establishes_positioning_cb(lxb_dom_element_t *anc, bool fixed)
{
    size_t i;

    for (i = 0; i < COUNTOF(UV_CB_PROPERTIES); i++) {
        const UvCbProperty *p = &UV_CB_PROPERTIES[i];

        if (fixed && !p->fixed) continue;
        if (css_computed_will_change_names(anc, p->name) && p->could(anc)) return true;
        if (p->does(anc)) return true;
    }
    return false;
}

bool used_value_establishes_positioning_cb(lxb_dom_element_t *el, bool fixed)
{
    DCHECK(el != NULL, "css-position-3 §2.1's establishment question was asked of no element");
    return uv_establishes_positioning_cb(el, fixed);
}

static bool uv_establishes_abspos_cb(lxb_dom_element_t *anc)
{
    return uv_establishes_positioning_cb(anc, false);
}

static bool uv_establishes_fixedpos_cb(lxb_dom_element_t *anc)
{
    return uv_establishes_positioning_cb(anc, true);
}

/* §10.1's four cases, in the spec's own order, answering the BOX whose CONTENT EDGE is the rectangle. Each
   case this component cannot answer crashes naming ITS case and not the neighbouring one, because they are
   missing for different reasons — and the SECOND case, which this component does answer, has crash arms of its
   own for the same reason one level down: an ancestor that is not a block container box is not one missing
   algorithm, it is four different ones and two sentences from other modules. */
static UvCb uv_cb(lxb_dom_element_t *el)
{
    lxb_dom_node_t *n, *a;
    UvCb r;
    /* §17.2.1 Anonymous table objects' MISPARENTING RULE IS ASKED OF THE SUBJECT, ONCE, BEFORE THE WALK. A
       caption is the one box whose containing block is not its nearest block container ancestor's content
       edge, and the section states exactly which ancestor decides: "A row group box, 'table-column-group' box,
       or 'table-caption' box is misparented if its parent is neither a 'table' box nor an 'inline-table'
       box." So the FIRST ancestor that generates a box either generates a table box — and this caption is in
       that table's §17.4 wrapper — or it does not, and §17.2.1's third stage has generated an anonymous
       'table' box around the caption that no element names. Both answers are decided at that one ancestor,
       which is why the flag is read there and nowhere else in the loop. */
    bool caption = uv_table_box_kind(el) == TABLE_BOX_CAPTION;
    /* Whether the box the walk has just come up from is an internal table box (§17.2.1's defined term). While
       it is, a row or row-group ancestor is not a block container and §10.1 passes it, and the table box above
       them is inside its §17.4 wrapper, which is the block container. A box with no box (`contents`) keeps the
       flag; any other box clears it. */
    bool from_internal = table_box_kind_is_internal(uv_table_box_kind(el));
    /* The nearest node on the climb that generates a box: the member of the next box ancestor's sequence the
       subject is in, which names the anonymous cell an ancestor table part wraps it in. */
    lxb_dom_node_t *last_box;
    bool fixed;
    char nbuf[160], abuf[160];

    r.box = UV_CB_INITIAL;
    r.element = NULL;
    r.member = NULL;
    DCHECK(el != NULL, "§10.1's containing block was asked for with no element");
    n = lxb_dom_interface_node(el);
    last_box = n;
    if (uv_is_root(n)) return r;
    /* §10.1's THIRD case, SUPERSEDED BY css-position-3 §2.1 AND ANSWERED THROUGH IT RATHER THAN THROUGH THE
       SENTENCE IT REPLACES. CSS 2.1 says a fixed box's containing block "is established by the viewport in
       the case of continuous media" full stop; css-position-3 §2.1 "Containing Blocks of Positioned Boxes"
       puts an ancestor search in front of that — "The containing block is established by the nearest ancestor
       box that establishes an fixed positioning containing block", and only "If no ancestor establishes one"
       is it "the initial fixed containing block: in continuous media, the layout viewport". The search is the
       fourth case's walk below over §2.1's FIXED list, which names "transform, will-change, contain…" and
       pointedly NOT `position` (`uv_establishes_fixedpos_cb`), with the viewport as its fallback.
       IT IS ITS OWN TAG AND NOT `UV_CB_INITIAL`, AND THE VIEW THAT PLACES A BOX IS THE ONE THAT USES THE
       DISTINCTION — core/layout/flow_position.c's `fp_abs_cb_leading`, which answers the SCROLL POSITION for
       this tag and the canvas origin for the other, and then applies §10.3.7's own exception by answering the
       canvas origin for BOTH when the rectangle asked for is the static position's. This clause used to say
       no view used it yet. §10.1's first case is a rectangle "anchored at the canvas origin" and
       css-position-3 §2.1's is "the layout viewport (whose size matches the dynamic viewport size); as a
       result, fixed boxes do not move when the document is scrolled" — the same DIMENSIONS and a different
       ORIGIN, and CSS 2.1 §10.3.7 says outright that they are two rectangles by excepting one of them: "For
       the purposes of calculating the static position, the containing block of fixed positioned elements is
       the initial containing block instead of the viewport." Merging the two tags would make that exception
       unspellable and would place every fixed box by the scroll offset it is defined not to move with. */
    fixed = css_computed_keyword_is(el, "position", CSS_KEYWORD_FIXED);
    if (fixed) r.box = UV_CB_VIEWPORT;
    /* §10.1's FOURTH case: "If the element has 'position: absolute', the containing block is established by
       the nearest ancestor with a 'position' of 'absolute', 'relative' or 'fixed'", and css-position-3 §2.1
       restates the same walk over the wider set `uv_establishes_abspos_cb` reads. "If there is no such
       ancestor, the containing block is the initial containing block" is the loop falling out, which is why
       `r` is left at the value it was initialised to rather than re-assigned — §10.1's first case and this
       fallback are the SAME rectangle, and the section says so in those words.
       THE ANCESTOR IS A BOX AND NOT MERELY AN ELEMENT, so the two values that generate none are decided
       BEFORE the establishment question rather than after it: css-display-3 §2.5 Box Generation: the none and
       contents keywords gives `contents` no box ("The element itself does not generate any boxes, but its
       children and pseudo-elements still generate boxes and text sequences as normal"), so such an element
       cannot establish a containing block whatever its `position` computes to and the walk steps over it;
       and `none` gives the element AND ITS DESCENDANTS none, which takes the SUBJECT's box with it and is
       therefore a question with no subject rather than a rectangle to find. */
    if (fixed || css_computed_keyword_is(el, "position", CSS_KEYWORD_ABSOLUTE)) {
        for (a = flat_tree_parent(n); a != NULL && a->type == LXB_DOM_NODE_TYPE_ELEMENT; a = flat_tree_parent(a)) {
            lxb_dom_element_t *anc = lxb_dom_interface_element(a);
            CssDisplay d = css_computed_display(anc);
            bool none = css_display_is_box(d, CSS_KEYWORD_NONE);
            bool contents = css_display_is_box(d, CSS_KEYWORD_CONTENTS);
            bool inline_box = css_display_spells(d, CSS_KEYWORD_INLINE);
            bool table = uv_display_is_table(d);

            if (none)
                DFAILF("%s, whose ancestor %s generates no box: "
                      "§10.1's FOURTH case walked up to an ancestor whose computed `display` is `none`, and "
                      "css-display-3 §2.5 Box Generation: the none and contents keywords states what that "
                      "means for everything below it — \"The element and its descendants generate no boxes "
                      "or text sequences\" — so this absolutely positioned element has no box either. That "
                      "is not a missing algorithm: §10.1 has no SUBJECT here, and a rectangle returned for "
                      "it would be a containing block for a box that does not exist. THE ANSWER IS CSSOM §9 "
                      "Resolved Values' computed-value escape over core/dom/element_view.h's "
                      "`element_view_has_box`, taken at the RESOLVED-VALUE entry before §10 is asked at all "
                      "— the same escape the second case's own `none` arm names and the same one `uv_icb` "
                      "above states in full",
                      box_subject(el, nbuf, sizeof nbuf), box_subject(anc, abuf, sizeof abuf));
            if (contents) continue;
            if (!(fixed ? uv_establishes_fixedpos_cb(anc) : uv_establishes_abspos_cb(anc))) continue;
            if (inline_box) {
                r.box = UV_CB_POSITIONED_INLINE;
                r.element = anc;
                return r;
            }
            /* css-tables-3 §4.2 "With a table-internal as containing block": a cell's is "the area that would
               be assigned to the box during layout", "not including borders and paddings as appropriate", which
               Chrome 155 measures as the padding box of the cell stretched to its row (fixture/insetpct.h). */
            if (table && table_box_kind(d) != TABLE_BOX_CELL)
                DFAILF("%s: its nearest positioned ancestor %s generates a table box, whose containing block is "
                       "CSS 2 §17.4's wrapper's padding edge (UV_CB_TABLE_WRAPPER), or a table-internal box other "
                       "than a cell, whose css-tables-3 §4.2 area is its §3.11 placement. BUILD that rectangle",
                       box_subject(el, nbuf, sizeof nbuf), box_subject(anc, abuf, sizeof abuf));
            r.box = UV_CB_POSITIONED_PADDING;
            r.element = anc;
            return r;
        }
        return r;
    }
    /* §10.1's SECOND case: "For other elements, if the element's position is 'relative' or 'static', the
       containing block is formed by the CONTENT EDGE of the nearest BLOCK CONTAINER ANCESTOR BOX."
       "NEAREST" IS A SEARCH AND NOT A TEST ON THE PARENT, and §10.1's own worked example is what makes that
       checkable without a layout. For `<P id="p2">This is text <EM id="em1"> in the <STRONG id="strong1">
       second</STRONG> paragraph.</EM></P>` the section's table of containing blocks gives BOTH `em1` and
       `strong1` the block established by `p2` — so the walk steps straight OVER the inline `em1` rather than
       stopping at it, and an inline ancestor is not a case this component is missing. §10.1's inline exception
       ("the bounding box around the padding boxes of the first and the last inline boxes generated for that
       element") is written in the FOURTH case, about the nearest POSITIONED ancestor of a `position: absolute`
       box, and reading it into the second case is what used to make an ordinary `<label><input></label>`
       unanswerable here. AND THE BOX THE STEP LANDS ON IS THE RIGHT ONE EVEN WHERE AN ANONYMOUS BOX SITS
       BETWEEN, which is the one way this could have been a silent wrong answer rather than a crash. CSS 2
       §9.2.1.1 Anonymous block boxes covers both shapes: where the inline holds only inline content its run is
       wrapped in an anonymous block box whose "Non-inherited properties have their initial value ... the
       margins will be 0", and whose last paragraph says such a box "[is] ignored when resolving percentage
       values that would refer to it: the closest non-anonymous ancestor box is used instead"; and where the
       inline holds an in-flow BLOCK-LEVEL box, "the inline box ... are broken around the block-level box ...
       and the block-level box becomes a SIBLING of those anonymous boxes" — a sibling inside the same block
       container this walk returns. Either way the content edge is the one below.
       WHICH ANCESTORS ARE STEPPED OVER AND WHICH CRASH IS DECIDED PER `display`, NEVER BY AN `else`, because
       the ancestors that are not block container boxes are not one problem. Two of them ARE this case's answer
       by another module's own sentence, two need a box the ELEMENT tree does not name, and one has no subject
       at all — and an `else` here would return a rectangle for every one of them. */
    for (a = flat_tree_parent(n); a != NULL && a->type == LXB_DOM_NODE_TYPE_ELEMENT; a = flat_tree_parent(a)) {
        lxb_dom_element_t *anc = lxb_dom_interface_element(a);
        CssDisplay d = css_computed_display(anc);
        bool container = block_flow_display_is_block_container(d);
        /* css-flexbox-1 §3 "Flex Containers: the flex and inline-flex display values" — "Flex containers form a
           containing block for their contents exactly like block containers do. [CSS2]" That is an ELEMENT's
           content edge, stated in the module's own words, so a flex container IS this case's answer even
           though CSS 2 §9.2.1 does not call it a block container box; §3 defines the pair as one container
           differing only in outer display type, so both spellings answer. css-grid-1 §5.1 says the OPPOSITE
           of a grid container, which is why the two are split here rather than sharing
           `uv_display_is_flex_or_grid`'s single predicate — that predicate answers
           `is this box a flex or grid CONTAINER`, a question with one answer, and this is a question with two. */
        bool flex = css_display_spells(d, CSS_KEYWORD_FLEX) || css_display_spells(d, CSS_KEYWORD_INLINE_FLEX);
        bool grid = css_display_spells(d, CSS_KEYWORD_GRID) || css_display_spells(d, CSS_KEYWORD_INLINE_GRID);
        /* `table-cell` and `table-caption` are block containers (CSS 2 §9.2.1: "non-replaced inline blocks and
           non-replaced table cells are block containers but not block-level boxes") and are returned above, so
           what reaches the table arm is only the table box and the row/column machinery. */
        bool table = uv_display_is_table(d);
        /* §17.2.1's misparenting rule is written over a 'table' or 'inline-table' PARENT specifically, not
           over "a table box" loosely, so the test is core/layout/table_box.h's own two-value predicate. */
        bool anc_table_box = table_box_kind_generates_table_box(table_box_kind(d));
        bool none = css_display_is_box(d, CSS_KEYWORD_NONE);
        /* THE TWO VALUES THE WALK STEPS OVER, for two different reasons that both end in "this ancestor is not
           the box §10.1 is asking about". css-display-3 §2.5 Box Generation: the none and contents keywords
           gives `contents` no box at all ("The element itself does not generate any boxes, but its children
           and pseudo-elements still generate boxes and text sequences as normal"), and §10.1 asks which BOX
           the rectangle is the content edge of; `inline` generates a box and it is simply not a block
           container one, which the section's own example above resolves. */
        bool contents = css_display_is_box(d, CSS_KEYWORD_CONTENTS);
        bool step_over = contents || css_display_spells(d, CSS_KEYWORD_INLINE);

        /* §17.4's WRAPPER, WHICH IS THE ONE BOX THIS WALK ANSWERS THAT IS NOT AN ANCESTOR ELEMENT'S PRINCIPAL
           ONE. §17.2.1 Anonymous table objects decides it at the caption's own box parent and nowhere else —
           "A row group box, 'table-column-group' box, or 'table-caption' box is misparented if its parent is
           neither a 'table' box nor an 'inline-table' box" — so this test runs at the FIRST ancestor that
           generates a box and never again. `contents` is skipped because css-display-3 §2.5 Box Generation:
           the none and contents keywords gives it no box at all, so the caption's box parent is further up;
           `inline` is NOT skipped here even though the ordinary walk steps over it, because §17.2.1's own
           parenthesis makes an inline parent a MISPARENTING with its own answer ("If C's parent is an 'inline'
           box, then T must be an 'inline-table' box").
           THE TABLE ELEMENT ITSELF IS NOT GIVEN ITS OWN WRAPPER HERE, AND THAT IS §17.4's SENTENCE RATHER
           THAN AN OMISSION: "Percentages on 'width' and 'height' on the table are relative to the table
           wrapper box's containing block, not the table wrapper box itself." The wrapper's containing block is
           what this walk already returns for a table element — it starts at the table's parent — so a reader
           who "fixes" that by returning the wrapper for its own table would resolve every table percentage
           against the box the table box is inside, which is the one rectangle §17.4 rules out by name. */
        if (caption && !contents && !none) {
            if (anc_table_box) {
                r.box = UV_CB_TABLE_WRAPPER;
                r.element = anc;
                return r;
            }
            /* §17.2.1's third stage generates an anonymous table around a misparented caption. */
            r.box = UV_CB_ANON_TABLE_WRAPPER;
            r.element = anc;
            return r;
        }
        /* An internal box whose box parent chain reaches a box that is neither a table box nor a row or column
           machinery box is inside the anonymous table §17.2.1's third stage generates in that box's sequence. */
        if (from_internal && !contents && !none && !anc_table_box &&
            !(table && table_box_kind_is_internal(table_box_kind(d)) && table_box_kind(d) != TABLE_BOX_CELL)) {
            r.box = UV_CB_ANON_TABLE_WRAPPER;
            r.element = anc;
            return r;
        }
        if (container || flex) {
            r.box = UV_CB_PRINCIPAL;
            r.element = anc;
            return r;
        }
        /* §10.1's second case over an internal table box: "the content edge of the nearest block container
           ancestor box". Rows and row groups are not block containers (CSS 2 §9.2.1 names only "non-replaced
           table cells" among table boxes), so the walk passes them. The table element generates two boxes,
           and §17.4 makes the outer one a block container: "The table wrapper box is a block box if the table
           is block-level, and an inline-block box if the table is inline-level. The table wrapper box
           establishes a block formatting context." So that wrapper is the answer. */
        if (from_internal && anc_table_box) {
            r.box = UV_CB_TABLE_WRAPPER;
            r.element = anc;
            return r;
        }
        if (from_internal && table && !none &&
            table_box_kind_is_internal(table_box_kind(d)))
            continue;
        if (none)
            DFAILF("%s, whose ancestor %s generates no box: "
                  "§10.1's second case walked up to an ancestor whose computed `display` is `none`, and "
                  "css-display-3 §2.5 Box Generation: the none and contents keywords states what that means "
                  "for everything below it — \"The element and its descendants generate no boxes or text "
                  "sequences\" — so this element has no box either. That is not a missing algorithm: §10.1 has "
                  "no SUBJECT here, and a rectangle returned for it would be a containing block for a box that "
                  "does not exist. THE ANSWER IS CSSOM §9 Resolved Values' computed-value escape over "
                  "core/dom/element_view.h's `element_view_has_box`, taken at the RESOLVED-VALUE entry before "
                  "§10 is asked at all — the same escape `uv_icb` above names in full. A caller INSIDE layout "
                  "that reached here is that predicate and its own has-a-box test having come apart, since "
                  "every layout walk in this engine descends only through boxes that exist",
                  box_subject(el, nbuf, sizeof nbuf), box_subject(anc, abuf, sizeof abuf));
        /* CSS 2.1 §17.2.1's second stage wraps a box a table, row group or row does not: "If a child C of a
           'table-row' box is not a 'table-cell', then generate an anonymous 'table-cell' box around C and all
           consecutive siblings of C that are not 'table-cell' boxes", a table or row group generating an
           anonymous row around it first. That cell is a block container (CSS 2 §9.2.1), the nearest one, and
           no element names it, so the answer is the cell holding the member of `anc`'s sequence this box is
           in. A column's or column group's child generates no box (the first stage's first two rules). */
        if (table) {
            TableBoxKind ak = table_box_kind(d);

            if (!table_box_kind_is_tabular_container(ak))
                DFAILF("%s, whose ancestor %s is a column or column group: CSS 2.1 §17.2.1's first stage treats "
                       "this box \"as if it had 'display: none'\", so §10.1 has no subject",
                       box_subject(el, nbuf, sizeof nbuf), box_subject(anc, abuf, sizeof abuf));
            DCHECK(box_tree_parent(box_tree_child_of_node(last_box)) == anc,
                   "§10.1's walk reached a table part whose sequence does not hold the box it climbed from");
            r.box = UV_CB_ANON_CELL;
            r.element = anc;
            r.member = last_box;
            return r;
        }
        /* css-grid-1 §3.3 "Grid Areas": "A grid item's grid area forms the containing block into which it is laid
           out." A grid container is not a block container (§5.1), and the walk reaches one only from its item. */
        if (grid) {
            DCHECKF(box_tree_parent(box_tree_child_of_node(n)) == anc,
                    "%s reached the grid container %s without being its grid item; the walk stops at the first "
                    "ancestor that generates a box, so the two have come apart",
                    box_subject(el, nbuf, sizeof nbuf), box_subject(anc, abuf, sizeof abuf));
            r.box = UV_CB_GRID_AREA;
            r.element = anc;
            return r;
        }
        if (!step_over)
            DFAILF("%s, whose ancestor %s generates a box §10.1's second case cannot classify: "
                  "its computed `display` is not a BLOCK CONTAINER box (CSS 2 §9.2.1 Block-level elements and "
                  "block boxes), not a flex or grid container, not a table box, not `none`, and not one of the "
                  "two values this walk steps over. core/css/css_computed_value.c's css-display-3 §2.7 "
                  "Automatic Box Type Transformations blockification carries spellings this walk has never "
                  "been asked about — `run-in`, the four `ruby-*` values, a bare inner `flow`, and the "
                  "two-value `<display-outside> <display-inside>` syntax that file's own §2.7 crash names — "
                  "and each is a box type with a formatting context of its own. DECIDE THIS VALUE HERE, in the "
                  "same three-way shape the arms above have: it is a block container box (stop and return it), "
                  "a box §10.1 walks past because it is not one (continue), or a box whose OWN module owns the "
                  "rectangle (crash naming that module). An `else` that picked one of the three would answer "
                  "every future spelling the same way",
                  box_subject(el, nbuf, sizeof nbuf), box_subject(anc, abuf, sizeof abuf));
        if (!contents) {
            from_internal = false;
            last_box = a;
        }
        /* css-display-3 §2.8 The Root Element's Principal Box: "The root element's display type is always
           blockified", and "Additionally, a display of contents computes to block on the root element" — so
           the root is a block container however it was declared and the walk stops AT it, never over it. */
        DCHECKF(!uv_is_root(a),
               "%s: "
               "the containing-block walk stepped OVER the ROOT ELEMENT. css-display-3 §2.8 The Root Element's "
               "Principal Box forbids it twice — the root's display type \"is always blockified\", and a "
               "`display` of `contents` \"computes to block on the root element\" — so neither value this walk "
               "steps over can survive the cascade on a root. A root reaching this line is a computed-value "
               "rule that did not run",
               box_subject(anc, abuf, sizeof abuf));
    }
    DFAIL("the containing-block walk ran out of ancestors without finding a block container box. Every walk "
          "starts below the ROOT ELEMENT — §10.1's first case answers the root itself — and the root is a "
          "block container whatever it declares (CSS Display §2.8 blockifies it), so an element in a tree with "
          "a root cannot reach here. What can is an element whose ancestors do NOT reach a root element: a "
          "node in a DocumentFragment or a detached subtree, which has no box in any user agent and whose "
          "resolved value is CSSOM §9's computed value for the reason uv_icb above states in full");
    return r;
}

/* §10.1's ANSWER AS AN ELEMENT — the view used_value.h's contract is written over, and the one that has to
   REFUSE a box no element's principal box is. */
/* §10.1's FIRST, THIRD and FOURTH cases as the TAGGED BOX a positioned box's placement needs, which is the
   view the entry below refuses and names. It is the same walk and the same fact; what differs is that this
   return type carries WHICH EDGE, so a caller can compose an origin from it instead of taking a content edge
   off an element whose rectangle is its padding box. */
/* The rectangle follows Chromium over the editors' text. css-position-3 §2.1 "Containing Blocks of Positioned
   Boxes" forms it from "the start-most content edges (in both axes) of the first box fragment of the ancestor,
   and the end-most content edges of the end-most box fragment(s)"; Chrome 155.0.8059.84 takes PADDING edges
   (CSS 2.1 §10.1's "padding boxes") from the first fragment's start sides to the last fragment's end sides in
   the box's `direction`, and an inverted inline extent becomes zero at the start edge. Measured over a
   `padding: 5px 7px; border: 2px` span on one, two and four lines, `ltr` and `rtl`. A fragment is a border
   area, and its start or end border is on the first or last fragment only (CSS 2.2 §9.4.2), so the padding
   edge is that border width inside it. */
bool used_value_inline_cb_ask(lxb_dom_element_t *anc, lxb_dom_element_t **establishing, UsedValueInlineCb *out)
{
    LineBoxFragment *f = NULL;
    size_t n = 0;
    CssPx bw[4], start, end;
    bool rtl;
    char nbuf[160];

    DCHECKF(anc != NULL && establishing != NULL && out != NULL &&
                css_display_spells(css_computed_display(anc), CSS_KEYWORD_INLINE),
            "%s: css-position-3 §2.1 \"Containing Blocks of Positioned Boxes\"' inline-ancestor rectangle was "
            "asked of a box that is not an inline box",
            anc == NULL ? "(none)" : box_subject(anc, nbuf, sizeof nbuf));
    if (!line_box_inline_fragments_ask(anc, establishing, &f, &n)) return false;
    DCHECKF(n >= 1 && f != NULL, "%s: an inline box reported no fragment, which line_box.h's contract excludes",
            box_subject(anc, nbuf, sizeof nbuf));
    used_value_border_widths_px(anc, bw);   /* top, right, bottom, left */
    rtl = css_computed_keyword_is(anc, "direction", CSS_KEYWORD_RTL);
    start = rtl ? css_px_sub(f[0].inline_end, bw[1]) : css_px_add(f[0].inline_start, bw[3]);
    end = rtl ? css_px_add(f[n - 1].inline_start, bw[3]) : css_px_sub(f[n - 1].inline_end, bw[1]);
    end = rtl ? css_px_min(end, start) : css_px_max(end, start);
    out->left = rtl ? end : start;
    out->right = rtl ? start : end;
    out->top = css_px_add(f[0].block_start, bw[0]);
    out->bottom = css_px_max(out->top, css_px_sub(f[n - 1].block_end, bw[2]));
    free(f);
    return true;
}

/* `used_value_inline_cb_ask` inside a drive, for the extents §10.3.7 and §10.6.4 read. */
static UsedValueInlineCb uv_inline_cb(lxb_dom_element_t *anc)
{
    LayoutJobDrive d;
    UsedValueInlineCb r;
    lxb_dom_element_t *establishing = NULL;

    layout_job_drive_begin(&d);
    while (!used_value_inline_cb_ask(anc, &establishing, &r)) (void)block_flow_drive_deferred(&d);
    layout_job_drive_end(&d);
    return r;
}

UsedValueAbsCb used_value_abs_containing_block(lxb_dom_element_t *el, lxb_dom_element_t **element)
{
    UvCb cb;
    char nbuf[160];

    DCHECK(el != NULL && element != NULL,
           "§10.1's rectangle for an absolutely positioned box was asked for with no element or nowhere to "
           "report the ancestor");
    DCHECKF(uv_abs_positioned(el, uv_box_kind(el)),
           "%s: §10.1's THIRD and FOURTH cases are stated over a box whose computed `position` is `fixed` or "
           "`absolute`, and this box is neither — every other box's containing block is a CONTENT edge and "
           "`used_value_containing_block` is the view that names it",
           box_subject(el, nbuf, sizeof nbuf));
    cb = uv_cb(el);
    *element = cb.element;
    if (cb.box == UV_CB_VIEWPORT) return USED_VALUE_ABS_CB_VIEWPORT;
    if (cb.box == UV_CB_POSITIONED_PADDING) return USED_VALUE_ABS_CB_PADDING_EDGE;
    if (cb.box == UV_CB_POSITIONED_INLINE) return USED_VALUE_ABS_CB_INLINE;
    /* §10.1's FIRST case reaches an absolutely positioned box through its FOURTH case's last sentence — "if
       there is no such ancestor, the containing block is the initial containing block" — and through nothing
       else, because the root element is never absolutely positioned in a document whose root this walk can
       reach. Both spellings are the ICB and the tag says so once. */
    DCHECKF(cb.box == UV_CB_INITIAL,
           "%s: §10.1 gave an absolutely positioned box a rectangle that is neither the initial containing "
           "block, nor the viewport, nor a positioned ancestor's padding edge — the three the section defines "
           "for one. A CONTENT edge here is §10.1's second case having been taken for a box §9.3.1 removed "
           "from normal flow",
           box_subject(el, nbuf, sizeof nbuf));
    return USED_VALUE_ABS_CB_INITIAL;
}

lxb_dom_element_t *used_value_containing_block(lxb_dom_element_t *el)
{
    UvCb cb = uv_cb(el);
    char nbuf[160], abuf[160];

    /* §10.1's THIRD case has NO BOX AT ALL and its FOURTH case has one whose PADDING edge is the rectangle,
       and this entry's contract is a box's CONTENT edge — so both are refused here rather than answered with
       an element a caller would take the wrong edge of. That is not a hypothetical wrong answer: the two
       callers inside this directory both add `used_value_leading_edge_px` to what they get back, which is
       the border AND the padding, so a fourth-case ancestor returned bare would be measured from a rectangle
       inset by its own border on every side. A caller that wants the
       containing block chain's LINK rather than its rectangle asks `used_value_containing_block_link`. */
    if (cb.box == UV_CB_VIEWPORT)
        DFAILF("%s: §10.1's THIRD case — a `position: fixed` box's containing block — is the VIEWPORT, and "
              "this entry answers an ELEMENT'S OWN PRINCIPAL BOX. THE RECTANGLE IS NOT WHAT IS MISSING: "
              "`used_value_containing_block_width` answers it from the same walk, out of the viewport this "
              "document is presented in. Nor is the answer §10.1's FIRST case wearing another name, which is "
              "why this is a crash and not a NULL — css-position-3 §2.1 \"Containing Blocks of Positioned "
              "Boxes\" makes the initial fixed containing block \"the layout viewport … as a result, fixed "
              "boxes do not move when the document is scrolled\", while §10.1's first case is \"anchored at "
              "the canvas origin\", and CSS 2.1 §10.3.7 \"Absolutely positioned, non-replaced elements\" "
              "distinguishes them by name: \"the containing block of fixed positioned elements is the "
              "initial containing block instead of the viewport\". A caller wanting an ORIGIN needs that "
              "difference and a NULL would spend it",
              box_subject(el, nbuf, sizeof nbuf));
    if (cb.box == UV_CB_POSITIONED_PADDING || cb.box == UV_CB_POSITIONED_INLINE)
        DFAILF("%s: §10.1's FOURTH case — an absolutely positioned box's containing block — is formed by "
              "\"the padding edge of\" %s, and this entry answers a box's CONTENT EDGE. THE RECTANGLE IS "
              "NOT WHAT IS MISSING and a caller that wanted only its width or its `direction` already has "
              "it: `used_value_containing_block_width` composes that ancestor's padding box from the same "
              "walk. WHAT THIS ENTRY CANNOT SAY IS WHICH EDGE, because its return type carries only the "
              "element. A caller that wants the chain's link is `used_value_containing_block_link`'s",
              box_subject(el, nbuf, sizeof nbuf), box_subject(cb.element, abuf, sizeof abuf));
    if (cb.box == UV_CB_TABLE_WRAPPER)
        DFAILF("%s: §10.1's containing block for this box is CSS 2 §17.4 Tables in the visual formatting "
              "model's TABLE WRAPPER BOX around %s, and this entry answers an ELEMENT'S OWN PRINCIPAL BOX. "
              "THE RECTANGLE IS NOT WHAT IS MISSING and a caller that wanted only its width or its "
              "`direction` already has it — §17.4 gives the width outright (\"The width of the table wrapper "
              "box is the border-edge width of the table box inside it, as described by section 17.5.2\") and "
              "`used_value_containing_block_width` composes it. WHAT IS MISSING IS THE WRAPPER'S OWN CHILD "
              "BOX LIST, which is what every caller of THIS entry wants: §17.4 says it \"contains the table "
              "box itself and any caption boxes (in document order)\", and that list is not the table "
              "element's DOM children — the captions are, the table box is the SAME element wearing its other "
              "box, and the rows are not in it at all. So core/layout/block_flow.c's §9.4.1 stack cannot "
              "iterate it with `bf_element_child` and core/layout/flow_position.c cannot place inside it (a "
              "caller that wants the chain's link is `used_value_containing_block_link`'s). BUILD THAT "
              "BOX LIST as the thing §9.4.1's walk iterates — it is the same box-tree step §9.2.1.1 Anonymous "
              "block boxes' runs and css-display-3 §2.5 Box Generation: the none and contents keywords' "
              "`contents` splice both need, and core/layout/block_flow.c's own crashes ask for all three",
              box_subject(el, nbuf, sizeof nbuf), box_subject(cb.element, abuf, sizeof abuf));
    if (cb.box == UV_CB_ANON_TABLE_WRAPPER)
        DFAILF("%s: its containing block is the wrapper of CSS 2.1 §17.2.1's anonymous table in %s, which no "
               "element's principal box is",
               box_subject(el, nbuf, sizeof nbuf), box_subject(cb.element, abuf, sizeof abuf));
    if (cb.box == UV_CB_GRID_AREA)
        DFAILF("%s: its containing block is css-grid-1 §3.3's grid area inside %s, which is no element's content "
               "edge. A caller placing a grid item asks core/layout/grid_track.h's `grid_item_area_origin_ask`",
               box_subject(el, nbuf, sizeof nbuf), box_subject(cb.element, abuf, sizeof abuf));
    if (cb.box == UV_CB_ANON_CELL)
        DFAILF("%s: its containing block is CSS 2.1 §17.2.1's anonymous cell in %s, which is no element's "
               "principal box. BUILD the caller's question over the cell (core/layout/table_grid.h's TableGridCell)",
               box_subject(el, nbuf, sizeof nbuf), box_subject(cb.element, abuf, sizeof abuf));
    return cb.element;
}

/* Whether the rectangle a percentage or stretch-fit width of `el` resolves against is definite. */
static bool uv_cb_width_is_definite(lxb_dom_element_t *el)
{
    UvCb cb = uv_cb(el);

    switch (cb.box) {
    case UV_CB_INITIAL:
    case UV_CB_VIEWPORT:
    case UV_CB_POSITIONED_PADDING:
    case UV_CB_POSITIONED_INLINE:
        /* The initial containing block is definite, and an absolutely positioned box's containing block is
           definite with respect to it. */
        return true;
    case UV_CB_PRINCIPAL:
        return used_value_width_is_definite(cb.element);
    case UV_CB_TABLE_WRAPPER:
    case UV_CB_ANON_TABLE_WRAPPER:
    case UV_CB_GRID_AREA:
    case UV_CB_ANON_CELL:
        /* A caption's wrapper is as wide as its table, a grid area is its tracks' sizing and a cell its columns':
           content-based. */
        return false;
    }
    DFAIL("§10.1's containing block took a case `UvCbBox` does not enumerate");
    return false;
}

bool used_value_width_is_definite(lxb_dom_element_t *el)
{
    UvBox kind = uv_box_kind(el);
    CssLength w = css_computed_length(el, "width");
    char nbuf[160];

    DCHECKF(kind != UV_BOX_INLINE, "%s: definiteness was asked of an inline box's width, which `width` does "
                                   "not apply to (CSS 2.1 §10.3.1)", box_subject(el, nbuf, sizeof nbuf));
    switch (w.kind) {
    case CSS_LENGTH_ABSOLUTE:
        return true;
    case CSS_LENGTH_PERCENTAGE:
    case CSS_LENGTH_CALCULATED:
        return uv_cb_width_is_definite(el);
    case CSS_LENGTH_KEYWORD:
        break;
    }
    /* css-sizing-3 §3.2's intrinsic keywords size the box to its content, which is the shrink-to-fit answer
       below: not definite. */
    if (uv_len_is_intrinsic_keyword(w)) return false;
    DCHECKF(w.kind == CSS_LENGTH_KEYWORD && w.keyword == CSS_KEYWORD_AUTO,
            "%s: definiteness was asked of a width whose computed keyword is not `auto` or an intrinsic keyword; "
            "css-sizing-3 §3.2's `stretch` is refused where the width is used", box_subject(el, nbuf, sizeof nbuf));
    switch (kind) {
    case UV_BOX_BLOCK_FLOW:
        /* CSS 2.1 §10.3.3's stretch-fit width: definite over a definite containing block. */
        return uv_cb_width_is_definite(el);
    case UV_BOX_ABS:
        /* §10.3.7: with both insets stated the width is solved from the containing block, else it shrinks to
           fit. */
        return !css_computed_length_is(el, "left", CSS_KEYWORD_AUTO) &&
               !css_computed_length_is(el, "right", CSS_KEYWORD_AUTO);
    case UV_BOX_FLOAT:
    case UV_BOX_INLINE_BLOCK:
    case UV_BOX_INLINE_FLEX_GRID:
    case UV_BOX_TABLE:
        return false;
    case UV_BOX_ITEM:
        /* Named residual. Not covered: css-flexbox-1 §9.8 "Definite and Indefinite Sizes"' rules that make a
           flex item's stretched cross size or post-flexing main size definite, and a grid item's stretched
           size in a definite grid area; such an item counts as indefinite. Next: those rules over the
           container's own definiteness. Absence shows as a multi-line container inside such an item not
           stretching its lines to its width. */
        return false;
    case UV_BOX_INLINE:
        break;
    }
    return false;
}

UsedValueCbLink used_value_containing_block_link(lxb_dom_element_t *el)
{
    UvCb cb = uv_cb(el);
    UsedValueCbLink l;
    char nbuf[160];

    if (cb.box == UV_CB_VIEWPORT)
        DFAILF("%s: §10.1's THIRD case — a `position: fixed` box's containing block — is the VIEWPORT, which "
              "is no element's box, so the containing block chain's next link is not an element and is not "
              "§10.1's first case either (css-position-3 §2.1 \"Containing Blocks of Positioned Boxes\" "
              "anchors it to the layout viewport, which does not move when the document scrolls). Decide what "
              "INTERSECTION OBSERVER §3.2.7 step 3 does at that link and give it a tag of its own",
              box_subject(el, nbuf, sizeof nbuf));
    /* An anonymous cell names no element, and as an internal table box its own containing block is its table's
       §17.4 wrapper (`uv_cb`'s internal arm), so the chain's next named link is that wrapper: the table
       element's, or an anonymous table's in its container's sequence, which the wrapper arms name by that
       container. */
    if (cb.box == UV_CB_ANON_CELL) {
        TableRef t = table_box_kind_generates_table_box(uv_table_box_kind(cb.element))
                         ? table_ref_of_element(cb.element)
                         : table_box_table_of(cb.element);

        l.element = t.element != NULL ? t.element : t.container;
        l.table_wrapper = t.element != NULL;
        return l;
    }
    l.element = cb.element;
    l.table_wrapper = cb.box == UV_CB_TABLE_WRAPPER;
    return l;
}

/* The wrapper arms of the views below size a CAPTION, the box §17.4 places in the wrapper beside the table box.
   An internal table box also has the wrapper as its §10.1 containing block, but the table sizes and places it:
   css-tables-3 §3.8 resolves a cell's, column's or column group's percentage width as a "percentage
   contribution" against the table, and §3.11 positions every internal box. A percentage or offset of an
   internal box resolved against the wrapper is therefore the wrong algorithm, and asserted at each arm. */
#define UV_WRAPPER_SUBJECT_IS_NOT_INTERNAL(el_, question_)                                                     \
    do {                                                                                                     \
        char wbuf_[160];                                                                                     \
        DCHECKF(!table_box_kind_is_internal(uv_table_box_kind(el_)),                                         \
                "%s is an internal table box, and its §10.1 containing block (its table's §17.4 wrapper) "   \
                "was asked for %s. css-tables-3 §3.8 sizes an internal box against the table and §3.11 "     \
                "places it, so the caller should be asking the table algorithm (core/layout/table_width.h)", \
                box_subject(el_, wbuf_, sizeof wbuf_), question_);                                           \
    } while (0)

lxb_dom_element_t *used_value_stacking_container(lxb_dom_element_t *el)
{
    UvCb cb = uv_cb(el);
    char nbuf[160];

    DCHECKF((cb.box == UV_CB_PRINCIPAL || cb.box == UV_CB_TABLE_WRAPPER || cb.box == UV_CB_ANON_TABLE_WRAPPER) &&
                cb.element != NULL,
            "%s: §9.4.1's stack was asked for a box whose containing block is §10.1's first, third or fourth "
            "case, or a grid area, which no stack holds; the caller places those boxes through their own sections",
            box_subject(el, nbuf, sizeof nbuf));
    if (cb.box == UV_CB_TABLE_WRAPPER || cb.box == UV_CB_ANON_TABLE_WRAPPER)
        UV_WRAPPER_SUBJECT_IS_NOT_INTERNAL(el, "§9.4.1's stack");
    return cb.element;
}

/* TWO RECORDED EXAMPLES, COMPARED FOR AN ASSERTION AND FOR NOTHING ELSE — the same private comparison
   core/layout/flow_placement.c and core/layout/flow_position.c each hold, written here a third time rather
   than exported for the reason both of them give: a public equality over a `CssPx` is a predicate a caller
   can branch on, and §Solver-half forbids a C branch on a concolic's EXAMPLE because it deletes the arm the
   other world takes. Inside a `DCHECK` there is no arm to delete. NaN equals itself here, because two runs
   of one derivation that both produced NaN agree. */
static bool uv_same_example(CssPx a, CssPx b)
{
    return a.px == b.px || (a.px != a.px && b.px != b.px);
}

/* §10.1's ARM DISPATCH, RE-READ FROM THE CASCADE FOR AN ASSERTION AND FOR NOTHING ELSE — the check
   core/layout/flow_placement.h's §10.1 section is written around.
   IT RE-READS `uv_cb` AND NOT THE NUMBER, AND THAT SCOPE IS THE WHOLE OF WHAT IT CLAIMS. Re-deriving the
   width means the ancestor's content size, which is the ancestor's used `width`, which is the entry this is
   a check ON — and a check that recomputes through the checked entry is exponential in depth, which is the
   shape core/layout/flow_placement.h tells its reader to look for. What re-reads with no re-entry at all is
   WHICH ancestor §10.1 chose: `uv_cb` reaches computed `display` and `position` and the tree and reaches no
   used value on any arm, so this is a CASCADE-axis check — the one axis the pass's tree version is blind to
   — and it says nothing whatever about the number on the arms that name an element.
   §10.1's FIRST AND THIRD CASES ARE CHECKED BY THEIR NUMBER, because those two name no element at all: the
   rectangle is the viewport, `uv_icb` is one read that re-enters nothing, and the arm that recorded a NULL
   ancestor is therefore the one arm whose VALUE this can compare. */
static bool uv_cb_width_agrees(lxb_dom_element_t *el, const lxb_dom_element_t *cb, CssPx rec)
{
    UvCb now = uv_cb(el);

    if (now.box == UV_CB_INITIAL || now.box == UV_CB_VIEWPORT)
        return cb == NULL && uv_same_example(rec, uv_icb(el, false));
    return now.element == cb;
}

/* The grid container `el` is a grid item of, or NULL: css-grid-1 §6 "Grid Items"' in-flow child of a box whose
   `display` is `grid` or `inline-grid`, through the box tree's `contents` splice. A box-less element and an
   absolutely positioned one (§9) are no item. */
static lxb_dom_element_t *uv_grid_item_container(lxb_dom_element_t *el)
{
    CssDisplay own, pd;

    own = css_computed_display(el);
    if (own.kind == CSS_DISPLAY_BOX) return NULL;
    if (css_computed_keyword_is(el, "position", CSS_KEYWORD_ABSOLUTE) ||
        css_computed_keyword_is(el, "position", CSS_KEYWORD_FIXED))
        return NULL;
    if (!css_box_parent_display(lxb_dom_interface_node(el), &pd)) return NULL;
    if (!css_display_spells(pd, CSS_KEYWORD_GRID) && !css_display_spells(pd, CSS_KEYWORD_INLINE_GRID)) return NULL;
    return box_tree_parent(box_tree_child_of_node(lxb_dom_interface_node(el)));
}

/* Whether either of a grid item's margins on one axis computes to `auto`: css-grid-1 §10.2 "Aligning with auto
   margins" gives them the free space in its grid area. */
static bool uv_grid_item_has_auto_margin(lxb_dom_element_t *el, bool vertical)
{
    return css_computed_length_is(el, vertical ? "margin-top" : "margin-left", CSS_KEYWORD_AUTO) ||
           css_computed_length_is(el, vertical ? "margin-bottom" : "margin-right", CSS_KEYWORD_AUTO);
}

/* css-grid-1 §6.2 "Grid Item Sizing"'s partition of a grid item's self-alignment for an automatic size on one
   axis: `normal` and `stretch` take the stretch-fit size, and "all other values" size the item as fit-content.
   css-align-3 §6.1's `stretch` stretches only when "neither of its margins (in the appropriate axis) are auto",
   and `normal` sizes a non-replaced item "as for align-self: stretch", so an `auto` margin on the axis fits the
   content too. `auto` self-alignment is `container`'s `*-items`, whose `legacy` alone behaves as `normal`. One
   predicate for the sizes (`uv_grid_item_auto_width`, `uv_grid_item_auto_height`) and for the ask of their
   operands. */
static bool uv_grid_item_fits_content(lxb_dom_element_t *el, lxb_dom_element_t *container, bool vertical)
{
    CssAlign self = css_computed_align(el, vertical ? "align-self" : "justify-self");

    if (uv_grid_item_has_auto_margin(el, vertical)) return true;
    if (self.value == CSS_KEYWORD_AUTO) self = css_computed_align(container, vertical ? "align-items" : "justify-items");
    return !(self.value == CSS_KEYWORD_NORMAL || self.value == CSS_KEYWORD_STRETCH ||
             (self.value == CSS_KEYWORD_LEGACY && !self.legacy));
}

/* The used content width of CSS 2.1 §17.2.1's anonymous cell `cb` names (UV_CB_ANON_CELL), over the columns
   `uv_table_cell_used_width` reads an element cell's from. */
static CssPx uv_anon_cell_width(UvCb cb)
{
    TableRef table;
    TableGrid grid;
    TableUsedWidths widths;
    const TableGridCell *cell;
    CssPx w;
    char nbuf[160];

    table = table_box_kind_generates_table_box(uv_table_box_kind(cb.element)) ? table_ref_of_element(cb.element)
                                                                              : table_box_table_of(cb.element);
    table_grid_build(table, &grid);
    cell = table_grid_anonymous_cell_holding(&grid, cb.element, box_tree_member_at(cb.member));
    DCHECKF(cell != NULL,
            "%s: §10.1's walk answered an anonymous cell of this table part, and §17.5's grid places none holding "
            "the member it climbed from; the two walks over §17.2.1's box generation have come apart",
            box_subject(cb.element, nbuf, sizeof nbuf));
    table_widths(table, &grid, &widths);
    w = cell != NULL ? table_anonymous_cell_used_content_width(table, &widths, cell) : css_px(0.0);
    table_widths_release(&widths);
    table_grid_release(&grid);
    return w;
}

/* THE CONTAINING BLOCK'S WIDTH — §10.1's first case answered by the viewport, its second by the CONTENT EDGE
   of the ancestor box, and §17.4's wrapper by §17.4's own sentence.
   ASKED OF THE PASS FIRST, FOR core/layout/flow_placement.h's REASON AND NOT AS AN OPTIMISATION OF THIS
   FILE'S OWN: §10.1's second case derives this number from the ancestor's own used width, which CSS 2.1
   §10.3.3 "Block-level, non-replaced elements in normal flow"' equation derives from ITS containing block's,
   so the body below climbs the whole chain on every ask and a document N levels deep pays the sum of its
   boxes' depths. That is a RECURSION and not a walk, which is what makes a remembered return value the
   collapse here and the wrong instrument one component over — that header argues both halves, and CSS 2
   §8.1's border-box origin is the same recursion already routed through it.
   OUTSIDE A PASS NOTHING IS HELD AND NOTHING IS ANSWERED, so a page reading CSSOM VIEW §6's members between
   two renders gets the same freshly-climbed number it always did.
   THE SINGLE EXIT IS A LABEL AND NOT A GUARDING FORWARDER, for the reason `uv_sized` states at its own: a
   forwarder costs a C FRAME PER ASK, and C FRAMES PER LEVEL OF NESTING is a number this component is
   measured by, so the guard would move the census it is a guard for. */
CssPx used_value_containing_block_width(lxb_dom_element_t *el)
{
    UvCb cb;
    CssPx w;
    const lxb_dom_element_t *rec_cb = NULL;
    lxb_dom_element_t *grid = uv_grid_item_container(el);

    /* css-grid-1 §3.3 "Grid Areas": "A grid item's grid area forms the containing block into which it is laid
       out", so its width is the area's (core/layout/grid_track.h), not §10.1's walk, which refuses a grid
       container as an ancestor. Asked before the pass's record, whose agreement check re-derives that walk. */
    if (grid != NULL) return grid_item_area_inline_size(grid, el);
    if (flow_placement_cb_width_ask(el, &w, &rec_cb)) {
        DCHECKF(uv_cb_width_agrees(el, rec_cb, w),
                "CSS 2.1 §10.1's recorded containing-block width for this box was derived against an ancestor "
                "the cascade no longer names — recorded %g. The arm dispatch reads computed `display` and "
                "`position` and the tree, so this is one of two things and they take opposite work: the "
                "record answered for a box it does not hold, which is core/layout/flow_placement.c's probe "
                "and the only code that decides which entry a key reaches, OR a computed value moved INSIDE "
                "the pass, which is the axis its tree version cannot see and which solver/dom_cow.c's "
                "attribute chokepoint exists to make impossible. If that chokepoint did not fire, the change "
                "arrived by a route it does not own and the route is the finding",
                w.px);
        return w;
    }
    cb = uv_cb(el);
    DCHECK(cb.box != UV_CB_GRID_AREA, "a grid item's containing-block width reached §10.1's walk past its arm");

    if (cb.box == UV_CB_INITIAL) { w = uv_icb(el, false); goto done; }
    /* §10.1's THIRD case. The rectangle is css-position-3 §2.1's initial fixed containing block — "in
       continuous media, the layout viewport (whose size matches the dynamic viewport size)" — and §10.1's
       first case is "the dimensions of the viewport" for the same medium, so the two tags differ in their
       ORIGIN and agree in their EXTENT. `uv_icb` is the entry that asks the element's own document's realm
       for that number, so this arm routes to it rather than asking the viewport a second way and being free
       to disagree with §10.1's first case about the width of one rectangle. */
    if (cb.box == UV_CB_VIEWPORT) { w = uv_icb(el, false); goto done; }
    /* §10.1's FOURTH case: "the containing block is formed by the PADDING EDGE of the ancestor". CSS 2 §8.1
       "Box dimensions" nests the padding box immediately outside the content box, so the extent owed is that
       ancestor's content width plus the padding on both sides — the pair `uv_surround` already answers, from
       whichever of §8.4's and §17.6.2's readings that box's own edge model takes. THE SURROUND IS COMPUTED
       ONCE AND PASSED, for the reason `uv_content_size`'s own note gives: the sum this arm ADDS back has to
       be the same object the conversion SUBTRACTED, or a border box's content width and this padding box
       differ by an ulp that no assert can tell from a real disagreement. */
    if (cb.box == UV_CB_POSITIONED_PADDING) {
        UvSurround s = uv_surround(cb.element, false);

        w = css_px_add(uv_content_size(cb.element, false, s), s.padding);
        goto done;
    }
    if (cb.box == UV_CB_POSITIONED_INLINE) {
        UsedValueInlineCb r = uv_inline_cb(cb.element);

        w = css_px_sub(r.right, r.left);
        goto done;
    }
    /* CSS 2 §17.4 Tables in the visual formatting model: "The width of the table wrapper box is the
       border-edge width of the table box inside it, as described by section 17.5.2." It is the CONTENT edge
       this entry owes and the BORDER edge that sentence names, and the two coincide for this one box because
       the same section gives it the initial value of every property it does not list — "(Where the table
       element's values are not used on the table and table wrapper boxes, the initial values are used
       instead.)" — so the wrapper has no border and no padding whatever the table element declares. That is
       asserted through core/layout/table_wrapper.h's own reading of §17.4's list rather than re-read from the
       section here, so the day the list changes the two cannot disagree. */
    /* A TABLE CELL's percentage padding (§8.4 refers both axes' to the containing block's width) resolves
       against its ROW's inline size: the used widths of the columns and the border spacing between them,
       inside the two outer spacings. CSS 2 §10.1 would answer the table wrapper, and css-tables-3 states no
       override; the row is what Chrome 148.0.7778.167 does, measured on a 300px table (border 5px, padding
       7px, so a 276px content box) with three columns and `border-spacing: 10px`: `padding-left: 10%` and
       `padding-top: 10%` both computed to 25.59px, a 256px base, which is the row (276 less two outer
       spacings) and not the wrapper's 300, the content box's 276, or §3.8's assignable 236. Under
       `border-collapse: collapse` the base was 295, the collapsed table's content width, which the row also
       is there. */
    if ((cb.box == UV_CB_TABLE_WRAPPER || cb.box == UV_CB_ANON_TABLE_WRAPPER) &&
        uv_table_box_kind(el) == TABLE_BOX_CELL) {
        w = uv_table_row_used_width(el);
        goto done;
    }
    if (cb.box == UV_CB_ANON_TABLE_WRAPPER) {
        char nbuf[160];

        UV_WRAPPER_SUBJECT_IS_NOT_INTERNAL(el, "its width");
        DFAILF("%s is a caption in an anonymous table's wrapper. BUILD that wrapper's width over a TableRef "
               "(used_value_table_border_box_ask), as the arm below reads an element's",
               box_subject(el, nbuf, sizeof nbuf));
    }
    if (cb.box == UV_CB_TABLE_WRAPPER) {
        UV_WRAPPER_SUBJECT_IS_NOT_INTERNAL(el, "its width");
        DCHECK(!table_wrapper_owns_property("border-left-width") &&
                   !table_wrapper_owns_property("padding-left") && !table_wrapper_owns_property("width"),
               "CSS 2 §17.4 Tables in the visual formatting model's declaration split has come apart from the "
               "reading this line depends on. §17.4 names `position`, `float`, the four `margin-*` and the "
               "four offsets as the WRAPPER's and sends \"all other values of non-inheritable properties\" to "
               "the table box, which is what leaves the wrapper with no border and no padding and makes its "
               "CONTENT edge the same rectangle as the border edge §17.4 states its width over. If any of "
               "those three is now the wrapper's, this composition is measuring the wrong box");
        w = used_value_border_edge_px(cb.element, false);
        goto done;
    }
    if (cb.box == UV_CB_ANON_CELL) {
        w = uv_anon_cell_width(cb);
        goto done;
    }
    w = uv_content_size(cb.element, false, uv_surround(cb.element, false));
done:
    flow_placement_cb_width_record(el, w, cb.element);
    return w;
}

/* THE CONTAINING BLOCK'S `direction`, with §10.1's FIRST-case exception stated once. "The 'direction' property
   of the initial containing block is the same as for the root element" is that section's own sentence, so the
   root's containing block answers with the ROOT'S OWN computed value rather than with an initial value the
   rectangle would otherwise have to carry separately.
   §17.4's WRAPPER READS THE TABLE ELEMENT'S OWN COMPUTED VALUE, AND THAT IS A DERIVATION RATHER THAN A GUESS
   AT A SENTENCE §17.4 DOES NOT WRITE. §17.4's split is scoped to "non-inheritable properties" in its own
   words, and `direction` is INHERITED (css-writing-modes-4 §2.1 "Specifying Directionality: the direction
   property", `Inherited: yes`) — so there is nothing for that sentence to divide: ONE element generates both
   boxes, an inherited property has ONE computed value on that element, and both boxes carry it.
   core/layout/table_wrapper.h states the same reading of the same sentence, which is why this is a read of the
   table element rather than a second rule written here. */
/* THE ELEMENT §10.1's FIRST-CASE SENTENCE NAMES — "The 'direction' property of the initial containing block
   is the same as for the ROOT ELEMENT" — found by walking rather than assumed to be the subject. IT USED TO
   BE THE SUBJECT AND THAT WAS SOUND WHILE THE FIRST CASE WAS THE ROOT'S ALONE: `uv_cb` answered
   `UV_CB_INITIAL` for exactly one element, so `el` and the root were the same element and reading either was
   reading the root. §10.1's FOURTH case ends "If there is no such ancestor, the containing block is the
   initial containing block", which makes that tag the answer for an absolutely positioned box at any depth —
   and its own `direction` is not the root's whenever anything between them declares one. The read moved to
   the root rather than the tag gaining a fourth value, because §10.1 states this of the RECTANGLE and the
   rectangle is the same rectangle however the walk arrived at it. */
static lxb_dom_element_t *uv_root_element(lxb_dom_element_t *el)
{
    lxb_dom_node_t *a;

    for (a = lxb_dom_interface_node(el); a != NULL && a->type == LXB_DOM_NODE_TYPE_ELEMENT;
         a = flat_tree_parent(a))
        if (uv_is_root(a)) return lxb_dom_interface_element(a);
    DFAIL("§10.1's first case names the ROOT ELEMENT's own `direction` and the walk up from this element "
          "reached no root. Every containing-block answer above is reached from a tree that has one — "
          "`uv_cb`'s own last crash says so for the second case — so an element without a root has left "
          "through CSSOM §9 Resolved Values' computed-value escape before §10 was asked anything");
    /* The release arm is the subject itself: a defined answer for a tree with no root, never a NULL the
       caller's computed-value read would dereference. */
    return el;
}

lxb_dom_element_t *used_value_containing_block_mode_element(lxb_dom_element_t *el)
{
    UvCb cb = uv_cb(el);
    /* §10.1's THIRD case takes the FIRST case's sentence with it, and that is a derivation rather than a
       convenience: css-position-3 §2.1 makes a fixed box's rectangle the LAYOUT VIEWPORT, CSS 2.1 writes no
       `direction` for a viewport anywhere, and §10.1's first case writes one for the rectangle with the same
       dimensions. The two tags are kept apart because their ORIGINS differ; nothing in either section makes
       their `direction` differ, so one read answers both. */
    bool no_box = cb.box == UV_CB_INITIAL || cb.box == UV_CB_VIEWPORT;
    /* §10.1's FOURTH case reads the ANCESTOR that establishes the rectangle, exactly as the second case
       reads the ancestor whose content edge it is: `direction` is INHERITED (css-writing-modes-4 §2.1
       "Specifying Directionality: the direction property", `Inherited: yes`), and one element's principal
       box carries one computed value of it whichever of its edges the rectangle is drawn at. */
    return no_box ? uv_root_element(el) : cb.element;
}

bool used_value_containing_block_is_rtl(lxb_dom_element_t *el)
{
    return css_computed_keyword_is(used_value_containing_block_mode_element(el), "direction", CSS_KEYWORD_RTL);
}

bool used_value_containing_block_ends_at_leading(lxb_dom_element_t *el, bool vertical)
{
    lxb_dom_element_t *mode = used_value_containing_block_mode_element(el);
    CssLogicalAxis axis = css_logical_axis_is_vertical(mode, CSS_LOGICAL_AXIS_BLOCK) == vertical
                              ? CSS_LOGICAL_AXIS_BLOCK : CSS_LOGICAL_AXIS_INLINE;

    return css_logical_side_of(mode, axis, true) == (vertical ? CSS_PHYSICAL_TOP : CSS_PHYSICAL_LEFT);
}

/* css-sizing-4 §4.1's preferred aspect ratio of a non-replaced box as §4.2's sizing rules read it: `ratio` is
   width over height, on the border box where `border_box` is set (a bare `<ratio>` under `box-sizing:
   border-box`) and on the content box otherwise ("auto && <ratio>" sizes through the content box always). */
typedef struct {
    double ratio;
    bool   border_box;
} UvRatio;

/* Whether non-replaced box `el` of kind `box` has a preferred aspect ratio (§4.1), with `*out` filled. §4.1's
   "Applies to: all elements except inline boxes and internal ruby or table boxes"; a replaced element's ratio is
   its natural one (`uv_replaced_ratio_refuse`). The box kinds whose sizing rules this file does not yet carry
   the ratio through refuse it. */
static bool uv_ratio(lxb_dom_element_t *el, UvBox box, UvRatio *out)
{
    char *v, nbuf[160];
    bool with_auto, has;
    double ratio = 0.0;

    if (box == UV_BOX_INLINE || replaced_element_of(el).replaced) return false;
    if (box == UV_BOX_TABLE && !table_box_kind_generates_table_box(uv_table_box_kind(el))) return false;
    v = css_computed_value(el, "aspect-ratio");
    has = css_aspect_ratio_preferred(v, &with_auto, &ratio);
    free(v);
    if (!has) return false;
    if (box == UV_BOX_TABLE || box == UV_BOX_ITEM || box == UV_BOX_ABS) {
        DFAILF("%s has css-sizing-4 §4.1's preferred aspect ratio %g, and its box is %s, whose sizing does not "
               "carry it yet. BUILD §4.2's transfer in that algorithm: %s",
               box_subject(el, nbuf, sizeof nbuf), ratio,
               box == UV_BOX_TABLE ? "a table box" : box == UV_BOX_ITEM ? "a flex or grid item"
                                                                       : "absolutely positioned",
               box == UV_BOX_TABLE ? "CSS 2.1 §17.5.2 and §17.5.3 with the ratio's size as each one's input"
               : box == UV_BOX_ITEM ? "css-flexbox-1 §9.2 step 3B's ratio base size, §9.4's cross size and "
                                      "§4.5's transferred size suggestion, and css-grid-1 §6.2's stretch"
                                    : "CSS 2.1 §10.3.7 and §10.6.4 with an `auto` size taken through the ratio "
                                      "from the other axis's solved size");
        return false;
    }
    out->ratio = ratio;
    out->border_box = !with_auto && uv_is_border_box(el);
    return true;
}

/* §4.2's transfer: `from`, a size in `el`'s box-sizing box (css-sizing-3 §3.3) on one axis, through `r` into the
   box-sizing box of the other (`to_block` names the direction), on the box §4.1 names for the ratio. */
static CssPx uv_ratio_transfer(lxb_dom_element_t *el, const UvRatio *r, CssPx from, bool to_block)
{
    bool border_sized = uv_is_border_box(el);
    CssPx sf = uv_surround_total(uv_surround(el, !to_block)), st = uv_surround_total(uv_surround(el, to_block));
    CssPx x = from;

    DCHECK(r->ratio > 0.0 && (!r->border_box || border_sized),
           "a preferred aspect ratio css_aspect_ratio_preferred did not call degenerate is not positive, or sizes "
           "the border box of a box whose box-sizing box is its content box");
    if (border_sized && !r->border_box) x = css_px_max(css_px_sub(x, sf), css_px(0.0));
    x = css_px_scale(x, to_block ? 1.0 / r->ratio : r->ratio);
    if (border_sized && !r->border_box) x = css_px_add(x, st);
    return border_sized ? css_px_max(x, st) : x;
}

/* §4.2's ratio-dependent axis of `el`: the block axis where its height behaves as auto (css-sizing-3 §3.2.1),
   and otherwise the inline axis where its `width` is `auto`. False where it has no preferred aspect ratio or
   neither size is automatic, in which case §4.2's note says the ratio has no effect on its preferred sizes. */
static bool uv_ratio_dependent(lxb_dom_element_t *el, UvBox box, bool vertical, UvRatio *r)
{
    if (!uv_ratio(el, box, r)) return false;
    if (used_value_height_behaves_as_auto(el)) return vertical;
    return !vertical && uv_len_is_auto(css_computed_length(el, "width"));
}

bool used_value_has_preferred_aspect_ratio(lxb_dom_element_t *el)
{
    UvRatio r;

    DCHECK(el != NULL, "a preferred aspect ratio was asked of no element");
    return uv_ratio(el, uv_box_kind(el), &r);
}

bool used_value_height_is_ratio_dependent(lxb_dom_element_t *el)
{
    UvRatio r;

    DCHECK(el != NULL, "the ratio-dependent axis was asked of no element");
    return uv_ratio_dependent(el, uv_box_kind(el), true, &r);
}

/* css-sizing-3 §3.2.1 "“Behaving as auto”" — THE QUESTION CSS 2.1 ASKS AS "a computed value of `auto`", ASKED
 * THE WAY THE CURRENT SPEC DEFINES IT, AND THE ANSWER IS NOT A COMPUTED VALUE.
 * CSS 2.1 §10.5's `<percentage>` prose says "if the height of the containing block is not specified explicitly
 * (i.e., it depends on content height), and this element is not absolutely positioned, THE VALUE COMPUTES TO
 * 'auto'", and its `Computed value:` line carries the same reading ("the percentage or 'auto' (see prose under
 * <percentage>) or the absolute length"). css-sizing-3 SUPERSEDES BOTH: §1.1 "Module interactions" says the
 * module "extends the width, height, min-width, min-height, max-width, max-height … features defined in [CSS2]
 * chapter 10", §3.1.1 "Preferred Size Properties: the width and height properties" gives the property
 * `Computed value: as specified, with <length-percentage> values computed` — a percentage SURVIVES to the
 * computed value — and §3.2.1 names this exact case as the reason the term exists: "to have a common term for
 * both when width/height computes to auto AND WHEN IT IS DEFINED TO BEHAVE AS IF AUTO WERE SPECIFIED (as in the
 * case of block percentage heights resolving against an indefinite size, see CSS2§10.5), the property is said
 * to BEHAVE AS AUTO in both of these cases", with the note that "legacy spec prose defining layout behavior,
 * particularly in [CSS2], might explicitly refer to width/height having a computed value of auto as a
 * condition; some of these cases should be interpreted as meaning behaves as auto".
 * SO THIS IS A USED-VALUE QUESTION AND NOT A COMPUTED-VALUE RULE, which is the opposite of what the crash that
 * stood here instructed. Building it in core/css/css_computed_value.c would make `getComputedStyle(el).height`
 * answer `auto` for a `display: none` element declaring `height: 50%`, where every user agent answers `50%` —
 * a fidelity bug written under a spec sentence that a later level withdrew.
 * WHICH LAYOUT CONDITIONS IT REPLACES IS THE SPEC'S OWN CHOICE, NOT A SWEEP OF EVERY `auto` IN §10. §3.2.1's
 * test list names `margin-collapse-with-indefinite-block-size-001` through `-005`, so CSS 2.1 §8.3.1's
 * collapsing conditions ("auto computed height", "zero or auto computed height") are cases the current spec
 * reads this way, and §10.6.3's content-based height is the same question by construction — a box whose height
 * behaves as auto is a box whose height comes from its content. §10.3.2's intrinsic-ratio arms and §10.4's
 * ratio table say "computed values of 'auto'" about a REPLACED element's two axes, and those stay literal
 * here: their antecedent needs an intrinsic ratio, which core/layout/replaced_element.c mints nowhere, so
 * widening them would be a guess at a rule no fixture in this build can exercise.
 * IT READS COMPUTED VALUES AND WALKS §10.1's CHAIN, AND COMPUTES NO SIZE. That is what keeps it cheap enough to
 * be asked at every one of those conditions: the definiteness of a percentage height is a property of the chain
 * of declarations above it, and §4.1 "Percentage Sizing"'s own worked example says so — a percentage height "is
 * itself definite because it's a percentage resolved against a definite length". A size-computing answer would
 * re-run each ancestor's layout once per level. */
static lxb_dom_element_t *uv_flex_item_container(lxb_dom_element_t *el, UvBox box);
static bool uv_edge_ask(lxb_dom_element_t *el, bool vertical);

/* The operands css-sizing-4 adds to an `auto` width with a preferred aspect ratio: the block-axis limits §4.4
   transfers into it (`uv_ratio_transferred_limits`) and, where the inline axis is ratio-dependent, the height
   §4.2 transfers and the min-content size §4.3's automatic minimum is. False ("not yet") when one was
   deferred. */
static bool uv_ratio_width_operands_ask(lxb_dom_element_t *el, UvBox box)
{
    UvRatio r;

    if (!uv_ratio(el, box, &r) || !uv_len_is_auto(css_computed_length(el, "width"))) return true;
    if (!used_value_limits_ask(el, true)) return false;
    if (!uv_ratio_dependent(el, box, false, &r)) return true;
    if (!uv_edge_ask(el, true)) return false;
    return !css_computed_length_is(el, "min-width", CSS_KEYWORD_AUTO) || scroll_container_is(el) ||
           intrinsic_inline_sizes_ask(el);
}

bool used_value_width_ask(lxb_dom_element_t *el)
{
    CssLength width;
    UvBox box;

    DCHECK(el != NULL, "a width's intrinsic operands were asked with no element");
    box = uv_box_kind(el);
    /* A replaced element is sized by its natural dimensions (`uv_replaced_size`), except as a flex or grid item,
       whose width its container's algorithm decides (`uv_flex_item_main_size`, `uv_grid_replaced_stretch`). */
    if (replaced_element_of(el).replaced && box != UV_BOX_ITEM) return true;
    if (!uv_ratio_width_operands_ask(el, box)) return false;
    width = css_computed_length(el, "width");
    /* css-sizing-3 §3.2's intrinsic keywords read the box's own §5.1 pair (uv_preferred_len). */
    if (uv_len_is_intrinsic_keyword(width) && !intrinsic_inline_sizes_ask(el)) return false;
    /* A table item's width is its wrapper's as the flex or grid item (css-tables-3 §3.9.1), whose operands
       include the table's own intrinsic sizes. */
    if (box == UV_BOX_TABLE && uv_table_item_container(el) != NULL) {
        if (!intrinsic_inline_sizes_ask(el)) return false;
        box = UV_BOX_ITEM;
    }
    switch (box) {
    case UV_BOX_FLOAT:
    case UV_BOX_INLINE_BLOCK:
    case UV_BOX_INLINE_FLEX_GRID:
        return !uv_len_is_auto(width) || intrinsic_inline_sizes_ask(el);
    case UV_BOX_ABS:
        /* An `auto` width is §10.3.7's solve's (`uv_pass_size`); a declared one is read without it. */
        return !uv_len_is_auto(width) || used_value_abs_solve_ask(el, false);
    case UV_BOX_TABLE: {
        /* A table-internal box's width is the grid's (`uv_pass_size`), so its operands are its table's. */
        TableRef table = table_ref_of_element(el);

        if (!table_box_kind_generates_table_box(uv_table_box_kind(el)) && !table_box_table_of_ask(el, &table))
            return false;
        /* §17.5.2's width adds the table box's horizontal paddings (table_width.c's tw_table_edges). */
        return intrinsic_table_inline_sizes_ask(table) &&
               (table.element == NULL || used_value_surround_ask(table.element, false));
    }
    case UV_BOX_ITEM: {
        /* A grid item's width is its column's, whose operands are every item's intrinsic sizes, and a fit-content
           item's `auto` width reads its own too; a `row` flex item's is its line's §9.7 used main size
           (`uv_flex_item_main_size`), whose operands are its siblings'; a `column` flex item's `auto` width is
           css-flexbox-1 §9.4 step 11's cross size (`flex_cross_size_used_item_cross`). */
        lxb_dom_element_t *grid = uv_grid_item_container(el), *flex;

        if (grid != NULL)
            return grid_track_columns_ask(grid) &&
                   (!uv_len_is_auto(width) || !uv_grid_item_fits_content(el, grid, false) ||
                    intrinsic_inline_sizes_ask(el));
        flex = uv_flex_item_container(el, UV_BOX_ITEM);
        if (flex == NULL) return true;
        if (flex_container_axis_is_vertical(flex, FLEX_AXIS_MAIN))
            return !uv_len_is_auto(width) || flex_cross_size_used_item_cross_ask(flex, el);
        return flex_line_lines_ask(flex);
    }
    case UV_BOX_INLINE:
    case UV_BOX_BLOCK_FLOW:
        return true;
    }
    DFAIL("used_value.c's box classification answered a value outside UvBox");
    return true;
}

bool used_value_height_behaves_as_auto(lxb_dom_element_t *el)
{
    CssLength h;
    UvCb cb;
    UvRatio ratio;

    DCHECK(el != NULL, "the behaves-as-auto question was asked with no element");
    h = css_computed_length(el, "height");
    if (h.kind == CSS_LENGTH_KEYWORD) {
        /* css-sizing-3 §3.2: an intrinsic keyword's block size "is equivalent to its automatic size". */
        if (!uv_len_is_auto(h) && !uv_len_is_intrinsic_keyword(h))
            DFAILF("a `height` computed to css-sizing-3 §3.2's `%s`, whose behaves-as-auto answer (§3.2.1) this "
                   "engine has not built; BUILD it with §4.2's stretch-fit block size",
                   css_keyword_name(h.keyword));
        return true;
    }
    if (h.kind == CSS_LENGTH_ABSOLUTE) return false;
    DCHECK(h.kind == CSS_LENGTH_PERCENTAGE || h.kind == CSS_LENGTH_CALCULATED,
           "a computed `height` is none of the four kinds css_length.h defines");
    /* §10.5's OWN EXCEPTION, "AND THIS ELEMENT IS NOT ABSOLUTELY POSITIONED", with §10.5's own reason stated
       in its note: "the height of the containing block of an absolutely positioned element is independent of
       the size of the element itself, and thus a percentage height on such an element CAN ALWAYS BE RESOLVED".
       CSS 2.1 §9.6 "Absolute positioning" defines the term over both values — "references in this
       specification to an absolutely positioned element (or its box) imply that the element's 'position'
       property has the value 'absolute' or 'fixed'" — and §9.6.1 "Fixed positioning" calls fixed positioning
       "a subcategory of absolute positioning". So such a box's height never behaves as auto for want of a
       definite containing block. WHETHER THIS ENGINE CAN RESOLVE IT IS A DIFFERENT QUESTION AND IS
       ANSWERED ELSEWHERE: §10.1's third and fourth cases own that rectangle and `uv_cb` returns both, so
       `used_value_containing_block_height` supplies the basis on §10.7's absolutely-positioned arm. THIS ARM
       IS NOT THEREFORE REDUNDANT AND IS NOT FOLDED INTO THAT ONE, because the two answer different questions:
       this one says the percentage is DEFINITE, which §10.5's note settles for every absolutely positioned
       box without a layout, and that one says what the NUMBER is, which costs the containing block's own
       height walk. core/layout/block_flow.c asks THIS one of boxes it is only classifying and must not pay
       for the other. */
    if (css_computed_keyword_is(el, "position", CSS_KEYWORD_ABSOLUTE) || css_computed_keyword_is(el, "position", CSS_KEYWORD_FIXED)) return false;
    /* §10.5: "A percentage height on the ROOT ELEMENT is relative to the initial containing block" — whose
       dimensions are the viewport's, so the root's percentage always resolves and never behaves as auto.
       §10.1's first case is the same element, which is why the NULL is that sentence rather than a gap. */
    cb = uv_cb(el);
    if (cb.box == UV_CB_INITIAL) return false;
    /* css-grid-1 §11 "Grid Layout Algorithm": "Each grid area's width and height are considered definite for
       this purpose", the layout after track sizing. While the container's rows are being sized the area's
       height is what they compute, and css-sizing-3 §5.2.1 "Intrinsic Contributions of Percentage-Sized
       Boxes" has a percentage cyclic through it "behave as auto". */
    if (cb.box == UV_CB_GRID_AREA) {
        layout_job_context_taint();
        return layout_job_grid_rows_sizing(cb.element);
    }
    /* §17.4's WRAPPER ANSWERS TRUE OUTRIGHT AND THE RECURSION STOPS AT IT, which is the section's own
       parenthesis rather than an assumption about tables: `height` is a non-inheritable property §17.4 does
       NOT list as the wrapper's, so "the initial values are used instead" — and the initial value of `height`
       is `auto`, which css-sizing-3 §3.2.1 "“Behaving as auto”" makes this predicate's first arm. RECURSING
       INTO THE TABLE ELEMENT INSTEAD WOULD ASK THE WRONG BOX: §17.4 puts the declared `height` on the TABLE
       BOX, so `<table style="height:400px">` would answer FALSE and make a caption's `height: 50%` resolve
       against a box the caption is not in. */
    if (cb.box == UV_CB_ANON_TABLE_WRAPPER) {
        UV_WRAPPER_SUBJECT_IS_NOT_INTERNAL(el, "whether its height behaves as auto");
        return true;
    }
    /* An anonymous cell's `height` is the initial `auto` (CSS 2 §9.2.1.1), css-sizing-3 §3.2.1's first arm. */
    if (cb.box == UV_CB_ANON_CELL) return true;
    if (cb.box == UV_CB_TABLE_WRAPPER) {
        UV_WRAPPER_SUBJECT_IS_NOT_INTERNAL(el, "whether its height behaves as auto");
        DCHECK(!table_wrapper_owns_property("height"),
               "CSS 2 §17.4 Tables in the visual formatting model's declaration split now puts `height` on "
               "the WRAPPER box, and this arm is written over the opposite — that the wrapper takes §17.4's "
               "initial value, which is `auto`, so its height always behaves as auto. If the split has "
               "changed, the wrapper's height is the table element's declaration and this answer is wrong for "
               "every box inside it");
        return true;
    }
    /* §4.1 "Percentage Sizing": the percentage is definite exactly when the containing block's height is, and
       a containing block whose OWN height is a percentage is definite "because it's a percentage resolved
       against a definite length" one level further up. The recursion terminates at the root above.
       css-sizing-4 §4.2: a containing block whose height is ratio-dependent has a definite height, computed
       through its preferred aspect ratio (`uv_ratio_basis`). Chrome 155 resolves against it under a float's
       shrink-to-fit width too, so its width's definiteness is not asked. */
    if (!used_value_height_behaves_as_auto(cb.element)) return false;
    return !uv_ratio(cb.element, uv_box_kind(cb.element), &ratio);
}

/* §10.1's RECTANGLE ON THE BLOCK AXIS — the HEIGHT half of the pair whose width
 * `used_value_containing_block_width` answers, over the one `uv_cb` walk that decides WHICH box both of
 * them measure, so the two cannot disagree about the rectangle they are extents of.
 * CSS 2.1 §10.7 "Minimum and maximum heights: 'min-height' and 'max-height'" IS THE OTHER BASIS, and is
 * the reason it is a `bool` and not a `CssPx`: "If the height of the containing block is NOT SPECIFIED
 * EXPLICITLY (i.e., it depends on content height), and this element is not absolutely positioned, the
 * percentage value is treated as '0' (for 'min-height') or 'none' (for 'max-height')." So the question
 * §10.7 asks first is whether the basis EXISTS, and false here is that sentence's antecedent rather than
 * a failure to compute one — the caller turns it into the spec's two answers, which differ per property
 * and are therefore not this function's to pick.
 * IT IS ALSO WHAT KEEPS THE CLAMP FROM WALKING THE TREE TWICE PER LEVEL. "Depends on content height" is
 * §10.6.3's walk, so resolving a percentage against an `auto`-height containing block would run that walk for
 * every descendant that declares a percentage limit — and §10.7 does not ask for it: the definiteness test is
 * over COMPUTED `height`s up §10.1's chain, which no layout has to run to read.
 * THE ABSOLUTELY-POSITIONED HALF OF THE SENTENCE IS WRITTEN HERE NOW, AS TWO ARMS RATHER THAN AS ONE TEST
 * ON THE SUBJECT. It used to say that an abs-pos element never reached this function — its containing block
 * was §10.1's THIRD or FOURTH case and `uv_cb` crashed on both — so the exception would have been a branch
 * under a crash. `uv_cb` answers both cases now, and the exception is spelled as the two TAGS they produce
 * instead of as a `position` read: the tag is what this function has in hand, a read of the subject's
 * `position` beside it would be a second statement of the same fact, and the two would then be free to
 * disagree about which boxes §10.7's second conjunct excuses. */
/* An absolutely positioned box whose `height` is `auto` and whose `top` and `bottom` are both set: §10.6.4's
   rule 5 solves its height from its containing block's, which "can always be resolved", so the size is the
   "stretch-fit" kind css-sizing-3 §4.1 "Auto Box Sizes" calls definite ("a <percentage> or other formula ...
   that is resolved solely against definite sizes"). WPT css/css-position/position-relative-016.html's case 4
   resolves a child's percentage against it, and its cases 13 and 14 (`top` alone, or `min-height` alone) do
   not. */
static bool uv_abs_height_from_insets(lxb_dom_element_t *el)
{
    return uv_box_kind(el) == UV_BOX_ABS && uv_len_is_auto(css_computed_length(el, "height")) &&
           !uv_len_is_auto(css_computed_length(el, "top")) && !uv_len_is_auto(css_computed_length(el, "bottom"));
}

static CssPx uv_ratio_basis(lxb_dom_element_t *el, const UvRatio *r);

bool used_value_containing_block_height(lxb_dom_element_t *el, CssPx *out)
{
    UvCb cb = uv_cb(el);
    UvRatio ratio;

    /* §10.1's first case: the INITIAL containing block, whose height is the viewport's and is therefore as
       explicitly specified as a height gets — the one containing block that is definite without a layout. */
    if (cb.box == UV_CB_INITIAL) { *out = uv_icb(el, true); return true; }
    /* css-grid-1 §3.3's grid area, whose height is its rows' (core/layout/grid_track.h): definite once they are
       sized, and no basis while they are, as the predicate above states. */
    if (cb.box == UV_CB_GRID_AREA) {
        layout_job_context_taint();
        if (layout_job_grid_rows_sizing(cb.element)) return false;
        *out = grid_item_area_block_size(cb.element, el);
        return true;
    }
    /* §17.4's WRAPPER IS NEVER EXPLICITLY SPECIFIED, so the sentence's antecedent holds for it without a
       height being computed at all: §17.4 Tables in the visual formatting model uses `height` on the TABLE
       BOX and gives the wrapper the initial value instead, which is `auto`. The predicate above states the
       same derivation and asserts §17.4's split; asking it here would recurse through this box's own arm and
       reach the same answer one call later. */
    if (cb.box == UV_CB_TABLE_WRAPPER || cb.box == UV_CB_ANON_TABLE_WRAPPER) {
        UV_WRAPPER_SUBJECT_IS_NOT_INTERNAL(el, "its height");
        return false;
    }
    /* An anonymous cell's height is §17.5.3's over its content, never specified explicitly. */
    if (cb.box == UV_CB_ANON_CELL) return false;
    /* §10.7's SENTENCE HAS A SECOND CONJUNCT AND THESE TWO TAGS ARE IT: "If the height of the containing
       block is not specified explicitly (i.e., it depends on content height), AND THIS ELEMENT IS NOT
       ABSOLUTELY POSITIONED, the percentage value is treated as '0' … or 'none'". Both tags are reached only
       for a box whose computed `position` is `absolute` or `fixed`, and CSS 2.1 §9.6 "Absolute positioning"
       defines the term over both values while §9.6.1 "Fixed positioning" calls fixed positioning "a
       subcategory of absolute positioning" — so the antecedent FAILS for every box that arrives here and the
       percentage resolves rather than being treated as 0. §10.5's own note states the reason in full: "the
       height of the containing block of an absolutely positioned element is independent of the size of the
       element itself, and thus a percentage height on such an element CAN ALWAYS BE RESOLVED."
       SO THE BEHAVES-AS-AUTO GATE BELOW IS NOT ASKED ON THESE TWO ARMS, AND THAT IS THE SENTENCE RATHER THAN
       AN OPTIMISATION SKIPPED. That gate exists to answer §10.7's FIRST conjunct, and §10.7 stops reading at
       the second one for this population — a containing block whose own height depends on its content still
       HAS a height, and this element is entitled to it. THE COST THE BANNER ABOVE WARNS OF IS REAL AND IS
       SPENT HERE DELIBERATELY: an ancestor whose `height` behaves as auto sends `uv_content_size` into
       core/layout/block_flow.h's §10.6.3 walk, which the second case is written to avoid running per
       descendant. §10.7 leaves no other answer for an absolutely positioned box, so the walk is run and the
       arm says so rather than reporting a basis that does not exist.
       §10.1's THIRD case needs no such reasoning and is listed first because its rectangle is the viewport's,
       which is as explicitly specified as a height gets — the same sentence the first case answers by. */
    if (cb.box == UV_CB_VIEWPORT) { *out = uv_icb(el, true); return true; }
    if (cb.box == UV_CB_POSITIONED_PADDING) {
        UvSurround s = uv_surround(cb.element, true);

        *out = css_px_add(uv_content_size(cb.element, true, s), s.padding);
        return true;
    }
    if (cb.box == UV_CB_POSITIONED_INLINE) {
        UsedValueInlineCb r = uv_inline_cb(cb.element);

        *out = css_px_sub(r.bottom, r.top);
        return true;
    }
    /* "NOT SPECIFIED EXPLICITLY (i.e., it depends on content height)" IS THE BEHAVES-AS-AUTO QUESTION, asked
       through the one predicate above rather than re-derived from a computed value here. It answers `auto`
       and a percentage alike: a percentage `height` SURVIVES to the computed value (css-sizing-3 §3.1.1), and
       whether it resolves is a fact about §10.1's chain above the containing block — §4.1 "Percentage Sizing"'s
       own example is a `50%` height that is definite "because it's a percentage resolved against a definite
       length". The arm that used to crash here asked for §10.5 as a COMPUTED-value rule, which css-sizing-3
       §3.2.1 withdrew; the predicate is that withdrawal. */
    if (uv_ratio_dependent(cb.element, uv_box_kind(cb.element), true, &ratio)) {
        *out = uv_ratio_basis(cb.element, &ratio);
        return true;
    }
    if (used_value_height_behaves_as_auto(cb.element) && !uv_abs_height_from_insets(cb.element)) return false;
    *out = uv_content_size(cb.element, true, uv_surround(cb.element, true));
    return true;
}

static bool uv_content_question_ask(lxb_dom_element_t *el, bool vertical, LayoutAnswer *a);

/* A read of the content question's answer: the drive computes it where the asker's body did not ask it. */
CssPx used_value_definite_content_height_px(lxb_dom_element_t *el)
{
    char nbuf[160];

    DCHECKF(el != NULL && !used_value_height_behaves_as_auto(el),
            "%s: a definite content height was read of a box whose height behaves as auto",
            el != NULL ? box_subject(el, nbuf, sizeof nbuf) : "(no element)");
    return uv_content_size(el, true, uv_surround(el, true));
}

CssPx used_value_content_px(lxb_dom_element_t *el, bool vertical)
{
    LayoutJobDrive d;
    LayoutAnswer a;

    DCHECK(el != NULL, "a content extent was asked for with no element");
    layout_job_drive_begin(&d);
    while (!uv_content_question_ask(el, vertical, &a)) (void)block_flow_drive_deferred(&d);
    layout_job_drive_end(&d);
    return a.content;
}

/* ---- CSS 2.1 §10.4 "Minimum and maximum widths: 'min-width' and 'max-width'" and §10.7 "Minimum and maximum
   heights: 'min-height' and 'max-height'" — THE TWO LIMITS' OWN USED VALUES ------------------------------------
   The two sections state ONE algorithm twice, and the axis is the only thing that differs in it — so the pair
   is one function taking `vertical`, exactly as every other §10 rule in this file is. What is NOT the same on
   the two axes is the PERCENTAGE BASIS, and that difference is not a detail: §10.4's basis is the containing
   block's WIDTH, which §10.1's chain always has, while §10.7's is its HEIGHT, which is frequently INDEFINITE
   and which §10.7 then answers with a rule rather than leaving undefined. */

/* THE TWO LIMITS ON ONE AXIS, resolved to used values. `min` is ALWAYS PRESENT and `max` is not, which is the
   two properties' own initial values and not a convenience: css-sizing-3 §3.1.2 "Minimum Size Properties: the
   min-width and min-height properties" gives `min-width` the initial `auto`, and §3.2 "Sizing Values: the
   <length-percentage>, auto | none, min-content, max-content, and fit-content() values" says of it "for
   min-width/min-height, specifies an automatic minimum size. Unless otherwise defined by the relevant layout
   module, however, IT RESOLVES TO A USED VALUE OF 0" — so there is always a floor and it is 0, which is also
   the CSS 2.1 initial value verbatim. §3.1.3 "Maximum Size Properties: the max-width and max-height
   properties" gives `max-width` the initial `none`, and §3.2 defines that as "no limit on the size of the
   box" — an ABSENCE, carried as one rather than as an infinity, for the reason replaced_element.h gives for
   every presence flag: a real limit and a sentinel that means there is none must not share a spelling. */
typedef struct {
    bool  has_min;
    CssPx min;
    bool  has_max;
    CssPx max;
} UvLimits;

/* Which pass the limits are read for: a used size, which resolves a percentage against the containing block,
   or one of a replaced box's css-sizing-3 §5.2.1 "Intrinsic Contributions of Percentage-Sized Boxes"
   contributions in the inline axis, where a `min-width` or `max-width` percentage is cyclic. */
typedef enum { UV_CYCLIC_NONE = 0, UV_CYCLIC_MIN_CONTENT, UV_CYCLIC_MAX_CONTENT } UvCyclic;

/* FORWARD, for the same reason `uv_pass_size`'s below is: css-sizing-3 §3.2's "unless otherwise defined by
   the RELEVANT LAYOUT MODULE" is answered for a flex item by which AXIS the limit is on, and the predicate
   that decides that is defined beside the two routes that ask the same question of it — one question in one
   place beats a declaration-ordering convenience. */
static bool uv_flex_item_cross_axis(lxb_dom_element_t *el, UvBox box, bool vertical);

static bool uv_limit(lxb_dom_element_t *el, UvBox box, bool vertical, bool is_max, UvCyclic cyc, CssPx *out);
static CssPx uv_stretch_fit_content_width(lxb_dom_element_t *el, UvBox box);

/* css-grid-1 §6.6 "Automatic Minimum Size of Grid Items" for `el` on one axis, in the terms of a `min-width`
   or `min-height` value. Every item spans one track, so §6.6's flexible-track condition holds, and a
   non-scroll-container item in a track with an `auto` minimum takes its content-based minimum size: "its specified size suggestion if it
   exists, otherwise its transferred size suggestion if that exists and the element is replaced, else its
   content size suggestion", each "clamped by the maximum size in the affected axis, if it's definite". The
   specified size suggestion is the definite preferred size, a percentage resolving against the grid area. The
   block axis's content size suggestion is the item's automatic block size, which its min-content size is. */
static CssPx uv_grid_item_automatic_min(lxb_dom_element_t *el, lxb_dom_element_t *grid, UvBox box, bool vertical)
{
    CssLength w = css_computed_length(el, vertical ? "height" : "width");
    CssPx m, mx, basis;
    char buf[160];

    if (scroll_container_is(el)) return css_px(0.0);
    /* §6.6's second condition: "it spans at least one track in that axis whose min track sizing function is
       auto"; otherwise "the automatic minimum size is zero, as usual". */
    if (!grid_item_track_min_is_auto(grid, el, vertical)) return css_px(0.0);
    bool pct = w.kind == CSS_LENGTH_PERCENTAGE || w.kind == CSS_LENGTH_CALCULATED;

    /* css-grid-1 §6.6: "If the item's preferred size in the relevant axis is definite, then the specified size
       suggestion is that size. It is otherwise undefined." A percentage height has no basis while the area's
       rows are being sized (core/layout/layout_job.h's grid row context), so the content size suggestion
       answers there, as for `auto`. */
    if (pct && !vertical) basis = used_value_containing_block_width(el);
    if (pct && vertical) pct = used_value_containing_block_height(el, &basis);
    if (w.kind == CSS_LENGTH_ABSOLUTE) {
        m = w.px;
    } else if (pct) {
        m = css_px_max(css_length_resolve_pct(w, basis), css_px(0.0));
    } else {
        /* css-sizing-3 §3.2's intrinsic keywords are no definite size (§2: "A size that can be determined
           without performing layout"), so they leave the specified size suggestion undefined, as `auto` does. */
        if (w.kind == CSS_LENGTH_KEYWORD && w.keyword != CSS_KEYWORD_AUTO && !intrinsic_size_keyword(w.keyword))
            DFAILF("%s is a grid item with a `%s` keyword outside css-sizing-3 §3.2's `auto` and intrinsic three, "
                   "whose css-grid-1 §6.6 size suggestion is not built. BUILD the keyword's preferred size first",
                   box_subject(el, buf, sizeof buf), vertical ? "height" : "width");
        {
            ReplacedElement rep = replaced_element_of(el);

            if (rep.replaced) m = used_value_replaced_content_based_minimum(el, &rep, vertical);
            else if (vertical) m = used_value_block_level_content_px(el, true);
            else m = grid_item_content_size_suggestion_inline(grid, el);
        }
        if (uv_is_border_box(el)) m = css_px_add(m, uv_surround_total(uv_surround(el, vertical)));
        return m;
    }
    if (uv_limit(el, box, vertical, true, UV_CYCLIC_NONE, &mx)) m = css_px_min(m, mx);
    return m;
}

/* ONE limit. `is_max` picks the property; `box` is read only where the answer depends on the box's type, which
   is exactly css-sizing-3 §3.2's "unless otherwise defined by the relevant layout module". `cyc` substitutes an
   inline-axis percentage as §5.2.1 does. */
static bool uv_limit(lxb_dom_element_t *el, UvBox box, bool vertical, bool is_max, UvCyclic cyc, CssPx *out)
{
    static const char *const NAMES[2][2] = {
        { "min-width",  "max-width"  },
        { "min-height", "max-height" },
    };
    const char *name = NAMES[vertical ? 1 : 0][is_max ? 1 : 0];
    CssLength len = css_computed_length(el, name);
    CssPx basis;

    /* A LENGTH, WHICH IS ALSO WHERE `min(50vw, 400px)` ARRIVES. css-values-4 §10's math functions are resolved
       by core/css/css_math.h inside the computed value (core/css/css_length.c routes any functional value
       through `css_math_eval`), so a `max-width: min(50vw, 400px)` reaches here as ONE absolute length whose
       `CssPx` already carries the ICB's fact — there is nothing for this component to evaluate and a second
       evaluation here would be the second implementation css_math.h exists to prevent.
       AND css-values-4 §9.1 "Numeric Functions"'S CLAMP IS WHY IT IS NO LONGER AN ASSERT. CSS 2.1
       §10.4 and §10.7 both state the range outright — "negative values for 'min-width' and 'max-width' are
       illegal" — and css-values-4 §5.1 "Range Restrictions and Range Definition Notation" makes a value outside an allowed
       range a DROPPED DECLARATION, so a negative LITERAL still cannot reach here and that half of the assert
       was right. The half that is no longer true is that nothing else can: §9.1 states the opposite rule for a
       math function — "numeric functions returning out-of-range values NEVER cause a declaration to become
       invalid. Instead, the value of a numeric function is clamped to the range allowed in the context it is
       used at computed value time if possible, and at used value time otherwise" — so `max-width: calc(100px -
       200px)` is VALID CSS whose used value is 0, and a page writing it would have crashed an assert about the
       engine's own invariants. The two are told apart by that derivation and not by a flag on the value: a
       negative that reaches here is a top-level calculation's result, because nothing else survives
       css-values-4 §5.1. `css_px_max` and not an `if`: the clamped-away operand's environment facts are
       part of the value's domain at every viewport, including the ones where it floors. */
    if (len.kind == CSS_LENGTH_ABSOLUTE) {
        *out = css_px_max(len.px, css_px(0.0));
        return true;
    }
    if (len.kind == CSS_LENGTH_PERCENTAGE || len.kind == CSS_LENGTH_CALCULATED) {
        DCHECK(len.kind != CSS_LENGTH_PERCENTAGE || len.pct >= 0.0,
               "a NEGATIVE percentage `min-`/`max-` size. css-values-4 §5.1's dropped declaration is what "
               "makes this unreachable for a LITERAL — the two grammars forbid it in the same sentence the "
               "length arm above quotes — and a math function's negative percentage term is "
               "CSS_LENGTH_CALCULATED, which this assert deliberately does not cover because §9.1 clamps that "
               "one after the basis resolves it rather than refusing it here");
        if (!vertical && cyc != UV_CYCLIC_NONE) {
            /* css-sizing-3 §5.2.1: a cyclic max size is "treated ... for the purpose of calculating the box's
               max-content contributions only as that property's initial value", and is otherwise "resolved
               against zero", as a cyclic min size is for both contributions. */
            if (is_max && cyc == UV_CYCLIC_MAX_CONTENT) return false;
            basis = css_px(0.0);
        } else if (!vertical) {
            /* §10.4: "the percentage is calculated with respect to the width of the generated box's
               containing block." */
            basis = used_value_containing_block_width(el);
            DCHECK(basis.px >= 0.0,
                   "CSS 2.1 §10.4's percentage basis is NEGATIVE. The section has a rule for that — \"if the "
                   "containing block's width is negative, the used value is zero\" — and it is UNREACHABLE in "
                   "this component rather than unimplemented: every containing block width here is either the "
                   "initial containing block's (the viewport's, and core/frame/viewport.h asserts that "
                   "positive), a declared non-negative <length>, or §10.3.3's equation, which css-sizing-3 "
                   "§3.3 floors at zero. So a negative one is a derivation that lost an operand, not a page. "
                   "§10.4's OTHER undefined case is a different sentence and is unreachable for the reason "
                   "uv_padding states: \"if the containing block's width depends on this element's width, then "
                   "the resulting layout is undefined in CSS 2.1\"");
        } else if (!used_value_containing_block_height(el, &basis)) {
            /* §10.7's OWN ANSWER for an indefinite basis, which is a rule and not a fallback: "the percentage
               value is treated as '0' (for 'min-height') or 'none' (for 'max-height')". The two properties
               get DIFFERENT answers, which is why the escape is turned into a value here rather than in
               `used_value_containing_block_height`. Both answers are the property's own initial value, so
               `height: auto` on a containing block makes a percentage limit on its children vanish — which is
               why `min-height: 100%` inside an auto-height parent does nothing in every user agent.
               IT TAKES THE MATH FUNCTION WHOLE, and css-values-4 §10.11 "Computed Value" says so in the
               sentence that exists for exactly this: "if there are SPECIAL RULES for computing percentages in a
               value (e.g. the height property), THEY APPLY whenever a math function contains percentages." So
               `min-height: calc(100% - 2rem)` against an indefinite basis is 0 and `max-height: calc(...)` is
               `none`, rather than the percentage half vanishing and the `-2rem` surviving as a limit the author
               never wrote. */
            if (is_max) return false;
            *out = css_px(0.0);
            return true;
        }
        /* §10.11's used-value-time simplification, then §9.1's clamp in that order — the range check needs the
           number the basis produces, which is §9.1's "at used value time otherwise". For a bare percentage both
           operands are already non-negative and the floor is the identity; for a math function it is the whole
           of what makes `max-width: calc(50% - 100px)` a valid declaration on a narrow viewport instead of a
           negative limit that would clamp every box to nothing. */
        *out = css_px_max(css_length_resolve_pct(len, basis), css_px(0.0));
        return true;
    }
    DCHECK(len.kind == CSS_LENGTH_KEYWORD,
           "a `min-`/`max-` size computed to a kind that is none of the four css_length.h defines — "
           "css-sizing-3 §3.1.2 and §3.1.3's grammars admit a length, a percentage, a math function carrying "
           "both, and a keyword, and the arms above have taken the first three");
    switch (len.keyword) {
    case CSS_KEYWORD_NONE:
        DCHECK(is_max, "a `min-` size computed to `none`, which only css-sizing-3 §3.1.3's grammar admits");
        return false;
    case CSS_KEYWORD_AUTO: {
        DCHECK(!is_max, "a `max-` size computed to `auto`, which only css-sizing-3 §3.1.2's grammar admits");
        /* css-flexbox-1 §4.5 "Automatic Minimum Size of Flex Items" IS STATED OVER THE MAIN AXIS AND OVER
           NOTHING ELSE, so a FLEX item's CROSS-axis `min-height: auto` is not its automatic minimum size and
           never was — §4.5's own sentence is "the used value of a MAIN AXIS automatic minimum size on a flex
           item whose computed overflow value is non-scrollable is its content-based minimum size". With no
           module defining the cross axis, css-sizing-3 §3.2 "Sizing Values: …"' own fall-back is the whole
           rule and it is the same one every non-item box below takes: "UNLESS OTHERWISE DEFINED BY THE
           RELEVANT LAYOUT MODULE, however, it resolves to a used value of 0."
           THE CRASH BELOW WAS THEREFORE TOO BROAD BY ONE AXIS, and it is narrowed rather than deleted because
           it is exactly right about the other one and about the other item kind. It was also UNREACHABLE while
           it said so — its own text records that "every arm of §10 crashes for a flex or grid item first" —
           so nothing observed it being wrong, and the diff that makes §9.4 "Cross Size Determination"' step 11
           answer is the diff that makes it reachable. THAT IS THE ORDER THIS NARROWING BELONGS IN rather than
           a tidy-up that could have been landed alone: on its own it has no caller, and one commit later it
           would be the line a `min-height: auto` flex item dies on.
           A grid item's is css-grid-1 §6.6 "Automatic Minimum Size of Grid Items"' answer on both axes, below.
           `uv_flex_item_cross_axis` is what tells the two apart, and it is the same predicate the two routes
           in `uv_pass_size` ask, so a flex item whose cross size step 11 answers and a flex item whose
           `min-height: auto` resolves to zero are the SAME SET by construction rather than by two lists
           agreeing. */
        if (box == UV_BOX_ITEM) {
            lxb_dom_element_t *grid = uv_grid_item_container(el);

            if (grid != NULL) {
                *out = uv_grid_item_automatic_min(el, grid, box, vertical);
                return true;
            }
        }
        if (box == UV_BOX_ITEM && !uv_flex_item_cross_axis(el, box, vertical))
            DFAIL("`min-width`/`min-height` is `auto` on a FLEX or GRID ITEM, which is the one box css-sizing-3 "
                  "§3.2 hands to another module: \"specifies an automatic minimum size. UNLESS OTHERWISE "
                  "DEFINED BY THE RELEVANT LAYOUT MODULE, however, it resolves to a used value of 0.\" "
                  "css-flexbox-1 §4.5 \"Automatic Minimum Size of Flex Items\" is that definition and it is a "
                  "CONTENT-BASED minimum — the item's min-content size, clamped by its specified size "
                  "suggestion and by its natural aspect ratio. THE MIN-CONTENT SIZE IS BUILT "
                  "(core/layout/intrinsic_size.h), so what is missing here is §4.5's clamp and the flex layout "
                  "it is part of, not the measurement. BUILD the flex layout. "
                  "THE SENTENCE THAT STOOD HERE SAID THIS ELEMENT NEVER REACHES HERE — \"every arm of §10 "
                  "crashes for a flex or grid item first\" — AND IT IS HALF RETIRED, which is why it is "
                  "rewritten rather than dropped: a reader who re-derives it will conclude this crash is "
                  "decorative. A `row` container's item on its CROSS axis is now ANSWERED by css-flexbox-1 "
                  "§9.4 \"Cross Size Determination\"' step 11 and REACHES this function, which is exactly "
                  "the case the test above lets past. What still cannot reach this line is the other three: "
                  "a `row` container's item on its MAIN axis returns from `uv_sized` before `uv_limits` is "
                  "called at all, and a `column` container's item still crashes in `uv_pass_size` first");
        /* §3.2, for every other box: "it resolves to a used value of 0". Its very next sentence pins that for
           the boxes this component classifies — "for backwards-compatibility, the resolved value of this
           keyword is zero for boxes of all [CSS2] display types: block and inline boxes, inline blocks, and
           all the table layout boxes" — so this is the spec's number and not CSS 2.1's initial value borrowed
           for a keyword CSS 2.1 does not have. */
        *out = css_px(0.0);
        return true;
    }
    /* css-sizing-3 §3.2 "Sizing Values: …"'s `min-content` AND `max-content` ON A `min-`/`max-` SIZE — "use the
       min-content size in the relevant axis; for a box's BLOCK SIZE, unless otherwise specified, this is
       equivalent to its AUTOMATIC SIZE", and the identical sentence for `max-content`.
       THE AXIS IS THE WHOLE OF THE DIFFERENCE AND §3.2 IS WHERE IT IS STATED, which is a correction worth
       carrying: read off css-sizing-3 §2.1 "Auto Box Sizes" alone the block axis looks like a second intrinsic
       measurement (its max-content block size is "the block size of the content after layout"), but the sizing
       VALUE does not reach for it — §3.2 sends both keywords to the automatic size in that axis, which is what
       `auto` would have produced and which §3.2's own `auto` entry names ("for width/height, specifies an
       automatic size"). So the inline axis reads css-sizing-3 §5.1's two sizes and the block axis reads
       CSS 2.2 §10.6.3's content-based height, and neither is the other turned sideways.
       §3.3's `box-sizing` conversion is applied to both for the reason every other arm applies it: each of the
       three is a CONTENT size and the used value css-sizing-3 §3.3 exposes is the border box's. */
    case CSS_KEYWORD_MIN_CONTENT:
    case CSS_KEYWORD_MAX_CONTENT:
    case CSS_KEYWORD_FIT_CONTENT: {
        CssPx px = vertical ? block_flow_auto_height(el)
                            : intrinsic_keyword_inline_px(el, len.keyword, uv_stretch_fit_content_width(el, box));

        *out = uv_is_border_box(el) ? css_px_add(px, uv_surround_total(uv_surround(el, vertical))) : px;
        return true;
    }
    case CSS_KEYWORD_STRETCH:
        DFAIL("a `min-`/`max-` size is css-sizing-3 §3.2's `stretch`, which \"applies stretch-fit sizing, "
              "attempting to match the size of the box’s margin box to the size of its containing block\" "
              "(§4.2 \"Stretch-fit Sizing: filling the containing block\"). BUILD it over "
              "uv_stretch_fit_content_width");
        return false;
    default:
        DFAILF("a `min-`/`max-` size computed to keyword %u, outside css-sizing-3 §3.1.2's and §3.1.3's sets",
               (unsigned)len.keyword);
        return false;
    }
}

/* css-sizing-4 §4.4 "Min/Max Size Transfers" into an `auto` width of a box with a preferred aspect ratio: a
   `min-height` or `max-height` that is no keyword transferred through the ratio, the minimum "capped by any
   definite preferred or maximum size" and the maximum "floored by any definite preferred or minimum size ... as
   well as by the transferred minimum", each applied where the width's own limit is `auto` or `none`. Chrome 155
   applies them whichever axis is ratio-dependent (`aspect-ratio: 2; max-height: 30px` is 60x30). The block axis
   takes none: its ratio-dependent size is transferred from the used width, which these already clamp. */
static void uv_ratio_transferred_limits(lxb_dom_element_t *el, UvBox box, UvLimits *lim)
{
    bool own_min = !css_computed_length_is(el, "min-width", CSS_KEYWORD_AUTO);
    bool own_max = !css_computed_length_is(el, "max-width", CSS_KEYWORD_NONE);
    CssPx v, tmin = css_px(0.0), floor = own_min ? lim->min : css_px(0.0);
    UvRatio r;

    if (!uv_ratio(el, box, &r) || !uv_len_is_auto(css_computed_length(el, "width"))) return;
    if (css_computed_length(el, "min-height").kind != CSS_LENGTH_KEYWORD &&
        uv_limit(el, box, true, false, UV_CYCLIC_NONE, &v)) {
        tmin = uv_ratio_transfer(el, &r, v, false);
        if (lim->has_max) tmin = css_px_min(tmin, lim->max);
        if (!own_min) lim->min = css_px_max(lim->min, tmin);
    }
    if (!own_max && css_computed_length(el, "max-height").kind != CSS_LENGTH_KEYWORD &&
        uv_limit(el, box, true, true, UV_CYCLIC_NONE, &v)) {
        lim->max = css_px_max(css_px_max(uv_ratio_transfer(el, &r, v, false), floor), tmin);
        lim->has_max = true;
    }
}

/* css-sizing-4 §4.3 "Automatic Content-based Minimum Sizes", which defines `auto` otherwise than css-sizing-3 §3.2's
   0 for a box with a preferred aspect ratio: in the ratio-dependent axis of a box that is not a scroll container,
   "its min-content size capped by its maximum size". A block size's min-content size is its automatic one
   (css-sizing-3 §3.2), §10.6.3's content height: `content` where the caller's walk holds it, else asked of
   block_flow.h. */
static void uv_ratio_automatic_min(lxb_dom_element_t *el, UvBox box, bool vertical, const CssPx *content,
                                   UvLimits *lim)
{
    UvRatio r;
    CssPx m;

    if (!css_computed_length_is(el, vertical ? "min-height" : "min-width", CSS_KEYWORD_AUTO) ||
        !uv_ratio_dependent(el, box, vertical, &r) || scroll_container_is(el))
        return;
    m = content != NULL ? *content : vertical ? block_flow_auto_height(el) : intrinsic_inline_sizes(el).min_content;
    if (uv_is_border_box(el)) m = css_px_add(m, uv_surround_total(uv_surround(el, vertical)));
    if (lim->has_max) m = css_px_min(m, lim->max);
    lim->min = css_px_max(lim->min, m);
}

/* The limits on one axis; `content` is a content extent `uv_ratio_automatic_min` reads instead of asking. */
static UvLimits uv_limits_over(lxb_dom_element_t *el, UvBox box, bool vertical, UvCyclic cyc, const CssPx *content)
{
    UvLimits lim;

    /* CSS 2.1 §10.4: "In CSS 2.1, the effect of 'min-width' and 'max-width' on tables, inline tables, table
       cells, table columns, and column groups is undefined" — and §10.7 says the same of rows and row groups.
       Every one of those is a `UV_BOX_TABLE`, and `uv_sized` returns before this function for every one of
       them, so this asserts the two classifications agree rather than choosing an answer the spec declines to
       give. */
    DCHECK(box != UV_BOX_TABLE,
           "CSS 2.1 §10.4 and §10.7 leave the effect of the four limits on a TABLE BOX undefined, and §17.5's "
           "own algorithms are what decide it — a declared width is a MINIMUM there and CSS 2.1 §17.5.2 Table "
           "width algorithms: the 'table-layout' property may exceed it. `uv_sized` returns a table box's "
           "tentative value before reaching this function, so a table box here means that return and "
           "uv_box_kind's list have come apart");
    lim.min = css_px(0.0);
    lim.max = css_px(0.0);
    lim.has_min = uv_limit(el, box, vertical, false, cyc, &lim.min);
    lim.has_max = uv_limit(el, box, vertical, true, cyc, &lim.max);
    if (!vertical) uv_ratio_transferred_limits(el, box, &lim);
    uv_ratio_automatic_min(el, box, vertical, content, &lim);
    DCHECK(lim.has_min,
           "§10.4 step 3's FLOOR came back absent, and there is no arm that can answer that: `none` is only on "
           "`max-width`/`max-height` (css-sizing-3 §3.1.3), and §3.2 resolves the `min-` pair's `auto` to a "
           "used value of 0. So the floor is always present — an absence here is `uv_limit`'s two properties "
           "having come apart, and reading `min` past it would clamp against an uninitialised limit");
    return lim;
}

static UvLimits uv_limits(lxb_dom_element_t *el, UvBox box, bool vertical, UvCyclic cyc)
{
    return uv_limits_over(el, box, vertical, cyc, NULL);
}

/* CSS 2.1 §10.4 "Minimum and maximum widths: 'min-width' and 'max-width'"'s second algorithm: "for replaced
   elements with an intrinsic ratio and both width and height specified as auto", the limits of both axes
   resolve together through its table, which preserves the ratio where two per-axis clamps would not; §10.7
   delegates both axes' limits to it. True with `*rep` for that element under a limit on either axis, the only
   case in which the table and the per-axis steps can disagree. A flex or grid item's tentative sizes are its
   container's algorithm's, which the table's `w` and `h` are not, so it is refused. */
static bool uv_ratio_table_applies(lxb_dom_element_t *el, UvBox box, bool vertical, CssLength len,
                                   const UvLimits *lim, UvCyclic cyc, ReplacedElement *rep)
{
    UvLimits other;

    if (!uv_len_is_auto(len) || !css_computed_length_is(el, vertical ? "width" : "height", CSS_KEYWORD_AUTO))
        return false;
    *rep = replaced_element_of(el);
    if (!rep->replaced || !rep->has_ratio) return false;
    other = uv_limits(el, box, !vertical, cyc);
    if (!lim->has_max && lim->min.px <= 0.0 && !other.has_max && other.min.px <= 0.0) return false;
    if (box == UV_BOX_ITEM)
        DFAIL("CSS 2.1 §10.4's constraint-violation table over a flex or grid item: its `w` and `h` are \"the "
              "results of the width and height computations ignoring\" the limits, which for an item are its "
              "container's algorithm's. BUILD the table over those tentative sizes");
    return true;
}

/* One limit pair in the content box, which the table's ratio is over (css-sizing-3 §2 "Terminology": a
   preferred aspect ratio "is applied to its content box"); the limits are in css-sizing-3 §3.3's box. */
static void uv_limits_to_content(lxb_dom_element_t *el, UvLimits *lim, bool vertical)
{
    CssPx sur;

    if (!uv_is_border_box(el)) return;
    sur = uv_surround_total(uv_surround(el, vertical));
    lim->min = css_px_max(css_px_sub(lim->min, sur), css_px(0.0));
    if (lim->has_max) lim->max = css_px_max(css_px_sub(lim->max, sur), css_px(0.0));
}

/* §4.2's block size of `el`, whose height is ratio-dependent, as its children's percentages resolve against it:
   its used width through `r`, clamped by a `min-height` or `max-height` that is no keyword, but not by §4.3's
   automatic minimum, which reads the content those percentages size (Chrome 155 resolves a child's `50%` against
   the unfloored size). The content box. */
static CssPx uv_ratio_basis(lxb_dom_element_t *el, const UvRatio *r)
{
    UvBox box = uv_box_kind(el);
    CssPx h = uv_ratio_transfer(el, r, used_value_px(el, "width"), true), v;

    if (css_computed_length(el, "max-height").kind != CSS_LENGTH_KEYWORD &&
        uv_limit(el, box, true, true, UV_CYCLIC_NONE, &v))
        h = css_px_min(h, v);
    if (css_computed_length(el, "min-height").kind != CSS_LENGTH_KEYWORD &&
        uv_limit(el, box, true, false, UV_CYCLIC_NONE, &v))
        h = css_px_max(h, v);
    if (!uv_is_border_box(el)) return h;
    return css_px_max(css_px_sub(h, uv_surround_total(uv_surround(el, true))), css_px(0.0));
}

static CssPx uv_min_of_max(CssPx v, const UvLimits *lim)
{
    return lim->has_max ? css_px_min(v, lim->max) : v;
}

/* The table's resolved size on `vertical`'s axis, in css-sizing-3 §3.3's box, since CSS 2.1 §10.4 continues
   "then apply the rules under 'Calculating widths and margins' above, as if width were computed as this
   value". `w` and
   `h` are §10.3.2's and §10.6.2's arms with both sizes `auto`, taken here rather than through used_value_px,
   whose other axis would ask this table back. Every `h/w` and `w/h` is the ratio: each tentative pair is a
   natural pair or one natural size and the ratio. The two-violation rows are tested first, so the eleven rows
   partition; their `max-width/w ≤ max-height/h` is compared cross-multiplied, which a zero `w` cannot divide. */
static CssPx uv_ratio_table(lxb_dom_element_t *el, const ReplacedElement *rep, UvBox box, bool vertical,
                            UvCyclic cyc)
{
    UvLimits lw = uv_limits(el, box, false, cyc), lh = uv_limits(el, box, true, cyc);
    double r = rep->ratio;
    CssPx w, h, rw, rh, out;
    bool w_over, w_under, h_over, h_under;

    DCHECK(rep->has_ratio && r > 0.0, "CSS 2.1 §10.4's table was asked of a replaced element without a ratio");
    if (rep->has_width) w = rep->width;
    else if (rep->has_height) w = css_px_scale(rep->height, r);
    else w = used_value_replaced_auto_width_px(el, rep);
    h = rep->has_height ? rep->height : css_px_scale(w, 1.0 / r);
    uv_limits_to_content(el, &lw, false);
    uv_limits_to_content(el, &lh, true);
    /* "Take the max-width and max-height as max(min, max) so that min ≤ max holds true." */
    if (lw.has_max) lw.max = css_px_max(lw.min, lw.max);
    if (lh.has_max) lh.max = css_px_max(lh.min, lh.max);
    w_over = lw.has_max && w.px > lw.max.px;
    w_under = w.px < lw.min.px;
    h_over = lh.has_max && h.px > lh.max.px;
    h_under = h.px < lh.min.px;
    rw = w;
    rh = h;
    if (w_over && h_over) {
        if (lw.max.px * h.px <= lh.max.px * w.px) {
            rw = lw.max;
            rh = css_px_max(lh.min, css_px_scale(lw.max, 1.0 / r));
        } else {
            rw = css_px_max(lw.min, css_px_scale(lh.max, r));
            rh = lh.max;
        }
    } else if (w_under && h_under) {
        if (lw.min.px * h.px <= lh.min.px * w.px) {
            rw = uv_min_of_max(css_px_scale(lh.min, r), &lw);
            rh = lh.min;
        } else {
            rw = lw.min;
            rh = uv_min_of_max(css_px_scale(lw.min, 1.0 / r), &lh);
        }
    } else if (w_under && h_over) {
        rw = lw.min;
        rh = lh.max;
    } else if (w_over && h_under) {
        rw = lw.max;
        rh = lh.min;
    } else if (w_over) {
        rw = lw.max;
        rh = css_px_max(css_px_scale(lw.max, 1.0 / r), lh.min);
    } else if (w_under) {
        rw = lw.min;
        rh = uv_min_of_max(css_px_scale(lw.min, 1.0 / r), &lh);
    } else if (h_over) {
        rw = css_px_max(css_px_scale(lh.max, r), lw.min);
        rh = lh.max;
    } else if (h_under) {
        rw = uv_min_of_max(css_px_scale(lh.min, r), &lw);
        rh = lh.min;
    }
    out = vertical ? rh : rw;
    DCHECK(out.px >= 0.0, "CSS 2.1 §10.4's table resolved a negative size from non-negative operands");
    if (!uv_is_border_box(el)) return out;
    return css_px_add(out, uv_surround_total(uv_surround(el, vertical)));
}

/* ---- CSS 2.1 §10.3.2's LAST ARM AND §10.6.2's, WHICH ARE ONE RECTANGLE STATED TWICE ------------------------
   §10.3.2 "Inline, replaced elements": "Otherwise, if 'width' has a computed value of 'auto', but none of the
   conditions above are met, then the used value of 'width' becomes 300px. If 300px is TOO WIDE TO FIT THE
   DEVICE, UAs should use the width of the largest rectangle that has a 2:1 ratio and fits the device instead."
   §10.6.2 "Inline replaced elements, block-level replaced elements in normal flow, 'inline-block' replaced
   elements in normal flow and floating replaced elements": "Otherwise, if 'height' has a computed value of
   'auto', but none of the conditions above are met, then the used value of 'height' must be set to the height
   of the largest rectangle that has a 2:1 ratio, has a height not greater than 150px, and has a WIDTH NOT
   GREATER THAN THE DEVICE WIDTH."
   The two sentences describe ONE 2:1 rectangle — 300 by 150 — capped by the device, which is why they are one
   function and not a constant written at each of the two arms.

   THE DEVICE IS THE OUTPUT DISPLAY, NOT THE VIEWPORT, and CSS 2.1 says so in its own vocabulary: §9.1.1 "The
   viewport" defines the viewport as "a window or other viewing area ON THE SCREEN", so the screen is the thing
   the window is on and the two are different rectangles. This engine already answers "the device" from
   core/frame/screen.h at the one other place that asks for it — the `device-width` media feature, whose
   evaluator reads that component and whose own header records that it held a second literal 1920 until it
   existed — and one fact answered from two places is the defect CLAUDE.md §per-realm names.
   Reading it from the VIEWPORT would also be a definition of itself here: core/frame/viewport.c derives a
   child navigable's viewport FROM this number, so a default replaced size that was a function of the viewport
   would be a function of the default replaced size.

   THE ANSWER CARRIES NO ENVIRONMENT FACT, AND THAT IS THE ASSERT RATHER THAN AN OMISSION. css_length.h makes
   `CSS_ENV_NONE` a POSITIVE statement — the value's domain is a single point — and it is one here only because
   the device clause does NOT bind: the modelled display is far larger than the rectangle, so the answer is 300
   by 150 at every point of the domain the model admits and there is no arm a page could take. The moment a
   narrower display is modelled that stops being true, and the DCHECK below fires naming what has to be built:
   the device's own dimensions would then have to become a `CssEnvFact` (core/css/css_length.h) with a row in
   core/frame/viewport.c's seam, and that row's source key must be screen.c's own `screen.width` rather than a
   per-document one, because a Screen member IS its own source and a page reading `screen.width` and a page
   measuring an image would otherwise fork two identities for one fact. */
#define UV_DEFAULT_REPLACED_WIDTH  300.0
#define UV_DEFAULT_REPLACED_HEIGHT 150.0

CssPx used_value_default_replaced_size(bool vertical)
{
    /* The largest 2:1 rectangle that fits a `w` by `h` device is `min(w, 2h)` wide, so the clause binds
       exactly when the display is narrower than 300 or shorter than 150. */
    DCHECK(display_screen().width >= UV_DEFAULT_REPLACED_WIDTH && display_screen().height >= UV_DEFAULT_REPLACED_HEIGHT,
           "CSS 2.1 §10.3.2's \"if 300px is TOO WIDE TO FIT THE DEVICE\" and §10.6.2's \"a width not greater "
           "than the device width\" have become REACHABLE: core/frame/screen.h now models a display smaller "
           "than the 300 x 150 rectangle, so the default replaced size is the largest 2:1 rectangle that fits "
           "it and is a FUNCTION OF THE DEVICE. Two things follow and neither is arithmetic. The size is no "
           "longer a single-point domain, so it must carry the device's dimensions as environment facts — a "
           "`CssEnvFact` row in core/css/css_length.h and a row in core/frame/viewport.c's seam whose member "
           "name is screen.c's own `screen.width`/`screen.height` and NOT a per-document key, because a Screen "
           "member is its own source (core/frame/screen.c) and two spellings of one fact fork one predicate "
           "twice. And core/frame/viewport.c derives a CHILD NAVIGABLE's viewport from this number, so the "
           "viewport would become a function of the device too. BUILD the fact, then this becomes "
           "`css_px_min` over it");
    return css_px(vertical ? UV_DEFAULT_REPLACED_HEIGHT : UV_DEFAULT_REPLACED_WIDTH);
}

/* ---- the used value ------------------------------------------------------------------------------------- */

/* THE ONE PARAMETER THAT MAKES §10.4 A SECOND PASS RATHER THAN A `min`. Every function below whose name starts
 * `uv_pass_` runs §10.3/§10.6's rules WITH A GIVEN COMPUTED SIZE, handed in as a `CssLength`, and §10.4/§10.7
 * are then literally their own sentence: "the rules above are applied again, but this time USING THE COMPUTED
 * VALUE OF 'max-width' AS THE COMPUTED VALUE FOR 'width'". `uv_sized` is that outer algorithm.
 *
 * WHY THE SIZE IS A PARAMETER AND NOT A READ, WHICH IS THE WHOLE DESIGN. §10.3.3's margin rules BRANCH ON IT:
 * rule 5 ("if 'width' is set to 'auto', any other 'auto' values become '0'") gives an `auto` margin 0, while
 * rules 4 and 6 give it the SLACK. So `margin: 0 auto; max-width: 1200px` on an `auto`-width container — the
 * centred wrapper on most of the web — is centred only if the margin rules see §10.4's SUBSTITUTED width and
 * not the computed `auto`. If each function re-read the property instead, the tentative pass (step 1, run
 * WITHOUT the limits) would have to ask §10.4 for the very answer it is computing, and the recursion would not
 * terminate. Threading it makes both passes well-founded: step 1 runs with the raw computed value, and the
 * substituted pass runs with an absolute length, which takes the declared arm and asks for no margins at all.
 *
 * IT IS ALSO WHY THE SECOND PASS COSTS NOTHING ON THE HEIGHT AXIS. §10.6.3's content-based height is a walk
 * over the whole subtree; the substituted pass never runs it, because the substituted value is a length. So a
 * declared `min-height` on every level of a tree adds one walk in total, not one per level. */

static CssPx uv_margin(lxb_dom_element_t *el, const char *name, const char *opposite, CssLength len, UvBox box,
                       const CssLength *size_len);
static CssPx uv_pass_size(lxb_dom_element_t *el, CssLength len, UvBox box, bool vertical);

/* CSS 2.1 §10.3.3's rules 2, 4 and 6 — the used value of a horizontal `auto` margin on a block-level box in
   normal flow whose `width` is NOT `auto`, which is one computation and not three:
     rule 4, "if there is exactly one value specified as 'auto', its used value follows from the equality" —
       the margin takes all the slack;
     rule 6, "if both 'margin-left' and 'margin-right' are 'auto', their used values are equal" — they split
       it, which is what `margin: 0 auto` means;
     rule 2, "If 'width' is not 'auto' and 'border-left-width' + 'padding-left' + 'width' + 'padding-right' +
       'border-right-width' (plus any of 'margin-left' or 'margin-right' that are not 'auto') is larger than
       the width of the containing block, then any 'auto' values for 'margin-left' or 'margin-right' are, for
       the following rules, treated as zero" — which is exactly the slack being negative. THE FIVE PER-SIDE
       TERMS ARE THE SPEC'S OWN AND WERE COMPRESSED HERE TO "border + padding + width", which read as a
       paraphrase of the equation above and is not one: the equation is over SEVEN terms including both
       margins, and rule 2's antecedent is the same sum with the two margins moved into its parenthetical. The
       clause beneath this list was right either way, so what the compression cost was a reader's ability to
       check it.
   THE SIGN TEST RUNS ON THE EXAMPLE, and that is css_length.h's stated layering rather than a shortcut past
   it: the containing block's width may be the viewport's, so `slack < 0` is a question the environment could
   answer either way, and it is decided here on the modelled viewport exactly as Media Queries §4 decides
   `(max-width: 768px)` on the same number. The fact rides the result either way, so the page's own branch on
   the margin still forks both worlds.
   `used_size` IS THE PASS'S OWN USED WIDTH, not a re-read of the property — see the note above `uv_margin`'s
   declaration. It is the size in the box css-sizing-3 §3.3 exposes, which is why the surround is added only
   under `content-box`: the equation's `inner` is the box's OUTER width and under `border-box` the used value
   already is one. Asking `uv_content_size` for it instead would re-enter §10.4 through `used_value_px` and
   step 1 would ask for its own answer. */
static CssPx uv_block_auto_margin(lxb_dom_element_t *el, const char *name, const char *opposite, UvBox box,
                                  const CssLength *size_len, CssPx used_size)
{
    UvSurround s = uv_surround(el, false);
    CssPx cb = used_value_containing_block_width(el);
    CssPx inner = uv_is_border_box(el) ? used_size : css_px_add(used_size, uv_surround_total(s));
    CssLength ol = css_computed_length(el, opposite);
    bool both = uv_len_is_auto(ol);
    /* The OTHER margin is resolved in THIS pass — `uv_margin` with the same `size_len` — and never through
       `used_value_px`, which would run §10.4's whole algorithm again for a value this pass already fixed. It
       cannot recurse back here: this margin is `auto`, so §10.3.3's over-constrained case (which needs BOTH
       margins non-auto) is false for it and the opposite's non-auto arms answer from its own length. */
    CssPx other = both ? css_px(0.0) : uv_margin(el, opposite, name, ol, box, size_len);
    CssPx slack = css_px_sub(css_px_sub(cb, inner), other);

    if (slack.px < 0.0) return css_px(0.0);              /* rule 2 */
    return both ? css_px_scale(slack, 0.5) : slack;      /* rule 6, then rule 4 */
}

/* A grid item's `auto` margin on one axis, css-grid-1 §10.2 "Aligning with auto margins": "auto margins in
   either axis absorb positive free space prior to alignment via the box alignment properties", as CSS 2.1
   §10.3.3's rules 4 and 6 do (one takes it all, two split it equally), and "overflowing grid items resolve their
   auto margins to zero". The free space is the grid area's extent less the item's border box and its `other`
   margin where that one is not `auto`; the item's size reads its `auto` margins as zero, so the border box is
   asked without this. "During calculations of grid track sizes, auto margins are treated as 0": the area's
   height is no basis while its rows are sized (`used_value_containing_block_height`), and that is when a row's
   contribution reads the margin. `name` and `opposite` are this margin's pair on `vertical`'s axis. */
static CssPx uv_grid_item_auto_margin(lxb_dom_element_t *el, bool vertical, CssLength other, const char *name,
                                      const char *opposite)
{
    bool both = uv_len_is_auto(other);
    CssPx area, free_space;

    DCHECK(name != NULL && opposite != NULL, "a grid item's auto margin was resolved without its pair's names");
    if (vertical) {
        if (!used_value_containing_block_height(el, &area)) {
            DCHECK(layout_job_grid_rows_sizing(uv_grid_item_container(el)),
                   "a grid area's height came back indefinite outside its rows' sizing; css-grid-1 §11 makes "
                   "it definite once they are sized");
            return css_px(0.0);
        }
    } else {
        area = used_value_containing_block_width(el);
    }
    free_space = css_px_sub(area, used_value_border_edge_px(el, vertical));
    if (!both) free_space = css_px_sub(free_space, uv_margin(el, opposite, name, other, UV_BOX_ITEM, NULL));
    if (free_space.px <= 0.0) return css_px(0.0);
    return both ? css_px_scale(free_space, 0.5) : free_space;
}

/* The used value of margin `name` computed as `len`, whose opposite on the same axis is `opposite`; the name
   decides the axis. The opposite is read because §10.3.3's over-constraint and §10.3.3's and css-flexbox-1
   §9.6 step 13's `auto` rules are statements about the pair together. `size_len` is the `width` §10.3.3's
   rules run with, §10.4's substituted value where the clamp bound, so every "is `width` auto" below asks it
   and never the property. It is NULL where no section reads a width (`uv_margin_reads_width`): the vertical
   axis, whose §10.6.3 `auto` is 0 outright, and §10.3.1's, §10.3.5's and §10.3.9's boxes, which state a
   horizontal `auto` as 0 and have no equation to be over-constrained by. */
static CssPx uv_margin(lxb_dom_element_t *el, const char *name, const char *opposite, CssLength len, UvBox box,
                       const CssLength *size_len)
{
    bool vertical;

    DCHECKF(name != NULL && opposite != NULL && strcmp(flex_margin_opposite(name), opposite) == 0,
            "a margin was resolved as `%s` with `%s` as its opposite; both are named on either axis, and "
            "css-flexbox-1 §9.6 step 13 and CSS 2.1 §10.3.3 both tell the two apart",
            name ? name : "(null)", opposite ? opposite : "(null)");
    vertical = strcmp(name, "margin-top") == 0 || strcmp(name, "margin-bottom") == 0;
    /* AND THE WIDTH IS PRESENT EXACTLY WHERE A SECTION READS IT, which is the half of this contract that used
       to be stated as "all three go together" and was therefore satisfied by a caller resolving a used width
       for a box that has none. Two-sided on purpose: a NULL where a section reads it is a dereference this
       function would make, and a value where none does is §10.3.3's equation run to produce a number nothing
       looks at — which for an inline box is not merely wasted, it is unanswerable. */
    DCHECK((size_len != NULL) == (!vertical && uv_margin_reads_width(box)),
           "a margin was resolved with the pass's `width` present where no section reads it, or absent where "
           "one does. §10.3.3's and §10.3.7's margin rules are stated over a constraint equation with 'width' "
           "in it and the two box types §10 does not own solve one of their own; §10.3.1, §10.3.5 and §10.3.9 "
           "state a horizontal `auto` margin as 0 outright and §10.6.3 does the same on the vertical axis, so "
           "neither has a width to be run with — and §10.3.1's box does not have one at all");
    if (len.kind == CSS_LENGTH_ABSOLUTE) {
        /* §10.3.3's OVER-CONSTRAINED case is the one configuration in CSS 2.1 in which a non-auto margin's
           used value differs from its computed value: a block-level non-replaced box in normal flow whose
           `width` and both horizontal margins are all non-auto cannot satisfy the equation, and the spec
           resolves it by IGNORING one of the two — "if the 'direction' property of the containing block has
           the value 'ltr', the specified value of 'margin-right' is ignored and the value is calculated so as
           to make the equality true. If the value of 'direction' is 'rtl', this happens to 'margin-left'
           instead" — and recomputing it so the equality holds.
           ALL THREE HAVE TO BE NON-AUTO for the box to be over-constrained, which is why the OTHER margin is
           read: "if there is exactly one value specified as 'auto', its used value follows from the equality",
           so `margin-left: 10px; margin-right: auto; width: 100px` is not over-constrained at all and
           `margin-left`'s used value is the 10px it computed to.
           THE `width` HERE MAY BE §10.4's SUBSTITUTED ONE: a declared `max-width` that bound turns an `auto`
           width into a length for the whole second pass, so a box that was not over-constrained on step 1 can
           be over-constrained on step 2 — which is the case the spec's own "the rules above are applied again"
           creates and is why this test reads the pass's length rather than the property.
           THE MARGIN THAT IS *NOT* IGNORED KEEPS ITS COMPUTED VALUE, which is why this arm returns before the
           equality is solved for the other one. The ignored margin's used value is the containing block's
           width minus the six terms the equation's other side names, and every one of those is read HERE
           rather than through `used_value_px` — that entry would re-run §10.4's whole algorithm for values
           this pass has already fixed, and its own §10.3.3 pass would re-enter this test with the two margins'
           roles swapped, which is a recursion with no base case. */
        if (!vertical && box == UV_BOX_BLOCK_FLOW && !uv_len_is_auto(*size_len) &&
            !css_computed_length_is(el, opposite, CSS_KEYWORD_AUTO)) {
            bool ignored = strcmp(name, used_value_containing_block_ends_at_leading(el, false) ? "margin-left"
                                                                                               : "margin-right") == 0;

            DCHECK(strcmp(name, "margin-left") == 0 || strcmp(name, "margin-right") == 0,
                   "§10.3.3's over-constrained case was reached for a margin that is not one of the two the "
                   "equation names. The horizontal pair is `margin-left` and `margin-right`; the caller's own "
                   "`vertical` test is what separates the axes, so the two have come apart");
            if (ignored) {
                UvSurround s = uv_surround(el, false);
                CssPx used_size = uv_pass_size(el, *size_len, box, false);
                CssPx inner = uv_is_border_box(el) ? used_size : css_px_add(used_size, uv_surround_total(s));
                CssLength ol = css_computed_length(el, opposite);
                CssPx other;

                /* EAGERLY, AND IT USED TO STAND UNDER THE LINE IT GUARDS — which made it a NON-CHECK wearing
                   the syntax of one. The dispatch below is two-way (`ABSOLUTE` or resolve), so a keyword goes
                   to `css_length_resolve_pct`, whose OWN refusal aborts on exactly the state this assert
                   names. For every input that would falsify it the callee therefore fired FIRST, and this
                   line could not run at any revision: the population it was written for is the one population
                   it never saw. CLAUDE.md's rule is that an invariant is asserted at its ORIGIN, and the
                   origin of this one is HERE — the caller that knows the property name and holds the pair of
                   margins — not in a shared entry sixteen call sites reach. The keyword is printed because it
                   is the whole of what separates the repairs: `auto` means this arm's own guard above has
                   come apart, and anything else means a cascade layer answered with a value §8.3's
                   <margin-width> does not have. */
                DCHECKF(ol.kind == CSS_LENGTH_ABSOLUTE || ol.kind == CSS_LENGTH_PERCENTAGE ||
                            ol.kind == CSS_LENGTH_CALCULATED,
                        "`%s` computed to the keyword `%s`: §10.3.3's over-constrained case read the OPPOSITE "
                        "margin and found a keyword. The test above has already established that it is not "
                        "`auto`, and CSS 2.1 §8.3's <margin-width> grammar admits a length, a percentage and "
                        "`auto` and nothing else",
                        opposite, ol.kind == CSS_LENGTH_KEYWORD ? css_keyword_name(ol.keyword) : "-");
                other = ol.kind == CSS_LENGTH_ABSOLUTE
                            ? ol.px
                            : css_length_resolve_pct(ol, used_value_containing_block_width(el));
                /* NOT FLOORED AT ZERO, and that is §10.3.3's own arithmetic rather than an omission: the
                   sentence is "the value is calculated so as to make the equality true", and a box whose
                   declared width and other margin already exceed the containing block makes that value
                   negative. css-sizing-3 §3.3's floor is stated of the CONTENT box, which this is not. */
                return css_px_sub(css_px_sub(used_value_containing_block_width(el), inner), other);
            }
        }
        return len.px;
    }
    /* CSS 2.1 §8.3: a percentage margin "is calculated with respect to the WIDTH of the generated box's
       containing block. NOTE THAT THIS IS TRUE FOR 'margin-top' AND 'margin-bottom' AS WELL." So the axis is
       not asked: a vertical margin resolves against the same horizontal measure, which is the counter-intuitive
       half of the rule and the reason this arm takes no `vertical`. A math function carrying BOTH terms
       (`margin-left: calc(50% - 1rem)`) resolves against that same basis in one step — css-values-4 §10.11
       "Computed Value" left the percentage in the function and §5.6 "Mixing Percentages and Dimensions" adds
       the two here.
       AND IT IS THE ONE BOX-MODEL LENGTH THAT IS NOT CLAMPED, which is §8.3's own sentence and not an omission:
       "negative values for margin properties are allowed, but there may be implementation-specific limits". So
       css-values-4 §9.1 "Numeric Functions"'s clamp has no range to clamp to on this property, and a
       `calc(1rem - 100%)` that comes out negative IS the used value. */
    if (len.kind == CSS_LENGTH_PERCENTAGE || len.kind == CSS_LENGTH_CALCULATED)
        return css_length_resolve_pct(len, used_value_containing_block_width(el));
    DCHECK(uv_len_is_auto(len),
           "a margin's computed value is neither a length, nor a percentage, nor `auto` — CSS 2.1 §8.3's "
           "<margin-width> grammar admits exactly those three, and lexbor validates the declaration against "
           "it, so a fourth form here is a serializer that produced something the grammar does not");
    if (vertical) {
        /* §10.6.3: "If 'margin-top', or 'margin-bottom' are 'auto', their used value is 0." */
        if (box == UV_BOX_BLOCK_FLOW) return css_px(0.0);
        /* A flex item: css-flexbox-1 §9.6 step 13 or §9.5 step 12 (core/layout/flex_position.h). */
        if (box == UV_BOX_ITEM && uv_flex_item_container(el, box) != NULL)
            return flex_position_item_margin(uv_flex_item_container(el, box), el, name);
        if (box == UV_BOX_ITEM && uv_grid_item_container(el) != NULL)
            return uv_grid_item_auto_margin(el, true, css_computed_length(el, opposite), name, opposite);
        DFAIL("a vertical margin computes to `auto` on a box none of CSS 2.1 §10.6.3, css-flexbox-1 §9.5 and §9.6 "
              "and css-grid-1 §10.2 covers; §10.6.1 says nothing of an inline box's vertical margins, and an "
              "absolutely positioned box's are §10.6.4's, which `used_value_px` routes to `uv_abs_solve`. BUILD "
              "the section this box's type names (uv_box_kind)");
        return css_px(0.0);
    }
    /* THREE SECTIONS STATE THE MARGIN OUTRIGHT and the rest solve an equation instead, which is why the box
       type is what this arm branches on. §10.3.1 "Inline, non-replaced elements" and §10.3.9 "'Inline-block',
       non-replaced elements in normal flow" each say "A computed value of 'auto' for 'margin-left' or
       'margin-right' becomes a used value of '0'", and §10.3.5 "Floating, non-replaced elements" says the same
       thing in its own words — "If 'margin-left', or 'margin-right' are computed as 'auto', their used value
       is '0'" — which is why it is three sections and not one sentence quoted three times;
       §10.3.3 says it too, but only in its rule 5, "if 'width' is set to 'auto', any other 'auto' values
       become '0'" — with a non-auto `width` its `auto` margins take the slack instead. A FOURTH BOX TYPE
       REACHES THE SAME 0 THROUGH §10.3.9 rather than through a fourth sentence: css-grid-1 §5.2 sizes an
       inline-level grid container "as an atomic inline-level box (such as an inline-block)" and css-flexbox-1
       §9.2 sends an inline-level flex container to its formatting context's rules, so §10.3.9 IS their margin
       section — and this is the arm where that delegation pays, because it answers `margin-left: auto` on an
       `inline-flex` with the 0 the spec states while the box's WIDTH is still an unbuilt intrinsic size.
       IT USED TO BE `uv_margin_reads_width`'S OWN LIST NEGATED, on the argument that it IS the same question
       — a section that states the margin outright is exactly a section with no equation to read a width from
       — and that a box type added to one list and not the other would take this arm's 0 while the caller
       resolved a width for it, or the reverse. THAT ARGUMENT HELD FOR FOUR BOX TYPES AND A FIFTH BROKE IT:
       `UV_BOX_ITEM` reads no width AND is not stated as a flat 0, so the two questions want opposite answers
       and the negation would answer this arm with a 0 css-flexbox-1 §9.5 does not state. See
       `uv_margin_is_flat_zero` for both questions and for the crash the one-bit spelling produced. */
    if (uv_margin_is_flat_zero(box)) return css_px(0.0);
    if (box == UV_BOX_BLOCK_FLOW) {
        /* Rule 5's condition is asked of the PASS's width, so `margin: 0 auto` under a `max-width` that bound
           reaches rules 4 and 6 and centres the box — with the raw computed `auto` it would take rule 5 and
           both margins would be 0, which is the whole of what a centred wrapper looks wrong as. The pass's
           USED width is derived from that same length by the same rules, which for a non-auto length is the
           declared arm and therefore neither a walk nor a recursion. */
        if (uv_len_is_auto(*size_len)) return css_px(0.0);
        return uv_block_auto_margin(el, name, opposite, box, size_len,
                                    uv_pass_size(el, *size_len, box, false));
    }
    if (box == UV_BOX_TABLE) {
        TableBoxKind kind = uv_table_box_kind(el);
        char nbuf[160];

        /* THIS ARM COVERS NINE of CSS 2.1 §17.2 The CSS table model's ten box types and they do not have one
           answer, which is what the single message that stood here got wrong: it named the table wrapper box
           for a `<td>` as readily as for a `<table>`, and §17.5 Visual layout of table contents says of the
           internal boxes that "internal table elements do not have margins" at all.
           THE TENTH IS THE CAPTION AND IT NO LONGER REACHES THIS ARM, because `uv_box_kind` classifies it as
           block-level in normal flow (§17.4 Tables in the visual formatting model: "rendered as normal block
           boxes inside the table wrapper box"). Its `auto` margins take §10.3.3's rules 4 and 6 over the
           block-level arm above, and the SLACK those rules divide is the wrapper's content edge, which
           `used_value_containing_block_width` answers. The arm that stood here for it is deleted with the
           classification that sent it here. */
        if (table_box_kind_is_internal(kind))
            DFAILF("%s: a horizontal `auto` margin on an INTERNAL table box, which CSS 2.1 §17.5 Visual "
                   "layout of table contents says has NO margin to resolve — \"internal table elements do not "
                   "have margins\" — so this is not an unbuilt algorithm but a call that should not have been "
                   "made: CSSOM §9 Resolved Values' first conjunct is that the property APPLIES to the "
                   "element, and core/css/css_property_applies.c decides that same sentence. The two have "
                   "come apart, and the used value §10.3.3 would compute here is a share of a slack this box "
                   "has no margin to take",
                   box_subject(el, nbuf, sizeof nbuf));
        DCHECK(kind != TABLE_BOX_CAPTION,
               "a CAPTION box reached CSS 2.1 §17.5's `auto`-margin refusals. §17.4 Tables in the visual "
               "formatting model gives it its own margin areas and renders it as a normal block box in the "
               "wrapper, so §10.3.3's rules 4 and 6 divide the wrapper's slack for it and `uv_box_kind` sends "
               "it to the block-level arm above. A caption here is that classification having come apart");
        /* A TABLE BOX'S `auto` MARGIN IS THE WRAPPER'S, AND IT IS ANSWERED HERE RATHER THAN REFUSED — CSS 2.1
           §17.5.2 Table width algorithms: the 'table-layout' property says so in its own last sentence.
           §17.5.2's second paragraph is the handover ("Note that this section overrides the rules that apply
           to calculating widths as described in section 10.3"), and its handback names THIS case as the
           worked example: "However, once the calculated value of 'width' for the table is found (using the
           algorithms given below or, when appropriate, some other UA dependent algorithm) then the other
           parts of section 10.3 do apply. Therefore a table can be centered using left and right 'auto'
           margins, for instance."
           SO §10.3.3's RULES RUN, AND THEY RUN OVER THE WRAPPER, WHICH IS WHY THIS IS THE BLOCK-LEVEL ARM'S
           OWN CODE AND NOT A SECOND EQUATION. §17.4 Tables in the visual formatting model uses `margin-*` on
           the wrapper and every other non-inheritable value on the table box, and gives the wrapper's width as
           "the border-edge width of the table box inside it" — so the equation's `width` term IS the table
           box's border box, which is exactly the `inner` `uv_block_auto_margin` derives from the used size it
           is handed. The wrapper has no border and no padding of its own to add (§17.4's "the initial values
           are used instead"), so the two boxes' equations have the identical seven terms and there is nothing
           here to write a second time.
           RULE 5 IS THE ONE THING THE BLOCK ARM DOES THAT THIS MUST NOT. "If 'width' is set to 'auto', any
           other 'auto' values become '0'" is stated over a width §10.3 SOLVES, and §17.5.2 has already found
           this one — its own sentence above is that a table with `width: auto` "will not automatically size
           to fill its containing block" and can still be centred. Guarding on the declared length here would
           answer 0 for `table { margin: 0 auto }`, which is the single most common table declaration on the
           web. */
        {
            bool block_level = table_wrapper_is_block_level(css_computed_display(el));

            /* §17.4: "The table wrapper box is a 'block' box if the table is block-level, and an
               'inline-block' box if the table is inline-level." An `inline-table`'s wrapper is therefore
               §10.3.9 "'Inline-block', non-replaced elements in normal flow"'s box, whose own sentence is "A
               computed value of 'auto' for 'margin-left' or 'margin-right' becomes a used value of '0'" — no
               equation, no slack, and nothing of §10.3.3 to run. The two halves of §17.4's one sentence are
               two different sections here, which is why the predicate is asked and not assumed. */
            if (!block_level) return css_px(0.0);
            return uv_block_auto_margin(el, name, opposite, box, size_len,
                                        uv_pass_size(el, *size_len, box, false));
        }
    }
    /* A flex item's `auto` margin is css-flexbox-1 §9.5 step 12's share of its line's free space on the main
       axis and §9.6 step 13's on the cross axis; core/layout/flex_position.h answers both by the margin's
       name, so a `column` container's `margin-left` takes §9.6's. */
    if (box == UV_BOX_ITEM) {
        lxb_dom_element_t *container = uv_flex_item_container(el, box);

        if (container != NULL) return flex_position_item_margin(container, el, name);
        DCHECK(uv_grid_item_container(el) != NULL,
               "an item box's horizontal `auto` margin belongs to neither a flex nor a grid container — "
               "uv_box_kind classifies an item by one of the two");
        return uv_grid_item_auto_margin(el, false, css_computed_length(el, opposite), name, opposite);
    }
    DFAIL("a horizontal `auto` margin reached the end of §10.3's per-box-type dispatch. Every box type returns "
          "above but an absolutely positioned one, whose margins `used_value_px` routes to CSS 2.1 §10.3.7's "
          "solve (`uv_abs_margins`) before this function is called, so `uv_box_kind`'s list and that routing "
          "have come apart");
    return css_px(0.0);
}

/* CSS 2.1 §8.4: a percentage padding "is calculated with respect to the WIDTH of the generated box's
   containing block, EVEN FOR 'padding-top' and 'padding-bottom'" — so, as for a margin, the axis is not asked.
   §8.4's other sentence is the one this component cannot yet be asked to break: "if the containing block's
   width depends on this element, then the resulting layout is undefined in CSS 2.1". A SHRINK-TO-FIT width IS
   such a containing block — §10.3.5's two intrinsic terms are functions of the box's own content — so the
   sentence is now live rather than vacuous, and what keeps it unreachable is a property of the walk that
   produces one: core/layout/intrinsic_size.c crashes for EVERY element child, so a box whose shrink-to-fit
   width exists at all has no element descendant, and there is therefore no element for it to be the containing
   block of. The day §5.2's contributions make an element child measurable, this becomes reachable in the same
   diff, and §8.4's "undefined" is what it has to answer with — a real arm to build, not a case that vanished. */
/* css-values-4 §9.1 "Numeric Functions"'s clamp of a padding at used-value time. CSS 2.1 §8.4 states the range
   in words: "unlike margin properties, values for padding values cannot be negative", and css-values-4 §5.1
   "Range Restrictions and Range Definition Notation" makes a negative literal a dropped declaration, so a
   negative here is a math function's top-level result, which §9.1 says "never cause[s] a declaration to become
   invalid". `css_px_max` and not an `if`, so the clamped-away operand's environment facts stay in the domain:
   `calc(2% - 1rem)` is a function of the containing block and of the reader's default font size at the
   viewports where it floors as well as at the ones where it does not. */
static CssPx uv_padding_floor(CssPx used)
{
    return css_px_max(used, css_px(0.0));
}

static CssPx uv_padding(lxb_dom_element_t *el, CssLength len)
{
    CssPx used;

    /* §8.4's THIRD shape, and it is the same sentence as the second: css-values-4 §10.11 "Computed Value"
       leaves a math function's percentage term unresolved at computed-value time, so `padding: calc(1rem + 2%)`
       arrives as a length AND a percentage and resolves against §8.4's one basis in one step. */
    if (len.kind == CSS_LENGTH_ABSOLUTE) {
        used = len.px;
    }
    else {
        DCHECK(len.kind == CSS_LENGTH_PERCENTAGE || len.kind == CSS_LENGTH_CALCULATED,
               "a padding's computed value is neither a length, a percentage, nor a math function carrying "
               "both. CSS 2.1 §8.4's <padding-width> grammar has no `auto` and no keyword at all — a padding "
               "is a length or a percentage and nothing else — so this is a value lexbor's own validation "
               "should have dropped");
        used = css_length_resolve_pct(len, used_value_containing_block_width(el));
    }
    return uv_padding_floor(used);
}

/* CSS 2.1 §10.3.3's RULE 5 — "if 'width' is set to 'auto', any other 'auto' values become '0' and 'width'
   follows from the resulting equality", which is the constraint equation
       margin-left + border-left-width + padding-left + width + padding-right + border-right-width +
       margin-right = width of containing block
   solved for the one unknown. Every other term is read back through this component's own arms, so the `auto`
   margins rule 5 zeroes are zeroed by uv_margin and not a second time here.
   THE FLOOR AT ZERO IS css-sizing-3 §3.1's AND NOT §10.4's, which is the correction the clamp forced. §3.1
   "Sizing Properties" states it of the inner box outright — "the inner size is always floored at zero" —
   and it belongs here because the equation can produce a negative content width from margins and borders
   alone, with no limit declared at all. css-sizing-3 §2 "Terminology" says so of THIS equation by name: its
   stretch fit is that size "minus the box's computed margins (not collapsed, treating auto as zero), border,
   and padding in the given dimension (such that the outer size is a perfect fit), and flooring at zero (so
   that the inner size is not negative)", with a Note reading "This is the formula used to calculate the auto
   widths of non-replaced blocks in normal flow in CSS2.1§10.3.3." THE SECTION USED TO
   READ §3.3 HERE and that was a second mis-aim beside §10.4's: §3.3's floor is a step of the `border-box`
   conversion, which this equation does not perform, and core/layout/used_value.h argues the two apart.
   §10.4's step 3 is a SEPARATE pass and
   is `uv_sized`'s: it re-runs these rules with `min-width` substituted, which for a non-auto substitution is
   the declared arm and not this equation. Writing the floor as "§10.4's min-width: 0 running early" was true
   of the number and wrong about which section owns it, and it made the real step 3 look already done.
   AND THE ANSWER IS THE BORDER BOX under `box-sizing: border-box`, because css-sizing-3 §3.3 says the used
   value "as exposed for instance through getComputedStyle()" refers to that box. The equation solves for the
   CONTENT width either way — its seven terms are CSS 2.1's, which knows only the content box — so §3.3's
   conversion is applied to the result rather than to the equation.
   THE MARGINS ARE RESOLVED IN THIS PASS, with `size_len` — which on this arm is `auto`, so §10.3.3's rule 5
   zeroes any that are. Reading them through `used_value_px` would run §10.4's whole algorithm to answer a
   question this pass has already fixed, and step 1 would be asking for its own result. */
static CssPx uv_block_auto_width(lxb_dom_element_t *el, CssLength size_len, UvBox box)
{
    UvSurround s;
    FlowFloatAvoid avoid;
    CssPx cb;
    CssPx margins, content;

    DCHECK(uv_len_is_auto(size_len),
           "§10.3.3's rule 5 was reached with a `width` that is not `auto`. The rule's own condition is \"if "
           "'width' is set to 'auto'\", and after §10.4 substitutes a limit the pass's width is a LENGTH and "
           "the declared arm is what runs — so a non-auto length here is `uv_pass_size`'s dispatch and this "
           "equation having come apart");
    s = uv_surround(el, false);
    /* CSS 2.2 §9.5: a box that must not overlap the floats of its block formatting context takes the width they
       leave it — "They may even make the border box of said element narrower than defined by section 10.3.3" —
       which its parent's walk records before the box is laid out. */
    if (flow_placement_float_avoid_peek(el, &avoid)) {
        content = css_px_max(css_px_sub(avoid.width, uv_surround_total(s)), css_px(0.0));
        return uv_is_border_box(el) ? css_px_add(content, uv_surround_total(s)) : content;
    }
    cb = used_value_containing_block_width(el);
    margins = css_px_add(uv_margin(el, "margin-left", "margin-right",
                                   css_computed_length(el, "margin-left"), box, &size_len),
                         uv_margin(el, "margin-right", "margin-left",
                                   css_computed_length(el, "margin-right"), box, &size_len));
    content = css_px_max(css_px_sub(css_px_sub(cb, uv_surround_total(s)), margins), css_px(0.0));
    if (!uv_is_border_box(el)) return content;
    return css_px_add(content, uv_surround_total(s));
}

/* CSS 2.2 §10.3.5 "Floating, non-replaced elements"'s SHRINK-TO-FIT WIDTH — the section's own formula, over its
 * own three terms:
 *     "Thirdly, find the AVAILABLE WIDTH: in this case, this is the width of the containing block minus the
 *      used values of 'margin-left', 'border-left-width', 'padding-left', 'padding-right',
 *      'border-right-width', 'margin-right', and the widths of any relevant scroll bars. Then the shrink-to-fit
 *      width is: min(max(preferred minimum width, available width), preferred width)."
 * §10.3.9 "'Inline-block', non-replaced elements in normal flow" is the same algorithm by reference and not a
 * second one — "if 'width' is 'auto', the used value is the shrink-to-fit width AS FOR FLOATING ELEMENTS" — so
 * one function serves both box types and the `auto` margin rule they also share is already `uv_margin`'s.
 *
 * TWO OF THE THREE TERMS ARE css-sizing-3's, UNDER ITS NAMES, and css-sizing-3 §2.1 "Auto Box Sizes" is what
 * pins the
 * vocabularies together by name rather than by resemblance: the "preferred width" IS the max-content inline
 * size ("this is called the 'preferred width' in CSS2.1§10.3.5") and the "preferred minimum width" IS the
 * min-content inline size ("this is called the 'preferred minimum width' in CSS2.1§10.3.5"). The AVAILABLE
 * WIDTH is css-sizing-3 §2.1's stretch-fit inline size, and css-sizing-3 §2.1 says that too — "for the inline
 * axis, this is called the
 * 'available width' in CSS2.1§10.3.5 and computed by the rules in CSS2.1§10.3.3" — which is why the subtraction
 * below is the same six-term one `uv_block_auto_width` performs and not a second spelling of it.
 *
 * THE SCROLL BAR TERM IS ZERO AND THAT IS A DERIVATION rather than an omitted operand: this user agent renders
 * no scroll bar, which core/dom/element_view.h states as a UA CHOICE the model makes and which every CSSOM VIEW
 * member there already answers under. Writing the term as a literal zero here would be one component deciding
 * that again; it is absent because there is nothing to subtract.
 *
 * WHY THE FORMULA IS WRITTEN IN CSS 2.2's ORDER AND NOT css-sizing-3 §2.1's `clamp`. css-sizing-3 §2.1
 * "Auto Box Sizes" states the same
 * result as `clamp(min-content size, stretch-fit size, max-content size)`, i.e. `max(min-content, min(max-
 * content, stretch-fit))`, and the two are the SAME FUNCTION only while `min-content <= max-content` — which
 * core/layout/text_run.c asserts at the read for exactly this reason. Under a violated relation they differ:
 * CSS 2.2's spelling would return the min-content size and css-sizing-3 §2.1's the max-content one. Taking the
 * section's own
 * order keeps the code checkable against the sentence quoted above, and the assert one level down keeps the
 * other spelling from being a different algorithm behind an equals sign.
 *
 * THE ANSWER IS THE CONTENT WIDTH, and css-sizing-3 §3.3's `box-sizing` conversion is applied to the RESULT
 * exactly as it is to §10.3.3's equation above: every term §10.3.5 names is CSS 2.2's, and CSS 2.2 knows only
 * the content box. */
static CssPx uv_shrink_to_fit_width(lxb_dom_element_t *el, CssLength size_len, UvBox box)
{
    UvSurround s = uv_surround(el, false);
    IntrinsicInlineSizes in = intrinsic_inline_sizes(el);
    CssPx margins, available, content;

    DCHECK(box == UV_BOX_FLOAT || box == UV_BOX_INLINE_BLOCK || box == UV_BOX_INLINE_FLEX_GRID,
           "the shrink-to-fit width was computed for a box neither CSS 2.2 §10.3.5 nor §10.3.9 covers. §10.3.7 "
           "sends an absolutely positioned box's `auto` width here too, in its rules 1 and 3, but with a "
           "DIFFERENT available width — the containing block's minus `left` and `right` as well as the six "
           "terms below — so it is not this function with a different box type");
    DCHECK(uv_len_is_auto(size_len),
           "§10.3.5's shrink-to-fit was reached with a `width` that is not `auto`. The section's own condition "
           "is \"if 'width' is computed as 'auto'\", and after §10.4 substitutes a limit the pass's width is a "
           "LENGTH and the declared arm is what runs — so a non-auto length here is `uv_pass_size`'s dispatch "
           "and this formula having come apart");
    /* §10.3.5's first sentence, resolved in THIS pass for the reason `uv_block_auto_width` gives: reading the
       margins through `used_value_px` would re-enter §10.4's whole algorithm for a value this pass has already
       fixed. For these two box types `uv_margin` answers 0 for an `auto` margin outright — §10.3.5's "If
       'margin-left', or 'margin-right' are computed as 'auto', their used value is '0'" and §10.3.9's "A
       computed value of 'auto' for 'margin-left' or 'margin-right' becomes a used value of '0'" — so it cannot
       recurse back into this width.
       AND THAT IS WHY NO WIDTH IS HANDED OVER. Those two sentences are the WHOLE of what either section says
       about a margin: neither states a constraint equation, so neither has a `width` term for a margin rule to
       read, which is exactly what `uv_margin_reads_width` answers `false` for these two box types. Passing the
       pass's length anyway is the state `uv_margin`'s own two-sided DCHECK names — "a value where none does is
       §10.3.3's equation run to produce a number nothing looks at" — and it was this call site, not the check,
       that was wrong: the parameter's contract was narrowed to the sections that READ a width, `used_value_px`'s
       margin arm was moved onto `uv_margin_reads_width` with it, and this caller kept handing one over. The
       width still reaches `uv_margin` from `uv_block_auto_width`, whose §10.3.3 box does read it. */
    margins = css_px_add(uv_margin(el, "margin-left", "margin-right",
                                   css_computed_length(el, "margin-left"), box, NULL),
                         uv_margin(el, "margin-right", "margin-left",
                                   css_computed_length(el, "margin-right"), box, NULL));
    available = css_px_sub(css_px_sub(used_value_containing_block_width(el), uv_surround_total(s)), margins);
    content = css_px_min(css_px_max(in.min_content, available), in.max_content);
    /* THE RESULT NEEDS NO FLOOR, and that is the formula's own arithmetic rather than a clamp left out:
       `max(min-content, available)` is at least the min-content size, which core/layout/intrinsic_size.c
       asserts non-negative, and `min` with the max-content size cannot take it below that same non-negative
       floor. css-sizing-3 §3.1 "Sizing Properties"' "the inner size is always floored at zero" is therefore
       already true here, where §10.3.3's equation genuinely can produce a negative and does need it. THE
       CITATION USED TO READ §3.3 AND TO QUOTE A FRAGMENT, which hid the mis-aim twice over: §3.3 floors the
       `border-box` conversion and not a shrink-to-fit, and a quotation cut to the clause that suited the
       sentence is VERIFIED by a quotation check whatever the rest of it said. */
    DCHECK(content.px >= 0.0,
           "CSS 2.2 §10.3.5's shrink-to-fit width came out NEGATIVE, which its own three terms cannot produce: "
           "`max(preferred minimum width, available width)` is at least the preferred minimum width and both "
           "intrinsic sizes are non-negative, so this is one of the operands having been derived rather than "
           "measured");
    if (!uv_is_border_box(el)) return content;
    return css_px_add(content, uv_surround_total(s));
}

/* CSS 2.1 §10.3.2 "Inline, replaced elements", ITS FIVE ARMS IN THE SPEC'S OWN ORDER — reached only with a
   computed `width` of `auto`, which is the condition every one of them carries and the caller has established.
   THE ORDER IS LOAD-BEARING AND THE ARMS ARE NOT INDEPENDENT TESTS. Arm 2's second disjunct ("'width' has a
   computed value of 'auto', 'height' has some other computed value, and the element does have an intrinsic
   ratio") can be true at the same time as arm 4's condition, and it comes first: a replaced element with an
   intrinsic width of 50, an intrinsic ratio of 2 and a declared `height: 100px` is 200 wide and not 50.
   THE ANSWER IS THE CONTENT WIDTH. Every term §10.3.2 names is CSS 2.1's, and CSS 2.1 knows only the content
   box; css-sizing-3 §3.3's `box-sizing` conversion is applied to the RESULT by the caller, exactly as it is to
   §10.3.3's equation. Which is also why arm 2's "(used height)" is read through `uv_content_size` and not
   through `used_value_px` — under `border-box` the latter is the BORDER box (css-sizing-3 §3.3's exposed used value), and
   multiplying that by an aspect ratio would be a ratio of two different boxes.
   IT IS EXPORTED, AND THE SECOND CALLER IS AN INTRINSIC SIZE RATHER THAN A USED ONE. css-sizing-3 §5.1
   "Intrinsic Sizes" ends by naming this very section as the definition of a replaced box's max-content size:
   "a block-level or inline-level replaced element whose height or width behaves as auto is effectively
   defined to use its max-content size". So core/layout/intrinsic_size.c asks for THIS number, and a second
   copy of these five arms there would be one replaced box with two widths, free to disagree about the same
   `img`. See used_value.h for how the two callers establish the
   `width: auto` precondition by different routes, and for why the box-type refusals in `uv_replaced_size`
   below are NOT part of what is exported. */
CssPx used_value_replaced_auto_width_px(lxb_dom_element_t *el, const ReplacedElement *rep)
{
    bool h_auto = css_computed_length_is(el, "height", CSS_KEYWORD_AUTO);

    /* "If 'height' and 'width' both have computed values of 'auto' and the element also has an intrinsic
       width, then that intrinsic width is the used value of 'width'." */
    if (h_auto && rep->has_width) return rep->width;
    /* "If 'height' and 'width' both have computed values of 'auto' and the element has no intrinsic width, but
       does have an intrinsic height and intrinsic ratio; or if 'width' has a computed value of 'auto',
       'height' has some other computed value, and the element does have an intrinsic ratio; then the used
       value of 'width' is: (used height) * (intrinsic ratio)."
       THIS DOES NOT RECURSE, and the reason is the spec's conditions rather than a guard here: §10.6.2's own
       ratio arm — the one that would ask back for the used width — runs only when its FIRST arm did not, and
       that first arm takes every case in which both sizes are `auto` and there is an intrinsic height. The
       both-auto disjunct here REQUIRES an intrinsic height, so it is precisely the case §10.6.2 answers
       without asking; and the other disjunct has a non-auto `height`, which §10.6.2 never reaches at all. */
    if ((h_auto && !rep->has_width && rep->has_height && rep->has_ratio) || (!h_auto && rep->has_ratio)) {
        DCHECK(!h_auto || rep->has_height,
               "CSS 2.1 §10.3.2's intrinsic-ratio arm was reached with both sizes `auto` and NO intrinsic "
               "height, which is the one shape that would make it and §10.6.2's ratio arm ask each other for "
               "the answer forever — the arm's own condition names the intrinsic height, so reaching here "
               "without one is that condition and this test having come apart");
        return css_px_scale(uv_content_size(el, true, uv_surround(el, true)), rep->ratio);
    }
    /* "If 'height' and 'width' both have computed values of 'auto' and the element has an intrinsic ratio but
       no intrinsic height or width, then the used value of 'width' is undefined in CSS 2.1. However, it is
       suggested that, if the containing block's width does not itself depend on the replaced element's width,
       then the used value of 'width' is calculated from the constraint equation used for block-level,
       non-replaced elements in normal flow." An outermost `svg` with only a `viewBox` is that object (SVG 2
       §8.12), and Chrome and Firefox both take the suggestion; the equation answers the border box under
       `border-box`, so the content extent is recovered from it. */
    if (h_auto && rep->has_ratio) {
        /* A grid item's containing block is its grid area (css-grid-1 §3.3), whose inline size column sizing
           has fixed before the item is laid out; it has no element to ask. */
        lxb_dom_element_t *cb = uv_grid_item_container(el) != NULL ? NULL : used_value_containing_block(el);
        UvSurround s;
        UvBox box;
        CssPx w;

        /* Over a content-based containing block the available space is indefinite (css-sizing-3 §2
           "Terminology"'s definite size is one "determined without performing layout"), so the
           suggestion does not apply and css-sizing-3 §5.1 does: it "applies the rules above to the
           undefined case of a replaced element whose height and width both behave as auto", whose
           max-content size under an indefinite available space is core/layout/intrinsic_size.h's. */
        if (cb != NULL && !used_value_width_is_definite(cb)) return intrinsic_inline_sizes(el).max_content;
        box = uv_box_kind(el);
        /* A block-level box takes the equation with §9.5's float avoidance; any other solves the same equation
           with its own section's margins, which an inline box's §10.3.2 states without a width. */
        if (uv_margin_reads_width(box)) {
            w = uv_block_auto_width(el, css_computed_length(el, "width"), box);
            if (!uv_is_border_box(el)) return w;
            return css_px_sub(w, uv_surround_total(uv_surround(el, false)));
        }
        s = uv_surround(el, false);
        w = css_px_add(uv_margin(el, "margin-left", "margin-right", css_computed_length(el, "margin-left"), box,
                                 NULL),
                       uv_margin(el, "margin-right", "margin-left", css_computed_length(el, "margin-right"), box,
                                 NULL));
        return css_px_max(css_px_sub(css_px_sub(used_value_containing_block_width(el), uv_surround_total(s)), w),
                          css_px(0.0));
    }
    /* "Otherwise, if 'width' has a computed value of 'auto', and the element has an intrinsic width, then that
       intrinsic width is the used value of 'width'." */
    if (rep->has_width) return rep->width;
    /* "Otherwise … the used value of 'width' becomes 300px." */
    return used_value_default_replaced_size(false);
}

/* CSS 2.1 §10.6.2's FOUR ARMS, in its order and reached only with a computed `height` of `auto`. The section's
   title names four box types — "Inline replaced elements, block-level replaced elements in normal flow,
   'inline-block' replaced elements in normal flow and floating replaced elements" — and §10.6.5 "Absolutely
   positioned, replaced elements" adds the fifth by reference ("the used value of 'height' is determined as for
   inline replaced elements"), so every replaced box this engine can classify is covered by this one function.
   ITS SECOND ARM READS THE USED WIDTH AS A CONTENT EXTENT, for the reason `used_value_replaced_auto_width_px`
   states. It is exported for a grid row's contribution, css-sizing-3 §5.1's block-axis size of the item. */
static CssPx uv_replaced_height(lxb_dom_element_t *el, const ReplacedElement *rep)
{
    bool w_auto = css_computed_length_is(el, "width", CSS_KEYWORD_AUTO);

    /* "If 'height' and 'width' both have computed values of 'auto' and the element also has an intrinsic
       height, then that intrinsic height is the used value of 'height'." */
    if (w_auto && rep->has_height) return rep->height;
    /* "Otherwise, if 'height' has a computed value of 'auto', and the element has an intrinsic ratio then the
       used value of 'height' is: (used width) / (intrinsic ratio)." */
    if (rep->has_ratio) {
        DCHECK(rep->ratio > 0.0,
               "CSS 2.1 §10.6.2 divides the used width by an INTRINSIC RATIO that is not positive. "
               "css-images-3 §4.1 states that an object with a degenerate ratio — \"at least one part being "
               "zero or infinity\" — is treated as having NO natural aspect ratio, so a ratio that reached a "
               "division is one core/layout/replaced_element.c's own test let through");
        return css_px_scale(uv_content_size(el, false, uv_surround(el, false)), 1.0 / rep->ratio);
    }
    /* "Otherwise, if 'height' has a computed value of 'auto', and the element has an intrinsic height, then
       that intrinsic height is the used value of 'height'." */
    if (rep->has_height) return rep->height;
    /* "Otherwise … the height of the largest rectangle that has a 2:1 ratio, has a height not greater than
       150px, and has a width not greater than the device width." */
    return used_value_default_replaced_size(true);
}

CssPx used_value_replaced_auto_height_px(lxb_dom_element_t *el, const ReplacedElement *rep)
{
    DCHECK(rep != NULL && rep->replaced, "a replaced element's auto height was asked of a box that is not one");
    return uv_replaced_height(el, rep);
}

static bool uv_edge_ask(lxb_dom_element_t *el, bool vertical);

bool used_value_replaced_auto_height_ask(lxb_dom_element_t *el, const ReplacedElement *rep)
{
    DCHECK(rep != NULL && rep->replaced, "a replaced element's auto height was asked of a box that is not one");
    /* `uv_replaced_height`'s arms in its order: only the ratio arm reads the used width. */
    if ((css_computed_length_is(el, "width", CSS_KEYWORD_AUTO) && rep->has_height) || !rep->has_ratio) return true;
    return uv_edge_ask(el, false);
}

CssPx used_value_replaced_content_based_minimum(lxb_dom_element_t *el, const ReplacedElement *rep, bool vertical)
{
    IntrinsicAxis other = vertical ? INTRINSIC_AXIS_HORIZONTAL : INTRINSIC_AXIS_VERTICAL;
    const char *size = vertical ? "width" : "height";
    const char *min = vertical ? "min-width" : "min-height", *max = vertical ? "max-width" : "max-height";
    double through = rep->has_ratio ? (vertical ? 1.0 / rep->ratio : rep->ratio) : 0.0;
    CssPx m, v;

    DCHECK(rep != NULL && rep->replaced, "§6.6's replaced arm was asked of a box that is not replaced");
    /* "If the item has a preferred aspect ratio and its preferred size in the opposite axis is definite, then
       the transferred size suggestion is that size (clamped by the opposite-axis minimum and maximum sizes if
       they are definite), converted through the aspect ratio." A declared <length> is definite (css-sizing-3
       §2). */
    if (rep->has_ratio && intrinsic_declared_sizing_px(el, other, size, CSS_KEYWORD_AUTO, &m)) {
        if (intrinsic_declared_sizing_px(el, other, max, CSS_KEYWORD_NONE, &v)) m = css_px_min(m, v);
        if (intrinsic_declared_sizing_px(el, other, min, CSS_KEYWORD_AUTO, &v)) m = css_px_max(m, v);
        return css_px_scale(m, through);
    }
    /* The content size suggestion, "the min-content size in the relevant axis": css-sizing-3 §5.1 gives a
       replaced element without natural sizes and with a ratio zero ("For the min-content size, use zero"),
       and any other one CSS 2.1 §10.3.2's or §10.6.2's size. */
    if (!rep->has_width && !rep->has_height && rep->has_ratio) m = css_px(0.0);
    else m = vertical ? uv_replaced_height(el, rep) : used_value_replaced_auto_width_px(el, rep);
    /* "clamped, if it has a preferred aspect ratio, by any definite opposite-axis minimum and maximum sizes
       converted through the aspect ratio". */
    if (rep->has_ratio && intrinsic_declared_sizing_px(el, other, max, CSS_KEYWORD_NONE, &v))
        m = css_px_min(m, css_px_scale(v, through));
    if (rep->has_ratio && intrinsic_declared_sizing_px(el, other, min, CSS_KEYWORD_AUTO, &v))
        m = css_px_max(m, css_px_scale(v, through));
    return m;
}

/* THE REPLACED-ELEMENT SIZE, WHICH IS ONE ALGORITHM FOR FIVE BOX TYPES — the shape §10.3 does not have anywhere
   else. §10.3.4 "Block-level, replaced elements in normal flow" ("the used value of 'width' is determined as
   for inline replaced elements. Then the rules for non-replaced block-level elements are applied to determine
   the MARGINS"), §10.3.6 "Floating, replaced elements", §10.3.8 "Absolutely positioned, replaced elements" and
   §10.3.10 "'Inline-block', replaced elements in normal flow" ("exactly as inline replaced elements") every one
   of them delegates the SIZE to §10.3.2 and keeps only its own MARGIN rules — which is why the box type is not
   a branch here and is still the branch in `uv_margin`. Two box types genuinely disagree and crash below.
   §10.4/§10.7's CLAMP IS `uv_sized`'s AND NOT THIS FUNCTION'S, and this is one of the two arms where that
   split has a consequence rather than being tidiness: §10.4's SECOND algorithm — the constraint-violation
   table, "for replaced elements with an INTRINSIC RATIO and both 'width' and 'height' specified as 'auto'" —
   replaces the ordinary three steps for exactly the subject this function computes. It is `uv_ratio_table`,
   one level up, because it is a fact about both axes at once and this function sees one. */
static CssPx uv_grid_item_auto_height(lxb_dom_element_t *el);
static CssPx uv_grid_item_auto_width(lxb_dom_element_t *el, UvBox box);

/* css-grid-1 §6.2 "Grid Item Sizing" for a replaced grid item's `auto` size on one axis: `stretch` takes "the
   stretch-fit size", and so does `normal` when "the grid item has no preferred aspect ratio, and no natural
   size in the relevant axis"; otherwise `normal` is "sized consistent with the size calculation rules for
   block-level elements", and every other value is the table's "Use natural size" — CSS 2.1 §10.3.2's and
   §10.6.2's replaced rules either way. An `auto` margin on the axis disables both stretching arms (css-align-3
   §6.1's `stretch`). True with `*out` for the stretch-fit arm. */
static bool uv_grid_replaced_stretch(lxb_dom_element_t *el, const ReplacedElement *rep, UvBox box, bool vertical,
                                     CssPx *out)
{
    lxb_dom_element_t *container = uv_grid_item_container(el);
    CssAlign self = css_computed_align(el, vertical ? "align-self" : "justify-self");
    bool natural = vertical ? rep->has_height : rep->has_width;

    if (self.value == CSS_KEYWORD_AUTO) {
        self = css_computed_align(container, vertical ? "align-items" : "justify-items");
        if (self.value == CSS_KEYWORD_LEGACY && !self.legacy) self.value = CSS_KEYWORD_NORMAL;
    }
    if (uv_grid_item_has_auto_margin(el, vertical) ||
        (self.value != CSS_KEYWORD_STRETCH && !(self.value == CSS_KEYWORD_NORMAL && !rep->has_ratio && !natural)))
        return false;
    *out = vertical ? uv_grid_item_auto_height(el) : uv_grid_item_auto_width(el, box);
    return true;
}

/* css-sizing-4 §4.1 on a replaced element: `auto`, and `auto && <ratio>` where the element has a natural aspect
   ratio, keep that ratio, which is what this file sizes by; any other `aspect-ratio` replaces it, refused. */
static void uv_replaced_ratio_refuse(lxb_dom_element_t *el, const ReplacedElement *rep)
{
    char *v = css_computed_value(el, "aspect-ratio"), nbuf[160];
    bool with_auto = false, has;
    double ratio = 0.0;

    has = css_aspect_ratio_preferred(v, &with_auto, &ratio);
    free(v);
    if (has && !(with_auto && rep->has_ratio))
        DFAILF("%s: css-sizing-4 §4.1 gives this replaced element its `aspect-ratio` %g as its preferred aspect "
               "ratio in place of its natural one. BUILD it as the ratio CSS 2.1 §10.3.2, §10.6.2 and §10.4's "
               "table read here and css-sizing-3 §5.1 reads in core/layout/intrinsic_size.c, on the box §4.1 "
               "names (the box-sizing box for a bare <ratio>)",
               box_subject(el, nbuf, sizeof nbuf), ratio);
}

static CssPx uv_replaced_size(lxb_dom_element_t *el, const ReplacedElement *rep, UvBox box, bool vertical)
{
    CssPx content;

    uv_replaced_ratio_refuse(el, rep);

    if (box == UV_BOX_TABLE)
        DFAIL("a REPLACED element whose computed `display` makes it a TABLE BOX. CSS 2.1 §17.5 owns a table's "
              "width and height and §10.3.2's intrinsic-dimension arms do not apply to it — §17.5.2's two "
              "algorithms derive the width from the COLUMNS, and a replaced element has none. §17.5.2 IS "
              "BUILT AND IS NOT WHAT THIS IS WAITING ON, which is what an earlier form of this line said: "
              "§17.2.1 Anonymous table objects' first two stages are core/layout/table_box.h's, its grid is "
              "core/layout/table_grid.h's, and both of §17.5.2's algorithms run over that grid in "
              "core/layout/table_width.h — `uv_table_used_width` above reaches them for every NON-replaced "
              "table box. WHAT NEITHER ALGORITHM HAS A RULE FOR is this element: §17.5.2.2 Automatic table "
              "layout's four steps walk the CELLS of the grid and a replaced table box has no cell to walk, "
              "while §17.5.2.1 Fixed table layout divides a declared width over columns that do not exist. So "
              "what a table box "
              "does with a replaced "
              "element's own natural dimensions is their question to answer and not this section's. CSS 2.1 §17.2 "
              "The CSS table model is the sentence that puts this element here at all: \"Replaced elements with these "
              "'display' values are treated as their given display types during layout\"");
    if (box == UV_BOX_ITEM && uv_grid_item_container(el) != NULL) {
        if (uv_grid_replaced_stretch(el, rep, box, vertical, &content)) return content;
    } else if (box == UV_BOX_ITEM)
        DFAIL("a REPLACED element that is a FLEX ITEM, whose used main and cross sizes come from its "
              "container's algorithm. css-flexbox-1 §9.2 \"Line Length Determination\" makes a declared size "
              "the FLEX BASE SIZE, and for an `auto` one it makes the item's natural size its content "
              "contribution; §9.7 \"Resolving Flexible Lengths\" then flexes that base against the "
              "container's free space — so §10.3.2's arms are an INPUT to that algorithm rather than the "
              "answer, and returning one here would report an unflexed size as the used value. BUILD the flex "
              "layout over the container's own "
              "used content size");
    content = vertical ? uv_replaced_height(el, rep) : used_value_replaced_auto_width_px(el, rep);
    DCHECK(content.px >= 0.0,
           "CSS 2.1 §10.3.2 or §10.6.2 produced a NEGATIVE used size for a replaced element. Every arm of both "
           "is either a natural dimension (core/layout/replaced_element.c asserts those non-negative at their "
           "origin), a product of a non-negative extent with a positive ratio, or the 300 x 150 default — so a "
           "negative here is a derivation that lost an operand");
    /* css-sizing-3 §3.3's conversion, applied to the RESULT — the arms above solve for the CONTENT box, which
       is the only box CSS 2.1 knows, and css-sizing-3 §3.3 makes the used value "as exposed for instance
       through getComputedStyle()" the border box's. Identical to `uv_block_auto_width`'s last two lines and stated
       here rather than shared with them because the two solve different equations for the same box. */
    if (!uv_is_border_box(el)) return content;
    return css_px_add(content, uv_surround_total(uv_surround(el, vertical)));
}

/* THE ONE FACT BOTH FLEX ROUTES BELOW ARE QUESTIONS OVER — WHICH FLEX CONTAINER THIS BOX IS AN ITEM OF, in a
   shape css-flexbox-1 §9 is stated about, or NULL. It was the opening of `uv_flex_item_main_size` while that
   was the only route; §9.4 "Cross Size Determination"' step 11 needs the identical walk for the OTHER axis, so
   it is one fact here and a predicate at each caller rather than two walks that are free to disagree about
   which element is the container.
   WHAT IT ESTABLISHES IS THREE THINGS AND EACH IS A DIFFERENT SECTION'S PRECONDITION.
     - THE BOX PARENT AND THE DOM PARENT AGREE, which is true exactly when no `display: contents` ancestor
       sits between them — css-display-3 §2.5 "Box Generation: the none and contents keywords"' splice, where
       §9's algorithms are stated over the CONTAINER's items and the item list this box is in is not its
       parent's child list. Both flex components state that precondition in their own asserts and this is
       where it is established.
     - THE PARENT IS ITSELF A FLEX CONTAINER, asked of its OWN computed `display` and not only of the box
       parent's, because those are two reads that a spliced tree makes different values.
   THE MAIN AXIS IS NOT ONE OF THEM ANY MORE, AND THE CLAUSE THAT STOOD HERE IS REWRITTEN RATHER THAN DELETED
   BECAUSE IT NAMED A REAL HAZARD WITH THE WRONG REMEDY. It read: "THE MAIN AXIS IS THE INLINE AXIS — §5.1
   'Flex Flow Direction: the flex-direction property' mapping, which is what lets each caller name its axis
   with a `vertical` flag. It is NOT folded into either caller's test, because the two callers want OPPOSITE
   answers from it and a bit that answered one of them would silently decide the other." The hazard is exactly
   right and the walk was the wrong place to discharge it: folding §5.1 in here made this function answer NULL
   for a `column` container, so BOTH callers refused it and every `column` container's item died on the
   declared-size crash below — including a `width: 100%` child, which is that container's CROSS size and which
   §9.4 "Cross Size Determination"' step 11 answers in one sentence. What each caller needs is not a shared
   bit but its OWN axis question, which `flex_container_axis_is_vertical` (core/layout/flex_item.h) now
   answers by composing §5.1 with css-writing-modes-4 §6.4 "Abstract-to-Physical Mappings". Opposite answers
   from one question is what that entry is for.
   THE CONTAINER IS THIS BOX'S *BOX* PARENT AND THE PAIR OF READS THAT STOOD HERE IS RECORDED RATHER THAN
   DROPPED, BECAUSE THE REFUSAL IT SPELLED IS THE ONE A READER RE-DERIVES. It read the BOX parent's `display`
   (`css_box_parent_display`) to decide this box is a flex item at all, took the DOM parent as the container,
   and then required THAT element's own `display` to be a flex container too — a conjunction which is FALSE
   exactly where css-display-3 §2.5 "Box Generation: the none and contents keywords"' splice stands between
   the two, so every item spliced out of a `contents` child answered NULL here and fell through to
   CSS 2.1 §10. `uv_flex_item_main_size`'s own third bullet named that as the refusal, and named what it was
   waiting for: "the walk that collects them has to splice too". IT DOES NOW — core/layout/flex_item.h's
   classification, core/layout/flex_line.c's collection and core/layout/flex_cross_size.c's step-8 walk are
   all stated over core/layout/box_tree.h's spliced child sequence — so the refusal is not merely stale, it is
   the wrong answer in the direction that is silent: the container's line ALREADY holds such an item and
   shares §9.7's free space with it, while this box's own used size would come from a section that never heard
   of the line. Both entries this predicate routes to assert the box-tree equality at their own door, so a DOM
   reading here would abort there rather than answer.
   IT IS ONE READ WHERE THERE WERE TWO, AND THAT IS THE POINT RATHER THAN A SAVING: the two questions were
   "which element is the box parent" and "is it a flex container", and composing them out of a DOM pointer and
   a separate display read is that relation written twice, free to disagree about exactly the tree §2.5
   describes. `box_tree_parent` answers the first and this reads the second off the element it returns.
   It reads the computed `display`, as `uv_box_kind`'s `css_box_parent_display` does and as
   core/layout/flex_item.c's `fi_require_container` asserts of every container it is handed. */
static lxb_dom_element_t *uv_flex_item_container(lxb_dom_element_t *el, UvBox box)
{
    lxb_dom_element_t *container;
    CssDisplay own;
    bool is_flex;

    if (box != UV_BOX_ITEM) return NULL;
    container = box_tree_parent(box_tree_child_of_node(lxb_dom_interface_node(el)));
    if (container == NULL) return NULL;
    own = css_computed_display(container);
    is_flex = flex_item_display_is_flex_container(own);
    return is_flex ? container : NULL;
}

/* css-flexbox-1 §9.4 "Cross Size Determination"' STEP 11 OWNS THIS BOX'S SIZE ON THIS AXIS — the CROSS twin
   of the predicate `uv_flex_item_main_size` is, over the same fact and asking the opposite question of it.
   WHICH PHYSICAL AXIS THE CROSS AXIS IS, IS ASKED RATHER THAN ASSUMED. THIS BANNER USED TO READ that a `row`
   container's cross axis is its block axis by §5.1's mapping, that css-writing-modes-4 §3.2 "Block Flow
   Direction: the writing-mode property" makes a `horizontal-tb` box's block axis the vertical one, that
   core/layout/flex_cross_size.c asserts as much for itself rather than taking it on trust, and that this
   predicate could therefore read `vertical` alone because that component refuses a container whose writing
   mode would make it false. It is written out rather than deleted because every clause of it is true OF A
   `row` CONTAINER and a reader re-derives it in one step. Reading `vertical` alone made this predicate
   answer FALSE for a `column` container's item asked for its WIDTH — which is that item's cross size and
   which step 11 answers. The question is now
   `flex_container_axis_is_vertical(container, FLEX_AXIS_CROSS)` (core/layout/flex_item.h),
   which is §5.1's mapping composed with css-writing-modes-4 §6.4 "Abstract-to-Physical Mappings" and is
   asked of the CONTAINER because css-writing-modes-4 §7.4 "Flow-Relative Mappings" gives a box's layout
   within its containing block the containing block's writing mode.
   IT IS ASKED AT THREE SITES AND IS ONE QUESTION AT ALL THREE, which is why it is a predicate and not an `if`
   at each: the `auto` arm routes to step 11, the DECLARED arm falls through to §10.6's own answer because
   step 11's other arm IS that answer, and `uv_limit` reads it to decide whether css-flexbox-1 §4.5
   "Automatic Minimum Size of Flex Items" is the section that owns a `min-height: auto` on this box. A fourth
   spelling of the same question is a fourth chance for one of them to drift. */
static bool uv_flex_item_cross_axis(lxb_dom_element_t *el, UvBox box, bool vertical)
{
    lxb_dom_element_t *container = uv_flex_item_container(el, box);

    return container != NULL && flex_container_axis_is_vertical(container, FLEX_AXIS_CROSS) == vertical;
}

/* css-flexbox-1 §9.3 "Main Size Determination"'s USED MAIN SIZE OF A FLEX ITEM, for the one axis and the one
   container shape that section answers — true when it did, false when `uv_pass_size` must refuse instead.
   IT IS A ROUTE AND NOT A FALLBACK, by §C-stack's own test: delete `flex_line_used_main_size` and this
   question still has to be asked, because a flex item's main size was never CSS 2.1 §10's to compute and
   `uv_pass_size`'s two crashes say so. What this predicate selects between is WHICH SECTION owns the number,
   which is the same thing `uv_box_kind` decides one level up and the same thing the table arms decide.
   THE THREE CONDITIONS ARE THREE DIFFERENT SECTIONS' AND EACH LEAVES THOSE REFUSALS INTACT. TWO OF THEM
   ARE NOW ESTABLISHED BY `uv_flex_item_container` ABOVE AND THE REASONING STAYS HERE RATHER THAN MOVING
   WITH THE CODE, because it is about WHICH SECTION owns the number and that is this route's question; the
   shared walk's own banner states only what it establishes.
     - A GRID item is css-grid-1 §11 "Grid Layout Algorithm"'s and shares no step with §9.
     - AN AXIS THAT IS NOT THE MAIN ONE, which is now asked of the MAPPING and was a bare `if (vertical)
       return false;`. That test was a `column` container's item being refused on BOTH axes, because it read
       `vertical` as a synonym for "the cross axis" — true of a `row` container in a `horizontal-tb` writing
       mode and of nothing else. §9.4 "Cross Size Determination"' step 11 owns whichever axis is the cross
       one, and this route owns whichever is the main one, and
       `flex_container_axis_is_vertical(container, FLEX_AXIS_MAIN)` is the one place that decides.
       WHAT IT NO LONGER DECIDES IS WHETHER §9.3 CAN SERVE THE ANSWER, which is deliberate and is §C-stack's
       rule rather than an oversight: a `column` container's MAIN axis is its BLOCK axis, every operand
       `flex_line_used_main_size` reads is named in the inline dimension, and that component refuses the
       shape BY NAME at its own entry. One convergence point, one refusal, and a capability test here would
       be a second copy of it free to disagree.
     - A BOX PARENT THAT IS NOT THE DOM PARENT USED TO BE THE THIRD CONDITION AND IS NOT ONE ANY MORE, and
       it is written out rather than deleted because the refusal reads as sound and a reader re-derives it
       from the DOM pointer. It said: css-display-3 §2.5 "Box Generation: the none and contents keywords"'
       `contents` splice puts the flex container an ancestor away, "the item list this box is in is not its
       parent's child list", and "§9's algorithms are all stated over the CONTAINER's items, so the walk that
       collects them has to splice too". Every clause is true and the last one is the condition: the walks DO
       splice now, so this box IS on that container's line, and refusing it here would leave §9.7 sharing
       free space with an item whose own used size CSS 2.1 §10 had answered. `uv_flex_item_container` above
       takes the box parent, which is what makes that clause a fact rather than a wait. */
static bool uv_flex_item_main_size(lxb_dom_element_t *el, UvBox box, bool vertical, CssPx *out)
{
    lxb_dom_element_t *container;
    CssPx content;

    container = uv_flex_item_container(el, box);
    if (container == NULL) return false;
    if (flex_container_axis_is_vertical(container, FLEX_AXIS_MAIN) != vertical) return false;
    /* THE SUBJECT IS A NODE because one of a flex container's items has no element — css-flexbox-1 §4 "Flex
       Items"' anonymous block container flex item — and that entry therefore names every item by its FIRST
       NODE. For an element item that node IS this element, so the cast is the whole of the difference and
       there is no second spelling of the question. */
    content = flex_line_used_main_size(container, lxb_dom_interface_node(el));
    /* css-sizing-3 §3.3 "Box Edges for Sizing: the box-sizing property"' conversion, run HERE because this is
       the boundary that exposes a used value: §9.7 "Resolving Flexible Lengths" is stated over content boxes
       in its own words ("floor its content-box size at zero") and `used_value_px`'s contract is §3.3's box. */
    /* THE SURROUND IS THE MAIN AXIS'S AND THE AXIS IS NOW `vertical`, which was a literal `false` while this
       route could only ever be reached on the inline axis. css-writing-modes-4 §7.2 "Dimensional Mapping"
       is why the two must move together — "the rules used to calculate box dimensions and positions are
       logical", with CSS 2.1 §10.3's rules applying "to the inline size … and to the inline-start and
       inline-end margins, padding, and border" — so a main-axis size and a main-axis surround are one
       dimension's pair and a literal here would add the other one's edges. */
    *out = uv_is_border_box(el) ? css_px_add(content, uv_surround_total(uv_surround(el, vertical))) : content;
    return true;
}

/* §10.3 AND §10.6, RUN WITH `len` AS THE COMPUTED SIZE — "Calculating widths and margins" and "Calculating
   heights and margins", which is exactly the unit §10.4 and §10.7 re-run. It reads no size property: `len` is
   the pass's, and after §10.4 substitutes a limit the two are different values. */
/* ---- CSS 2.1 §10.3.7 "Absolutely positioned, non-replaced elements" and §10.6.4, of the same name ----------
 * ONE EQUATION PER AXIS AND FIVE VALUES OUT OF IT, WHICH IS WHY THIS IS ONE FUNCTION AND NOT FOUR ENTRIES.
 * Each section states a single constraint — "left + margin-left + border-left-width + padding-left + width +
 * padding-right + border-right-width + margin-right + right = width of containing block", and §10.6.4's
 * vertical twin — and then a chain of rules that decides WHICH of its `auto` terms the equation is solved
 * for. The used `width`, the used `margin-left`, the used `left` and the used `right` are therefore not four
 * questions: they are four coordinates of one answer, and a component that computed each on its own would run
 * the rule chain four times and be free to take a different branch each time.
 *
 * THE TERMS ARE CSS 2.1's, SO THE SIZE INSIDE THE EQUATION IS THE CONTENT BOX. css-sizing-3 §3.3's
 * `box-sizing` conversion is applied to the size on the way in and on the way out, exactly as §10.3.3's
 * equation does it two functions up: CSS 2.1 knows one box and `uv_pass_size`'s contract is the box §3.3
 * exposes.
 *
 * TWO DIFFERENT ELEMENTS' `direction` ARE READ AND CONFLATING THEM GETS ONE OF THEM WRONG. §10.3.7's
 * over-constrained arm says "ignore the value for 'left' (in case the 'direction' property of THE CONTAINING
 * BLOCK is 'rtl') or 'right' (in case 'direction' is 'ltr')", and its two static-position arms say "if the
 * 'direction' property of THE ELEMENT ESTABLISHING THE STATIC-POSITION CONTAINING BLOCK is 'ltr'". Those are
 * §10.1's fourth-case rectangle and §10.1's second-case one — the positioned ancestor's padding box and the
 * nearest block container ancestor's content box — and they are routinely different elements.
 * CSS 2.1 §10.6.4 READS NO `direction` AT ALL, including in its over-constrained arm, which is unconditional in its
 * own words: "if the values are over-constrained, ignore the value for 'bottom' and solve for that value."
 * A vertical axis written as the horizontal one with a flag would have invented an `rtl` arm for it.
 *
 * THE STATIC POSITION IS NEEDED BY TWO ENTRIES AND NOT ONE, which the crash this function replaces had wrong
 * and which is worth stating because the wrong reading is the natural one. CSS 2.1 §10.3.7's ALL-THREE-`auto` entry
 * uses it, and so does rule 2 of the six — "'left' and 'right' are 'auto' and 'width' is not 'auto', then if
 * the 'direction' property of the element establishing the static-position containing block is 'ltr' set
 * 'left' to the static position" — which is the commonest absolutely positioned box on the web, a box with a
 * declared size and no declared offsets. §10.6.4's all-three-`auto` entry and its own rule 2 are the same
 * pair. What genuinely needs NO static position is the SHRINK-TO-FIT of rules 1 and 3, whose available width
 * CSS 2.1 §10.3.7 states as "solving for 'width' after setting 'left' (in case 1) or 'right' (in case 3) to 0" — each
 * of those rules has exactly one `auto` offset, that one is zero and the other is declared.
 *
 * WHY THE SHRINK-TO-FIT IS WRITTEN HERE AND NOT ROUTED TO `uv_shrink_to_fit_width`: that function's own
 * DCHECK says why, and it is the AVAILABLE WIDTH. §10.3.5's is the containing block less the box's own six
 * surrounding terms; §10.3.7's is that less the two OFFSETS as well, one of which the rule has just set to
 * zero. The three-term `min(max(…))` is the same formula and is spelled once here over the other available
 * width, which is the smaller duplication of the two.
 *
 * THE CLAMP IS NOT HERE AND MUST NOT BE. CSS 2.1 §10.4 and §10.7 re-run "the rules above" with a limit
 * substituted for the size, and `uv_sized` is where that substitution lives for every box type — so this
 * function takes the pass's `size_len` as an argument and is run again by that caller with a different one.
 * A clamp applied inside would be §10.4's step 2 running before its step 1. */
typedef struct {
    CssPx before;     /* the used `left` / `top` */
    CssPx m_before;   /* the used `margin-left` / `margin-top` */
    CssPx size;       /* the used size, in the box css-sizing-3 §3.3 exposes — `uv_pass_size`'s contract */
    CssPx m_after;
    CssPx after;      /* the used `right` / `bottom` */
} UvAbs;

/* ONE OF THE EQUATION'S DECLARED TERMS AGAINST ITS OWN BASIS — an inset or the size, both of which CSS 2.1
   §9.3.2 and §10.2/§10.5 give the grammar `<length> | <percentage> | auto`, and whose `auto` the caller has
   already taken out through `uv_len_is_auto`. The BASIS is the caller's because the two axes differ in it and
   in nothing else: §9.3.2 gives `left`/`right` and §10.2 give `width` the containing block's WIDTH, while
   `top`/`bottom` and `height` take its HEIGHT. A math function carrying both a length and a percentage
   resolves in one step, css-values-4 §5.6 "Mixing Percentages and Dimensions". */
static CssPx uv_abs_len(CssLength len, CssPx basis)
{
    if (len.kind == CSS_LENGTH_ABSOLUTE) return len.px;
    DCHECK(len.kind == CSS_LENGTH_PERCENTAGE || len.kind == CSS_LENGTH_CALCULATED,
           "CSS 2.1 §9.3.2's and §10.2's `<length> | <percentage> | auto` admit nothing else, and the `auto` "
           "keyword left through the caller's own test — so a keyword here is a cascade layer that answered "
           "with a value the grammar does not have");
    return css_length_resolve_pct(len, basis);
}

/* §8.3's basis for a margin, which is the containing block's WIDTH on BOTH axes ("note that this is true for
   'margin-top' and 'margin-bottom' as well"), and §8.3's own note that a margin is not floored. */
static CssPx uv_abs_margin(CssLength len, CssPx width_basis)
{
    if (len.kind == CSS_LENGTH_ABSOLUTE) return len.px;
    DCHECK(len.kind == CSS_LENGTH_PERCENTAGE || len.kind == CSS_LENGTH_CALCULATED,
           "CSS 2.1 §8.3's <margin-width> admits a length, a percentage and `auto`, and `auto` left through "
           "the caller's own test");
    return css_length_resolve_pct(len, width_basis);
}

/* CSS 2.1 §10.6.4 "Absolutely positioned, non-replaced elements"' and §10.3.7's TWO MARGINS AS THE RULES
   LEAVE THEM — an `auto` margin is the 0 every one of the six rules writes ("set 'auto' values for
   'margin-top' and 'margin-bottom' to 0"), and a declared one is §8.3's resolution against the containing
   block's width. It is a function rather than two lines because `uv_abs_margins` answers with it too, and one
   rule written twice is the shape that drifts. */
static void uv_abs_margin_pair(CssLength mb, CssLength ma, CssPx width_basis, CssPx *before, CssPx *after)
{
    *before = uv_len_is_auto(mb) ? css_px(0.0) : uv_abs_margin(mb, width_basis);
    *after = uv_len_is_auto(ma) ? css_px(0.0) : uv_abs_margin(ma, width_basis);
}

/* css-sizing-3 §3.3 IN BOTH DIRECTIONS, as the pair of conversions between the equation's CONTENT term and
   the value `uv_pass_size` hands back. They are two functions over one surround so the sum added is the sum
   subtracted — `uv_surround_total`'s own reason. */
static CssPx uv_abs_content_of(lxb_dom_element_t *el, CssPx exposed, UvSurround s)
{
    if (!uv_is_border_box(el)) return exposed;
    return css_px_sub(exposed, uv_surround_total(s));
}

static CssPx uv_abs_exposed_of(lxb_dom_element_t *el, CssPx content, UvSurround s)
{
    if (!uv_is_border_box(el)) return content;
    return css_px_add(content, uv_surround_total(s));
}

/* The shrink-to-fit width over a caller's available width — CSS 2.1 §10.3.7's "calculation of the shrink-to-fit
   width is similar
   to calculating the width of a table cell using the automatic table layout algorithm … then the shrink-to-fit
   width is: min(max(preferred minimum width, available width), preferred width)". The available width is the
   caller's, because it is the only term that differs from §10.3.5's: §10.3.7's differs per rule, and css-grid-1
   §6.2's fit-content (css-sizing-3 §2.1's fit-content size, "called the “shrink-to-fit” width in
   CSS2.1§10.3.5") is the grid area's. */
static CssPx uv_shrink_to_fit_over(lxb_dom_element_t *el, CssPx available)
{
    IntrinsicInlineSizes in = intrinsic_inline_sizes(el);

    return css_px_min(css_px_max(in.min_content, available), in.max_content);
}

/* Whether §10.6.4's solve over `size_len` reads the content-based height: the all-three-`auto` entry, rule 1
   and rule 3, which are a `height` of `auto` with `top` or `bottom` `auto`. Rule 5 solves for the height. */
static bool uv_abs_reads_auto_height(lxb_dom_element_t *el, CssLength size_len)
{
    return uv_len_is_auto(size_len) &&
           (uv_len_is_auto(css_computed_length(el, "top")) || uv_len_is_auto(css_computed_length(el, "bottom")));
}

/* The content-based height as `uv_abs_solve` reads it, asserting that `uv_abs_reads_auto_height` reports this
   read for the solve's own `size_len`, which core/layout/flow_position.c's out-of-flow origin asks before the
   solve runs (for the tentative pass's computed `height`; §10.7's re-runs pass a length). */
static CssPx uv_abs_auto_height(lxb_dom_element_t *el, CssLength size_len)
{
    char nbuf[160];

    DCHECKF(uv_abs_reads_auto_height(el, size_len),
            "%s: the solve read the content-based height and `uv_abs_reads_auto_height` does not report that "
            "read", box_subject(el, nbuf, sizeof nbuf));
    return block_flow_auto_height(el);
}

bool used_value_abs_static_position_read(lxb_dom_element_t *el, bool vertical, StaticPositionEdge *edge)
{
    CssLength lb, la;
    char nbuf[160];

    DCHECKF(el != NULL && uv_abs_positioned(el, uv_box_kind(el)),
            "%s: CSS 2.1 §10.3.7's and §10.6.4's static position is read only by an absolutely positioned "
            "box's solve", box_subject(el, nbuf, sizeof nbuf));
    lb = css_computed_length(el, vertical ? "top" : "left");
    la = css_computed_length(el, vertical ? "bottom" : "right");
    if (!uv_len_is_auto(lb) || !uv_len_is_auto(la)) return false;
    *edge = static_position_edge(el, vertical);
    return true;
}

bool used_value_abs_cb_height_ask(lxb_dom_element_t *el)
{
    UvCb cb;
    LayoutAnswer a;
    char nbuf[160];

    DCHECKF(el != NULL && uv_abs_positioned(el, uv_box_kind(el)),
            "%s: CSS 2.1 §10.6.4's containing-block height is read only by an absolutely positioned box's solve",
            box_subject(el, nbuf, sizeof nbuf));
    cb = uv_cb(el);
    /* §10.1's fourth case: the ancestor's padding box, whose height is its own used height under whichever
       algorithm sizes it (a flex item's is its container's lines, a block's its walk): its content extent plus
       its padding, which used_value_containing_block_height reads. */
    return cb.box != UV_CB_POSITIONED_PADDING || uv_content_question_ask(cb.element, true, &a);
}

bool used_value_abs_auto_height_read(lxb_dom_element_t *el)
{
    char nbuf[160];

    DCHECKF(el != NULL && uv_abs_positioned(el, uv_box_kind(el)),
            "%s: CSS 2.1 §10.6.4's content-based height is read only by an absolutely positioned box's solve",
            box_subject(el, nbuf, sizeof nbuf));
    return uv_abs_reads_auto_height(el, css_computed_length(el, "height"));
}

static bool uv_cb_width_ask(lxb_dom_element_t *el);

bool used_value_abs_solve_ask(lxb_dom_element_t *el, bool vertical)
{
    lxb_dom_element_t *anc = NULL;
    UvBox box;
    CssPx unused;
    StaticPositionEdge edge;
    char nbuf[160];

    DCHECK(el != NULL, "an absolutely positioned box's solve was asked for with no element");
    box = uv_box_kind(el);
    DCHECKF(uv_abs_positioned(el, box),
            "%s: CSS 2.1 §10.3.7's and §10.6.4's solve is asked only of an absolutely positioned box",
            box_subject(el, nbuf, sizeof nbuf));
    if (used_value_abs_static_position_read(el, vertical, &edge) &&
        !flow_static_position_ask(el, vertical, edge, &unused))
        return false;
    /* An inline ancestor's rectangle is its line boxes' (core/layout/line_box.h), asked here so the solve's
       own read of the containing block's extent finds it answered. */
    if (used_value_abs_containing_block(el, &anc) == USED_VALUE_ABS_CB_INLINE) {
        lxb_dom_element_t *est = NULL;
        UsedValueInlineCb r;

        if (!used_value_inline_cb_ask(anc, &est, &r)) return false;
    }
    /* The solve reads the containing block's width on both axes: §10.3.7's constraint equation, and the
       percentages of the margins and paddings §10.6.4's equation holds. */
    if (!uv_cb_width_ask(el)) return false;
    /* A table is sized by CSS 2.1 §17.5.2's columns and, on the block axis, §17.5.3's rows. */
    if (box == UV_BOX_TABLE) {
        const TableUsedWidths *widths;
        const TableUsedHeights *heights;

        if (!intrinsic_inline_sizes_ask(el)) return false;
        if (!vertical) return table_widths_question_ask(table_ref_of_element(el), true, &widths);
        if (!table_heights_question_ask(table_ref_of_element(el), true, &heights)) return false;
    } else if (!vertical) {
        /* §10.3.7's first entry, rule 1 and rule 3 shrink-to-fit: each has `width` and one of `left`/`right`
           auto. A replaced box's width is its natural one (`uv_replaced_size`). */
        if (replaced_element_of(el).replaced || !uv_len_is_auto(css_computed_length(el, "width"))) return true;
        if (!uv_len_is_auto(css_computed_length(el, "left")) && !uv_len_is_auto(css_computed_length(el, "right")))
            return true;
        return intrinsic_inline_sizes_ask(el);
    }
    if (used_value_abs_auto_height_read(el) && !block_flow_auto_height_ask(el, &unused)) return false;
    return used_value_abs_cb_height_ask(el);
}

/* The static position as `uv_abs_solve` reads it, asserting that `used_value_abs_static_position_read`
   reports this read, which core/layout/flow_position.c's out-of-flow origin asks before the solve runs. */
static CssPx uv_abs_static_position(lxb_dom_element_t *el, bool vertical, StaticPositionEdge edge)
{
    StaticPositionEdge e = STATIC_POSITION_BEFORE;
    char nbuf[160];

    DCHECKF(used_value_abs_static_position_read(el, vertical, &e) && e == edge,
            "%s: the solve read the static position at edge %d on the %s axis and "
            "`used_value_abs_static_position_read` does not report that read",
            box_subject(el, nbuf, sizeof nbuf), (int)edge, vertical ? "block" : "inline");
    return flow_static_position(el, vertical, edge);
}

/* The edge the solve's static position is read at, which its offsets on the axis being `auto` guarantees. */
static StaticPositionEdge uv_abs_static_edge(lxb_dom_element_t *el, bool vertical)
{
    StaticPositionEdge edge = STATIC_POSITION_BEFORE;
    bool read = used_value_abs_static_position_read(el, vertical, &edge);
    char nbuf[160];

    DCHECKF(read, "%s: the solve took an entry with both offsets `auto` and reads no static position",
            box_subject(el, nbuf, sizeof nbuf));
    return edge;
}

/* The leading offset that centres the margin box of `content` (with `r`'s margins and `s`'s borders and
   paddings) on `at`, css-position-3 §3.5.1's center arm. */
static CssPx uv_abs_centered_before(CssPx at, UvAbs r, CssPx content, UvSurround s)
{
    CssPx margin_box = css_px_add(css_px_add(r.m_before, r.m_after), css_px_add(content, uv_surround_total(s)));

    return css_px_sub(at, css_px_scale(margin_box, 0.5));
}

static UvAbs uv_abs_solve(lxb_dom_element_t *el, CssLength size_len, bool vertical)
{
    UvSurround s = uv_surround(el, vertical);
    CssPx width_basis = used_value_containing_block_width(el);
    CssPx cb = width_basis;
    CssLength lb = css_computed_length(el, vertical ? "top" : "left");
    CssLength la = css_computed_length(el, vertical ? "bottom" : "right");
    CssLength mb = css_computed_length(el, vertical ? "margin-top" : "margin-left");
    CssLength ma = css_computed_length(el, vertical ? "margin-bottom" : "margin-right");
    bool a_before = uv_len_is_auto(lb), a_after = uv_len_is_auto(la), a_size = uv_len_is_auto(size_len);
    bool a_mb = uv_len_is_auto(mb), a_ma = uv_len_is_auto(ma);
    CssPx free_space, content;
    UvAbs r;

    DCHECK(uv_abs_positioned(el, uv_box_kind(el)),
           "CSS 2.1 §10.3.7 and §10.6.4 are stated over an ABSOLUTELY POSITIONED box and this one is not — "
           "`uv_box_kind` is the classification every §10 rule in this file is dispatched on, so a box "
           "arriving here with another kind has had its section decided twice");
    if (uv_box_kind(el) == UV_BOX_TABLE) {
        lxb_dom_element_t **caps = NULL;
        size_t ncaps = table_box_captions(table_ref_of_element(el), &caps);
        char nbuf[160];

        free(caps);
        if (ncaps > 0)
            DFAILF("%s is an absolutely positioned table with a caption, whose §17.4 wrapper is as wide as the "
                   "wider of the table box and its captions and as tall as all of them. BUILD that wrapper's "
                   "extent as the size this solve takes", box_subject(el, nbuf, sizeof nbuf));
    }
    if (vertical) {
        /* WRITTEN THROUGH A SEPARATE VARIABLE so that the release arm of the assert below is a ZERO-height
           containing block and not the WIDTH one, which is what `cb`'s initialiser holds and which is a
           plausible number from the wrong axis. The assert cannot fire — every rectangle §10.1 gives an
           absolutely positioned box answers `true` — and a state that cannot arise is still a state the
           release build has to leave somewhere defined. */
        CssPx h = css_px(0.0);
        bool definite = used_value_containing_block_height(el, &h);

        cb = h;
        DCHECK(definite,
               "CSS 2.1 §10.6.4's constraint equation needs the HEIGHT of the containing block and §10.1 gave "
               "none. Every rectangle §10.1 hands an absolutely positioned box has one without a layout — the "
               "initial containing block's and the viewport's are the viewport's own, and the fourth case's is "
               "the positioned ancestor's padding box, which §10.5's note says \"can always be resolved\" for "
               "exactly this reason — so an indefinite answer here is `uv_cb`'s walk having produced a case "
               "§10.1 does not give an absolutely positioned box at all");
    }
    /* The equation with the four surrounding terms already taken out: what is left for the five values below
       to share is `before + m_before + SIZE + m_after + after`. */
    free_space = css_px_sub(cb, uv_surround_total(s));
    r.before = a_before ? css_px(0.0) : uv_abs_len(lb, cb);
    r.after = a_after ? css_px(0.0) : uv_abs_len(la, cb);
    uv_abs_margin_pair(mb, ma, width_basis, &r.m_before, &r.m_after);
    content = a_size ? css_px(0.0)
                     : uv_abs_content_of(el,
                                         uv_is_border_box(el)
                                             ? uv_border_box_size(el, uv_abs_len(size_len, cb), vertical)
                                             : uv_abs_len(size_len, cb),
                                         s);

    /* ---- CSS 2.1 §10.3.7's and §10.6.4's FIRST entry: "if all three of `left`, `width` and `right` are
       `auto`" ---- */
    if (a_before && a_size && a_after) {
        /* CSS 2.1 §10.3.7 zeroes the two margins here in its own words ("first set any `auto` values for
           `margin-left` and `margin-right` to 0"); §10.6.4 does not say so at this entry and rule 3, which
           both of them then apply, says it. The two spellings are one behaviour and `r.m_*` already holds a
           zero for an `auto` margin, so there is nothing to do at this line but say why. */
        StaticPositionEdge edge = uv_abs_static_edge(el, vertical);

        if (edge == STATIC_POSITION_BEFORE) {
            /* CSS 2.1 §10.3.7's "…set `left` to the static position and apply rule number three below" — and
               §10.6.4's "set `top` to the static position and apply rule number three below". */
            r.before = uv_abs_static_position(el, vertical, edge);
            content = vertical
                          ? uv_abs_auto_height(el, size_len)
                          : uv_shrink_to_fit_over(
                                el, css_px_sub(css_px_sub(css_px_sub(free_space, r.before), r.m_before),
                                               r.m_after));
            r.after = css_px_sub(css_px_sub(css_px_sub(css_px_sub(free_space, r.before), r.m_before), content),
                                 r.m_after);
        } else if (edge == STATIC_POSITION_AFTER) {
            /* "…otherwise, set `right` to the static position and apply rule number one below", and the same on
               the block axis for css-position-3 §3.5.1's self-end arm. */
            r.after = uv_abs_static_position(el, vertical, edge);
            content = vertical ? uv_abs_auto_height(el, size_len)
                               : uv_shrink_to_fit_over(el, css_px_sub(css_px_sub(css_px_sub(free_space, r.after),
                                                                                 r.m_before),
                                                                      r.m_after));
            r.before = css_px_sub(css_px_sub(css_px_sub(css_px_sub(free_space, r.m_before), content),
                                             r.m_after),
                                  r.after);
        } else {
            /* css-position-3 §3.5.1's center arm: the inset-modified containing block is centred on the static
               position and reaches the nearer containing block edge, and §4.1 sizes the box to fit in it. */
            CssPx at = uv_abs_static_position(el, vertical, edge);
            CssPx reach = css_px_scale(css_px_min(at, css_px_sub(cb, at)), 2.0);

            content = vertical ? uv_abs_auto_height(el, size_len)
                               : uv_shrink_to_fit_over(el, css_px_sub(css_px_sub(css_px_sub(reach,
                                                                                            uv_surround_total(s)),
                                                                                 r.m_before),
                                                                      r.m_after));
            r.before = uv_abs_centered_before(at, r, content, s);
            r.after = css_px_sub(css_px_sub(css_px_sub(css_px_sub(free_space, r.before), r.m_before), content),
                                 r.m_after);
        }
        r.size = uv_abs_exposed_of(el, content, s);
        return r;
    }
    /* ---- the SECOND entry: "if none of the three is `auto`" ------------------------------------------- */
    if (!a_before && !a_size && !a_after) {
        CssPx slack = css_px_sub(css_px_sub(css_px_sub(free_space, r.before), content), r.after);

        if (a_mb && a_ma) {
            /* CSS 2.1 §10.6.4's "…solve the equation under the extra constraint that the two margins get
               equal values". §10.3.7
               adds an exception §10.6.4 deliberately does not: "unless this would make them negative, in
               which case when direction of the containing block is `ltr` (`rtl`), set `margin-left`
               (`margin-right`) to zero and solve for `margin-right` (`margin-left`)". The block axis has no
               such arm and a shared one would have invented it; the inline axis is the containing block's. */
            if (css_logical_axis_is_vertical(used_value_containing_block_mode_element(el), CSS_LOGICAL_AXIS_INLINE) ==
                    vertical &&
                slack.px < 0.0) {
                if (used_value_containing_block_ends_at_leading(el, vertical)) {
                    r.m_after = css_px(0.0);
                    r.m_before = slack;
                } else {
                    r.m_before = css_px(0.0);
                    r.m_after = slack;
                }
            } else {
                CssPx half = css_px_scale(slack, 0.5);

                r.m_before = half;
                r.m_after = half;
            }
        } else if (a_mb) {
            /* "if one of `margin-left` or `margin-right` is `auto`, solve the equation for that value." */
            r.m_before = css_px_sub(slack, r.m_after);
        } else if (a_ma) {
            r.m_after = css_px_sub(slack, r.m_before);
        } else {
            /* CSS 2.1 §10.3.7's "If the values are over-constrained, ignore the value for `left` (in case the
               `direction`
               property of the containing block is `rtl`) or `right` (in case `direction` is `ltr`) and solve
               for that value" — and §10.6.4's, which names `bottom` UNCONDITIONALLY: "if the values are
               over-constrained, ignore the value for `bottom` and solve for that value."
               THE `direction` READ HERE IS THE CONTAINING BLOCK'S and not the static-position containing
               block's, which is the other element §10.3.7 names and which the entry above reads. */
            CssPx fixed = css_px_add(r.m_before, r.m_after);

            /* The ignored value is SOLVED FOR and not adjusted, which is what "ignore the value" means: the
               declared one is dropped out of the equation entirely rather than corrected by the slack. The
               two spellings agree in real arithmetic and not in IEEE, and only this one cannot leave an ulp
               of a declared offset in a coordinate every descendant is placed against. */
            if (used_value_containing_block_ends_at_leading(el, vertical))
                r.before = css_px_sub(css_px_sub(css_px_sub(free_space, fixed), content), r.after);
            else
                r.after = css_px_sub(css_px_sub(css_px_sub(free_space, r.before), fixed), content);
        }
        r.size = uv_abs_exposed_of(el, content, s);
        return r;
    }
    /* ---- the THIRD entry: "otherwise, set `auto` values for `margin-left` and `margin-right` to 0, and pick
       the one of the following six rules that applies". The zeroing is already in `r.m_*`; what is left is the
       six rules, which partition the remaining cases by WHICH of the three is `auto` and are written here in
       the section's own order so each line can be read against its sentence. `free_space` less every term the
       rule has fixed is the value it solves for, so the arithmetic below is the constraint equation once and
       the branches choose its subject. ------------------------------------------------------------------- */
    {
        CssPx fixed = css_px_add(r.m_before, r.m_after);

        if (a_before && a_size) {
            /* Rule 1: "`left` and `width` are `auto` and `right` is not `auto`, then the width is
               shrink-to-fit. Then solve for `left`." CSS 2.1 §10.6.4's rule 1 is "the height is based on the
               content
               per 10.6.7" instead, which is core/layout/block_flow.h's same walk under §8.3.1's escape flags.
               The available width is §10.3.7's own — "this is found by solving for 'width' after setting
               'left' (in case 1) or 'right' (in case 3) to 0" — so the term taken out for THIS rule's `auto`
               offset is a literal zero and `right` is declared. */
            content = vertical ? uv_abs_auto_height(el, size_len)
                               : uv_shrink_to_fit_over(el, css_px_sub(css_px_sub(free_space, fixed), r.after));
            r.before = css_px_sub(css_px_sub(css_px_sub(free_space, fixed), content), r.after);
        } else if (a_before && a_after) {
            /* Rule 2: "`left` and `right` are `auto` and `width` is not `auto`, then if the `direction`
               property of the element establishing the static-position containing block is `ltr` set `left`
               to the static position, otherwise set `right` to the static position. Then solve for `left`
               (if `direction` is `rtl`) or `right` (if `direction` is `ltr`)." §10.6.4's rule 2 is the same
               shape with no `direction` in it: "set `top` to the static position … and solve for `bottom`".
               THIS IS THE SECOND ENTRY THAT NEEDS A STATIC POSITION and it is the one a real page reaches:
               a box with a declared size and no declared offsets is exactly this rule on both axes. */
            StaticPositionEdge edge = uv_abs_static_edge(el, vertical);

            if (edge == STATIC_POSITION_BEFORE) {
                r.before = uv_abs_static_position(el, vertical, edge);
                r.after = css_px_sub(css_px_sub(css_px_sub(free_space, r.before), fixed), content);
            } else if (edge == STATIC_POSITION_AFTER) {
                r.after = uv_abs_static_position(el, vertical, edge);
                r.before = css_px_sub(css_px_sub(css_px_sub(free_space, r.after), fixed), content);
            } else {
                r.before = uv_abs_centered_before(uv_abs_static_position(el, vertical, edge), r, content, s);
                r.after = css_px_sub(css_px_sub(css_px_sub(free_space, r.before), fixed), content);
            }
        } else if (a_size && a_after) {
            /* Rule 3: "`width` and `right` are `auto` and `left` is not `auto`, then the width is
               shrink-to-fit. Then solve for `right`", over the available width "found by solving for `width`
               after setting … `right` (in case 3) to 0". */
            content = vertical ? uv_abs_auto_height(el, size_len)
                               : uv_shrink_to_fit_over(el, css_px_sub(css_px_sub(free_space, fixed), r.before));
            r.after = css_px_sub(css_px_sub(css_px_sub(free_space, r.before), fixed), content);
        } else if (a_before) {
            /* Rule 4: "`left` is `auto`, `width` and `right` are not `auto`, then solve for `left`." */
            r.before = css_px_sub(css_px_sub(css_px_sub(free_space, fixed), content), r.after);
        } else if (a_size) {
            /* Rule 5: "`width` is `auto`, `left` and `right` are not `auto`, then solve for `width`." It is
               the one rule whose subject is the SIZE and is therefore the one that can come out negative on a
               box whose two offsets already exceed its containing block; css-sizing-3 §3.1 "Sizing
               Properties"' "the inner size is always floored at zero" is what that floor is, and it is the
               same sentence §10.3.3's equation is floored by one function up. */
            content = css_px_max(
                css_px_sub(css_px_sub(css_px_sub(free_space, r.before), fixed), r.after), css_px(0.0));
        } else {
            /* Rule 6: "`right` is `auto`, `left` and `width` are not `auto`, then solve for `right`." */
            DCHECK(a_after,
                   "CSS 2.1 §10.3.7's six rules partition the cases in which at least one and not all three "
                   "of the offsets and the size are `auto`, and the two entries above took the all-three and "
                   "the none-at-all cases — so a box reaching this line with nothing `auto` is one of those "
                   "three tests disagreeing with the other two about what `auto` is");
            r.after = css_px_sub(css_px_sub(css_px_sub(free_space, r.before), fixed), content);
        }
        r.size = uv_abs_exposed_of(el, content, s);
    }
    return r;
}

/* css-grid-1 §6.2 "Grid Item Sizing" for `height: auto`, the block-axis twin of the width below:
   `align-self: normal` behaves as `stretch` for a non-replaced item, whose stretch-fit size fills the grid
   area's block size less the item's margins, borders and padding. "All other values", and an `auto` block-axis
   margin, size it as fit-content: css-sizing-3 §2.1's clamp of the stretch-fit size between the min-content and
   max-content sizes, which on the block axis are both the content-based height (css-sizing-3 §5.1), so the
   item is as tall as its content laid out as a block-level box. */
static CssPx uv_grid_item_auto_height(lxb_dom_element_t *el)
{
    lxb_dom_element_t *container = uv_grid_item_container(el);
    UvSurround s;
    CssPx area, margins, content;
    bool definite;

    DCHECK(container != NULL, "a grid item's auto height was asked of a box no grid container holds");
    s = uv_surround(el, true);
    if (uv_grid_item_fits_content(el, container, true)) {
        content = used_value_block_level_content_px(el, true);
    } else {
        definite = used_value_containing_block_height(el, &area);
        DCHECK(definite, "a grid area's height came back indefinite; css-grid-1 §11 makes it definite");
        margins = css_px_add(used_value_px(el, "margin-top"), used_value_px(el, "margin-bottom"));
        content = css_px_max(css_px_sub(css_px_sub(area, uv_surround_total(s)), margins), css_px(0.0));
    }
    if (!uv_is_border_box(el)) return content;
    return css_px_add(content, uv_surround_total(s));
}

/* One horizontal margin as the width's available space reads it: an `auto` one is the free space the width
   leaves (css-grid-1 §10.2), so the width is sized with it as zero. */
static CssPx uv_grid_item_sizing_margin(lxb_dom_element_t *el, const char *name, const char *opposite, UvBox box)
{
    CssLength len = css_computed_length(el, name);

    return uv_len_is_auto(len) ? css_px(0.0) : uv_margin(el, name, opposite, len, box, NULL);
}

/* css-grid-1 §6.2 "Grid Item Sizing" for `width: auto`: "A grid item is sized within the containing block
   defined by its grid area", and for `normal` or `stretch` self-alignment a non-replaced item takes "the
   inline size calculation rules for non-replaced boxes (defined in CSS 2 § 10.3.3 Block-level, non-replaced
   elements in normal flow), i.e. the stretch-fit size": the area's width less the item's margins, borders
   and paddings, floored at zero. For "all other values" it is sized "as fit-content", the shrink-to-fit width
   over that same available width, in which an `auto` margin counts as zero (`uv_grid_item_fits_content`
   partitions the two). */
static CssPx uv_grid_item_auto_width(lxb_dom_element_t *el, UvBox box)
{
    lxb_dom_element_t *container = uv_grid_item_container(el);
    UvSurround s;
    CssPx margins, available, content;

    DCHECK(container != NULL, "a grid item's auto width was asked of a box no grid container holds");
    s = uv_surround(el, false);
    margins = css_px_add(uv_grid_item_sizing_margin(el, "margin-left", "margin-right", box),
                         uv_grid_item_sizing_margin(el, "margin-right", "margin-left", box));
    available = css_px_sub(css_px_sub(used_value_containing_block_width(el), uv_surround_total(s)), margins);
    content = uv_grid_item_fits_content(el, container, false) ? uv_shrink_to_fit_over(el, available)
                                                              : css_px_max(available, css_px(0.0));
    if (!uv_is_border_box(el)) return content;
    return css_px_add(content, uv_surround_total(s));
}

static CssPx uv_pass_size(lxb_dom_element_t *el, CssLength len, UvBox box, bool vertical)
{
    /* THE BASIS A PERCENTAGE SIZE RESOLVES AGAINST, AND WHETHER THERE IS ONE — the one difference between the
       two axes, and the reason a percentage `height` reaches this function at all rather than having been
       decided one stage earlier. CSS 2.1 §10.2 makes the horizontal basis the containing block's WIDTH, which
       §10.1's chain always answers. §10.5 makes the vertical one its HEIGHT, which exists only when that
       height is definite — and when it is not, css-sizing-3 §3.2.1 "“Behaving as auto”" says the property
       BEHAVES AS AUTO, so the percentage falls through to the `auto` arms below rather than resolving. */
    CssPx basis = css_px(0.0);
    bool pct = len.kind == CSS_LENGTH_PERCENTAGE || len.kind == CSS_LENGTH_CALCULATED;
    bool resolves = false;

    /* A TABLE CELL'S USED WIDTH IS ANSWERED BEFORE `len` IS EVEN LOOKED AT, and the position is the whole
       point rather than an optimisation. §17.5.2's second paragraph overrides §10.3 for everything inside a
       table — "Note that this section overrides the rules that apply to calculating widths as described in
       section 10.3" — and §17.5 Visual layout of table contents then makes a cell's width a fact about the
       GRID: it is the used width of the columns its rectangle covers, whatever `width` says. §17.5.2.2
       Automatic table layout's step 1 is the only place the declaration is read at all and it reads it as a
       FLOOR ("If the specified 'width' (W) of the cell is greater than MCW, W is the minimum cell width"),
       inside the algorithm `uv_table_cell_used_width` runs.
       SO A PERCENTAGE ON A CELL MUST NOT REACH THE BASIS BELOW. §10.1's containing block for a cell is a
       rectangle no element's content edge is, so resolving one would run a walk that crashes to produce a
       number no rule consults — and `width: 50%` and `width: 50px` on one `<td>` would then answer through
       two different mechanisms, one of them an abort. The DECLARED and `auto` arms further down are where the
       TABLE BOX's own two routes live, because a table's declared `width` IS an operand of §17.5.2's final
       comparison and its percentage does resolve.
       A ROW AND A ROW GROUP ARE ANSWERED HERE TOO, AND ON A STRONGER GROUND THAN THE CELL'S. For a cell the
       declaration is READ and used as a floor; for these two the property DOES NOT APPLY AT ALL — CSS 2.1
       §10.2 Content width: the 'width' property's own line is "all elements but non-replaced inline elements,
       table rows, and row groups" — so there is no arm anywhere below that could have anything to do with
       `len`, and the declared and `auto` cases are ONE route rather than two that happen to agree. That also
       settles the percentage without a second rule: a percentage on a property that does not apply resolves to
       a number no rule reads, so the basis below must not be run for it — and running it would send §10.1's
       walk up into the row/column machinery `uv_cb` decides per `display` rather than by an `else`, to answer a
       question §10.2 has already declined. WHAT IS ANSWERED IS THE BOX'S EXTENT — see
       `uv_table_row_used_width` for why that is a different
       question from a resolved `width` here and for the one caller that can reach it.
       THE KIND IS READ ONCE FOR ALL THREE, which is also what makes this arm the shape of its vertical twin
       below rather than a chain of `&&`s each re-reading `display` through `uv_table_box_kind`. */
    if (!vertical && box == UV_BOX_TABLE) {
        TableBoxKind kind = uv_table_box_kind(el);

        if (kind == TABLE_BOX_CELL) return uv_table_cell_used_width(el);
        if (kind == TABLE_BOX_ROW || table_box_kind_is_row_group(kind))
            return uv_table_row_used_width(el);
    }
    /* AND THE WHOLE BLOCK AXIS OF A TABLE BOX IS ANSWERED HERE, WHICH IS ONE ROUTE WHERE THE INLINE AXIS NEEDS
       THREE. CSS 2.1 §17.5.3 Table height algorithms admits the declaration and the `auto` value into the SAME
       comparison — "A value of 'auto' means that the height is the sum of the row heights plus any cell spacing
       or borders. Any other value is treated as a minimum height" — so a declared height is an INPUT to that
       section and never the used value, for the table box, for a row ("the maximum of the row's computed
       'height', …") and for a cell alike ("The table cell's 'height' property can influence the height of the
       row (see above), but it does not increase the height of the cell box"). There is therefore nothing for a
       later declared-height arm to do with any of the three, and the arms that used to crash for them below are
       gone rather than left standing behind this one.
       SO A PERCENTAGE HEIGHT ON ANY OF THEM MUST NOT REACH THE BASIS BELOW, exactly as a cell's percentage
       width must not: §17.5.3 declines the case in its own words for the two internal boxes ("CSS 2.1 does not
       define how the height of table cells and table rows is calculated when their height is specified using
       percentage values"), and core/layout/table_height.c takes that decline as a recorded choice inside the
       algorithm — where a resolution here would have run §10.1's walk to produce a number no rule consults. The
       TABLE BOX's own percentage is the one case that is neither: it is a real minimum §17.5.3 would use, and
       `th_declared_minimum` crashes for it — naming a BASIS this file does not export, not a box nothing can
       name. §17.4 Tables in the visual formatting model states the rectangle in one sentence: "Percentages on
       'width' and 'height' on the table are relative to the table wrapper box's containing block, not the table
       wrapper box itself", which is the ordinary ancestor box §10.1's walk already answers for a table element.
       WHAT THIS LINE USED TO SAY, AND WHY IT IS RECORDED RATHER THAN DELETED: that the wrapper was an ANONYMOUS
       box §10.5 would have to resolve against. It is not — §17.4 calls it the table's principal block box — and
       even for an anonymous one CSS 2 §9.2.1.1 Anonymous block boxes orders the resolution past it. A reader
       who re-derives "the wrapper is anonymous" from §17.4's own silence about an element naming it would
       re-introduce the whole reading, so the refutation stays beside the rule.
       THIS LINE USED TO SAY THE HEIGHT TWIN OF `used_value_containing_block_width` WAS MISSING, and it is
       rewritten rather than deleted because the reading that produced it is the one a reader re-derives:
       §10.1's walk answers ONE rectangle and a caller that can only ask for its width will reach for a
       number from the other axis. `used_value_containing_block_height` is that twin and takes the same
       walk. WHAT DOES NOT CARRY OVER FROM THE WIDTH IS ITS RETURN TYPE, which is the whole of why the pair
       is not symmetric: §10.1's chain always HAS a width and frequently has no height, so the height entry
       answers §10.7's antecedent first and writes `*out` only when there is a basis to write. */
    if (vertical && box == UV_BOX_TABLE) {
        TableBoxKind kind = uv_table_box_kind(el);

        if (table_box_kind_generates_table_box(kind)) return uv_table_used_height(el);
        if (kind == TABLE_BOX_CELL) return uv_table_cell_used_height(el);
        if (kind == TABLE_BOX_ROW) return uv_table_row_used_height(el);
        uv_table_non_cell_height_fail(el, kind);
    }
    if (pct && !vertical) {
        basis = used_value_containing_block_width(el);
        resolves = true;
    } else if (pct) {
        resolves = used_value_containing_block_height(el, &basis);
    }
    /* CSS 2.1 §10.2: a percentage `width` "is calculated with respect to the width of the generated box's
       containing block", which §10.1 answers — and past that resolution it is a declared length like any
       other, which is why the two arms join here rather than each carrying its own copy of css-sizing-3 §3.3's
       `box-sizing` conversion. §10.2's other sentence, "if the containing block's width depends on this
       element's width, then the resulting layout is undefined in CSS 2.1", is unreachable for the reason
       uv_padding states. A percentage HEIGHT joins the SAME arm when it resolves, which is what makes
       `height: 100%` inside a sized container a declared length here and not a second algorithm. */
    if (len.kind == CSS_LENGTH_ABSOLUTE || resolves) {
        /* `width: calc(100% - 2rem)` joins §10.2's percentage arm and not the length one, because css-values-4
           §10.11 "Computed Value" left the percentage term in the function and §5.6 "Mixing Percentages and
           Dimensions" resolves BOTH terms against §10.2's one basis here — "width: calc(500px + 50%); is
           allowed — both values are converted to absolute lengths and added". It joins the SAME branch as a
           bare percentage rather than getting one of its own, so the table-box and flex-item crashes below run
           for it too; §10.11's own last paragraph is why that matters on a table ("math expressions mixing both
           percentages and non-zero lengths for widths and heights on table columns … MUST be treated as if auto
           had been specified"), and a §17.5 that answered without knowing would get that rule wrong silently.
           THE CLAMP IS css-values-4 §9.1 "Numeric Functions"'s, at its own "at USED VALUE TIME otherwise" — a
           percentage has no number to range-check before this point. CSS 2.1 §10.2 states the range in words
           ("negative values for 'width' are illegal") and css-values-4 §5.1 "Range Restrictions and
           Range Definition Notation" makes a negative LITERAL a dropped declaration, so a negative reaching here is a math
           function's top-level result, which §9.1 says "never cause[s] a declaration to become invalid" and
           clamps instead. That is exactly `width: calc(50% - 100px)` on a narrow viewport, which is the single
           most common thing calc() is written for. `css_px_max` keeps the clamped-away operand's environment
           facts in the domain, so the wide-viewport arm where the subtraction is positive survives the floor. */
        CssPx declared = css_px_max(len.kind == CSS_LENGTH_ABSOLUTE
                                        ? len.px
                                        : css_length_resolve_pct(len, basis),
                                    css_px(0.0));

        /* §10.3.3, §10.3.5, §10.3.7 and §10.3.9 all agree on this one case and each says it in its own words:
           the equation solves for `width` only when `width` is `auto`, so a declared length IS the used value.
           §10.6.2 and §10.6.3 say the same for `height`. What does NOT agree is a table box and a flex or grid
           item, and both crash below. */
        /* CSS 2.1 §17.5 owns a TABLE box's width and height and §10 does not apply to either, so a declared
           length is NOT the used value here: it is an INPUT to §17.5's own algorithms. The two axes are two
           different sections and only one of them is built, which is why they split here rather than sharing an
           arm — §17.5.2 Table width algorithms: the 'table-layout' property takes the declared width as a
           minimum ("the used width is the greater of W, CAPMIN, and … MIN") and core/layout/table_width.h runs
           it, while §17.5.3 Table height algorithms says the same of a declared height in its own words and
           core/layout/table_height.h runs that. A TABLE-INTERNAL box is a third case: §17.5.2 is stated over
           "the 'table' or 'inline-table' element", and a cell's, a row's and a row group's widths are each a
           different number. NONE OF THE THREE REACHES THIS LINE — `uv_pass_size` answered all of them before
           the declaration was resolved, and for two different reasons. For a CELL the declaration IS read, as
           §17.5.2.2 Automatic table layout's step 1's floor under its column ("If the specified 'width' (W) of
           the cell is greater than MCW, W is the minimum cell width") rather than as the used value. For a ROW
           and a ROW GROUP it is not read at all: §10.2 Content width: the 'width' property does not apply to
           either ("all elements but non-replaced inline elements, table rows, and row groups"), so there is
           nothing for this arm to do with a declaration those boxes cannot have. */
        if (box == UV_BOX_TABLE) {
            TableBoxKind kind = uv_table_box_kind(el);

            DCHECK(!vertical,
                   "CSS 2.1 §17.5.3 Table height algorithms owns the BLOCK axis of every one of CSS 2.1 §17.2 "
                   "The CSS table model's box types, and `uv_pass_size` routes or refuses all ten of them "
                   "before this function is reached — so a vertical size arriving at §17.5.2 Table width "
                   "algorithms: the 'table-layout' property's arm is that route having been lost, and the "
                   "number it would answer with is this box's WIDTH reported as its height");
            if (table_box_kind_generates_table_box(kind)) return uv_table_used_width(el);
            uv_table_non_cell_width_fail(el, kind);
        }
        /* A TABLE BOX's, a ROW's and a CELL's declared `height` NEVER REACH THIS ARM — `uv_pass_size`
           answered all three above, because CSS 2.1 §17.5.3 Table height algorithms takes the
           declaration as an INPUT to its own comparison rather than as the used value ("Any other
           value is treated as a minimum height"), so the declared and `auto` cases are ONE route.
           The crash that stood here told its reader to build §17.5.3, which is built. */
        /* css-flexbox-1 §9.4 "Cross Size Determination"' STEP 11's SECOND ARM IS THIS FALL-THROUGH AND NOT A
           ROUTE, which is why the flex CROSS axis leaves the crash below by a test and not by a call.
           "Otherwise, the used cross size is the item's hypothetical cross size" — and the hypothetical cross
           size is step 7, "performing layout as if it were an in-flow block-level box WITH THE USED MAIN SIZE
           and the given available space", which for a box with a DECLARED cross size is CSS 2.1 §10.6.2's and
           §10.6.3's one sentence: the declared value IS the used value. That is what the lines below this
           crash compute for every other box, including css-sizing-3 §3.3 "Box Edges for Sizing: the
           box-sizing property"' conversion and §10.2's percentage basis, so calling the component here would
           be a second copy of both and the two would be free to disagree about a `height: 50%`.
           THE USED MAIN SIZE STEP 7 NAMES IS NOT AN OPERAND OF THIS ARM, which is worth stating because step
           7's own sentence carries it and a reader will look for where it went: a declaration decides the
           cross size outright, so the layout step 7 describes has nothing left to measure and the main size
           it would have been measured at does not enter. It enters the OTHER arm, where
           core/layout/flex_cross_size.c reaches `used_value_block_level_content_px`, and that entry's own
           header records the same absence — the main size is re-derived there rather than stated. */
        /* A grid item's declared size is its used value: css-grid-1 §6.2 "Grid Item Sizing" sizes the item
           "within the containing block defined by its grid area" by CSS 2 §10's rules. */
        if (box == UV_BOX_ITEM && uv_grid_item_container(el) == NULL && !uv_flex_item_cross_axis(el, box, vertical)) {
            char nbuf[160];

            DFAILF("%s, %s axis: this box is a FLEX or GRID ITEM, so its used main and cross sizes come from "
                   "its container's algorithm and not from CSS 2.1 §10 at all — a declared `width` is only the "
                   "FLEX BASE SIZE that `flex-grow` and `flex-shrink` then adjust against the container's free "
                   "space, and css-grid-1 §11 \"Grid Layout Algorithm\" sizes a grid item to its track. "
                   "THE SUBJECT AND THE AXIS ARE PRINTED BECAUSE THIS ONE LINE IS FOUR SECTIONS' REFUSAL AND "
                   "NAMED NONE OF THEM: it carried no box and no axis, so a reader could not tell a GRID item "
                   "from a `column` container's item from a `contents` splice, and the remedy it stated had no "
                   "object. The four are now separated below and each names what to build. "
                   "TWO OF THE FIVE CASES THAT USED TO REACH THIS LINE NO LONGER DO, and the sentence is "
                   "rewritten rather than deleted because both readings are ones a reader re-derives. "
                   "css-flexbox-1 §9.7 \"Resolving Flexible Lengths\" IS BUILT (core/layout/flex_line.h) and "
                   "`uv_sized` reaches it before this pass runs at all, so a reader who builds it finds it. "
                   "css-flexbox-1 §9.4 \"Cross Size Determination\"' STEP 11 IS BUILT "
                   "(core/layout/flex_cross_size.h) and a `row` container's item asked for its HEIGHT does not "
                   "reach this crash: step 11's own second arm — \"Otherwise, the used cross size is the "
                   "item's hypothetical cross size\" — is, for a DECLARED cross size, step 7's layout of that "
                   "declaration \"as if it were an in-flow block-level box\", which CSS 2.1 §10.6.2 and "
                   "§10.6.3 make the declared value itself, so that case FALLS THROUGH the test above into the "
                   "lines below and is answered here rather than elsewhere. "
                   "A THIRD CASE LEFT TOO, AND ITS REMEDY WAS MIS-AIMED, WHICH IS WHY THE WHOLE CLAUSE IS "
                   "WRITTEN OUT: it said a `column` container's item is §9.3 in the BLOCK axis for its HEIGHT "
                   "and §9.4's step 11 for its WIDTH, that both components refuse that container by name, and "
                   "to BUILD css-writing-modes-4 §7.4 \"Flow-Relative Mappings\" so they read flow-relative "
                   "edges. The css-flexbox-1 half is exactly right. The css-writing-modes-4 half named a "
                   "section that is not a mapping table at all — §7.4 is the rule for WHOSE writing mode a "
                   "flow-relative question is answered against (\"calculated with respect to the writing mode "
                   "of the containing block of the box\"), and the TABLE is §6.4 \"Abstract-to-Physical "
                   "Mappings\", which core/css/css_logical.c has held, transcribed and asserted, the whole "
                   "time. So a `column` container's item asked for its CROSS size no longer reaches this line: "
                   "`uv_flex_item_cross_axis` asks §6.4 through `flex_container_axis_is_vertical` and a "
                   "DECLARED cross size falls through to §10.2's own answer, whichever physical axis it is on. "
                   "WHAT IS LEFT IS TWO SECTIONS AND EACH IS A DIFFERENT ONE. A GRID item is css-grid-1 §11, "
                   "which shares no step with §9. An item whose BOX parent is not its DOM "
                   "parent is css-display-3 §2.5 \"Box Generation: the none and contents keywords\"' "
                   "`contents` splice, where §9's algorithms are stated over the CONTAINER's items and the "
                   "item list this box is in is not its parent's child list",
                   box_subject(el, nbuf, sizeof nbuf), vertical ? "BLOCK" : "INLINE");
        }
        /* css-sizing-3 §3.3 decides which BOX EDGE the declared length is on, and the used value it exposes.
           It runs on §10.4's SUBSTITUTED limit too — §3.3 says the property "affects the interpretation of ALL
           SIZING PROPERTIES", so a `max-width` under `border-box` bounds the border box and its own content
           box floors at zero, which is what this arm's floor produces. */
        if (uv_is_border_box(el)) return uv_border_box_size(el, declared, vertical);
        return declared;
    }
    /* WHAT FALLS THROUGH IS `auto` OR A PERCENTAGE HEIGHT BEHAVING AS ONE, and the two take the same arms
       below because css-sizing-3 §3.2.1 "“Behaving as auto”" says they are one case: the property "is said to
       BEHAVE AS AUTO" both "when width/height computes to auto" and "when it is defined to behave as if auto
       were specified (as in the case of block percentage heights resolving against an indefinite size, see
       CSS2§10.5)". So `height: 100%` inside an `auto`-height parent reaches §10.6.3's content-based height,
       which is what every user agent does with it, and it does so WITHOUT its computed value having been
       rewritten — §3.1.1's `Computed value: as specified, with <length-percentage> values computed` keeps the
       percentage, so `getComputedStyle` still reports it.
       A MATH FUNCTION TAKES THE SAME ROUTE, and css-values-4 §10.11 "Computed Value" says so by name: "if
       there are special rules for computing percentages in a value (e.g. the height property), they apply
       whenever a math function contains percentages". `height: calc(100% - 2rem)` therefore behaves as auto
       WHOLE under the same antecedent rather than having its percentage half treated separately, which is why
       `pct` above admits both kinds and neither is split. */
    DCHECK(uv_len_is_auto(len) || (pct && vertical),
           "a `width` or `height` reached the `auto` arms as something that is neither `auto` nor a vertical "
           "percentage behaving as one. CSS 2.1 §10.2 and §10.5 admit `<length> | <percentage> | auto`, a "
           "horizontal percentage always has §10.2's basis and resolved above, and css-sizing-3 §3.2's "
           "`min-content`/`max-content`/`fit-content()` are level-3 additions this engine records no "
           "computed-value rule for");
    /* css-flexbox-1 §9.4 "Cross Size Determination"' STEP 11 — a ROUTE by §C-stack's test for its reason:
       delete `flex_cross_size_used_item_cross` and the question still has to be asked, because a flex item's
       cross size was never CSS 2.1 §10's to compute on either axis.
       IT IS ASKED ONCE, ABOVE THE AXIS SPLIT, AND THAT IS THE WHOLE POINT OF ITS POSITION. It used to sit
       inside the VERTICAL arm with a literal `true`, which was correct while step 11 answered only a `row`
       container's item; a second copy of it in the horizontal arm would be the per-site `if` §C-stack bans —
       the same question asked twice, with each spelling free to drift from `uv_limit`'s §4.5 "Automatic
       Minimum Size of Flex Items" test over the identical set. `uv_flex_item_cross_axis` takes THIS PASS's
       own `vertical` and answers for whichever axis §5.1 "Flex Flow Direction: the flex-direction property"
       makes the cross one, which is what that section states — one mapping, not two algorithms.
       NOTHING IT PASSES IS REACHED BEFORE IT. A flex item is never `UV_BOX_ABS` (css-position §2 takes an
       absolutely positioned box out of flow before `uv_box_kind` looks at its parent) and never
       `UV_BOX_TABLE`. A REPLACED item is answered here too, before the replaced question below: step 11 owns its
       cross size, and step 7 measures it through `used_value_block_level_content_px`.
       IT RETURNS A CONTENT EXTENT AND THE CONVERSION IS SPELLED HERE, exactly as it is for
       `block_flow_auto_height` below and for the same reason: §9.4's arithmetic is over content boxes and
       `used_value_px`'s contract is css-sizing-3 §3.3 "Box Edges for Sizing: the box-sizing property"'.
       IT DOES *NOT* RETURN EARLY FROM `uv_sized` THE WAY THE MAIN ROUTE DOES, AND THE DIFFERENCE IS THE
       SECTION RATHER THAN AN OVERSIGHT. §9.7 "Resolving Flexible Lengths" applies §10.4's clamp itself
       ("Clamp each non-frozen item's target main size by its used min and max main sizes"), so running
       §10.4 again over a main size would repeat it. §9.4's step 11 states no clamp at all and §8.3
       "Cross-axis Alignment: the align-items and align-self properties" hands its one to CSS 2.1's
       properties BY NAME — "while still respecting the constraints imposed by
       min-height/min-width/max-height/max-width" — so CSS 2.1 §10.4 "Minimum and maximum widths: 'min-width'
       and 'max-width'"' and §10.7 "Minimum and maximum heights: 'min-height' and 'max-height'"' three steps
       are that clamp and this value is a TENTATIVE used value they run over. That is also what makes a
       percentage limit correct here: those sections re-run the whole pass with the limit substituted, so a
       `max-height: 50%` is resolved against §10.1's basis rather than clamped as a raw number. */
    if (uv_flex_item_cross_axis(el, box, vertical)) {
        lxb_dom_element_t *container = uv_flex_item_container(el, box);
        CssPx cross = flex_cross_size_used_item_cross(container, el);

        if (!uv_is_border_box(el)) return cross;
        return css_px_add(cross, uv_surround_total(uv_surround(el, vertical)));
    }
    /* THE REPLACED QUESTION IS ASKED BEFORE THE BOX TYPE because §10.3 answers it before the box type too:
       five of its ten sections delegate a replaced element's size to §10.3.2, and only the box types §10 does
       not own at all (a table box, a flex or grid item) disagree; a flex item's cross axis has left above. It
       is asked ONLY on this arm — a DECLARED length is the used value for a replaced element and a
       non-replaced one alike, so a `<video style="width:100px">` must not pay for a classification whose
       answer cannot change its size. */
    {
        ReplacedElement rep = replaced_element_of(el);

        if (rep.replaced) return uv_replaced_size(el, &rep, box, vertical);
    }
    /* css-sizing-4 §4.2: an automatic size in the ratio-dependent axis is "calculated the same as for a replaced
       element with a natural aspect ratio and no natural size in that axis" (CSS 2.1 §10.6.2's and §10.3.2's
       ratio arms): the other axis's used size through the ratio. That replaces §10.6.3's content height, which
       §4.3's automatic minimum reads instead, and on the inline axis §10.3.3's equation and shrink-to-fit. */
    {
        UvRatio r;

        if (uv_ratio_dependent(el, box, vertical, &r))
            return uv_ratio_transfer(el, &r, used_value_px(el, vertical ? "width" : "height"), vertical);
    }
    if (vertical) {
        /* CSS 2.1 §10.6.3's CONTENT-BASED HEIGHT — "the distance from its top content edge to … the bottom
           edge of the bottom (possibly collapsed) margin of its last in-flow child" — is core/layout/
           block_flow.h's walk, and so is §10.6.6's redirection of a float's and an inline-block's own `auto`
           height to §10.6.7. Which of the two sections runs is the SAME walk under §8.3.1's escape flags, so
           the three box types below share this arm; every other one has its height from a different spec and
           says so.
           css-sizing-3 §3.3's CONVERSION IS APPLIED TO THE RESULT, exactly as it is to §10.3.3's equation two
           functions down: the walk answers the CONTENT box, which is what CSS 2.1 knows, and css-sizing-3 §3.3
           makes the used value "as exposed for instance through getComputedStyle()" the border box's. */
        /* CSS 2.1 §10.6.4 "Absolutely positioned, non-replaced elements" — this box's height is a term of its
           own constraint equation and not §10.6.3's walk, and the two rules of the six that send it BACK to a
           content-based height (`top` or `bottom` `auto` alongside it) reach §10.6.7 through that equation
           rather than instead of it. `uv_abs_solve` runs the whole chain and this entry reads one of its five
           values; the other four are read by `uv_margin` and by `used_value_abs_offset_px`, from the same
           call, so no two of them can take different branches of the same rule. */
        if (box == UV_BOX_ABS) return uv_abs_solve(el, len, true).size;
        /* A TABLE BOX with `height: auto` does not reach here either, for the same reason and through
           the same route: CSS 2.1 §17.5.3 Table height algorithms owns both of its arms and
           `uv_pass_size` takes them together. §10.6.3's stack of block-level children is not a
           table's height under any value of the property. */
        if (box == UV_BOX_ITEM && uv_grid_item_container(el) != NULL) return uv_grid_item_auto_height(el);
        if (box == UV_BOX_ITEM)
            DFAIL("a FLEX or GRID ITEM with `height: auto` that the css-flexbox-1 §9.4 \"Cross Size "
                  "Determination\"' step 11 route above DECLINED. Its cross size is its CONTAINER's "
                  "algorithm and CSS 2.1 §10.6.3's stack of block-level children is not it. "
                  "THE FLEX HALF OF THE SENTENCE THAT STOOD HERE IS RETIRED AND IS WRITTEN OUT SO IT IS NOT "
                  "REBUILT: it said §9.3 \"Main Size Determination\" collects the items into lines, §9.7 "
                  "\"Resolving Flexible Lengths\" resolves them and §9.4 then gives the item its used cross "
                  "size from the line's, and all three are built — core/layout/flex_line.h for the first two "
                  "and core/layout/flex_cross_size.h for step 11 — so a reader who follows the old sentence "
                  "builds them a second time. WHAT REACHES THIS LINE IS WHAT THAT ROUTE DECLINES and each is "
                  "a different section: a GRID item, whose block axis css-grid-1 §11 \"Grid Layout "
                  "Algorithm\" sizes to its TRACK; and an item whose BOX parent is not its DOM parent, which "
                  "is css-display-3 §2.5 \"Box Generation: the none and contents keywords\"' `contents` "
                  "splice. A THIRD CASE LEFT THIS LIST AND IS WRITTEN OUT BECAUSE ITS REASONING IS SOUND AND "
                  "ITS CONCLUSION IS NOW FALSE: it read \"a `column` container's item, whose BLOCK axis is "
                  "its MAIN axis and therefore §9.3's rather than §9.4's, refused by "
                  "core/layout/flex_line.c at its own entry\". The first half stays exactly true — that "
                  "item's height IS its main size and css-flexbox-1 §9.3 \"Main Size Determination\" owns "
                  "it — and the refusal is gone: core/layout/flex_line.c reads css-writing-modes-4 §7.2 "
                  "\"Dimensional Mapping\"' BLOCK dimension now, so `uv_flex_item_main_size` ANSWERS that "
                  "box and returns from `uv_sized` before this function is entered at all. A reader who "
                  "re-derives the old sentence goes looking for a refusal that no longer exists. BUILD the "
                  "one the box in front of you is");
        /* css-grid-1 §5.2 "Sizing Grid Containers": "In both inline and block formatting contexts, the grid
           container's auto block size is its max-content size", which the walk below answers for either; it
           routes a flex container of either level to css-flexbox-1's content-based block size as well. */
        DCHECK(box == UV_BOX_BLOCK_FLOW || box == UV_BOX_FLOAT || box == UV_BOX_INLINE_BLOCK ||
                   box == UV_BOX_INLINE_FLEX_GRID,
               "an `auto` height reached §10.6.3's walk on a box type whose own section is elsewhere — every "
               "one of them has left through its own crash above, so uv_box_kind's list and this one have come "
               "apart");
        {
            CssPx content = block_flow_auto_height(el);

            if (!uv_is_border_box(el)) return content;
            return css_px_add(content, uv_surround_total(uv_surround(el, true)));
        }
    }
    /* §10.3.5 and §10.3.9 send an `auto` width to SHRINK-TO-FIT, which is a different algorithm from §10.3.3's
       equation over different terms. It was always reachable through CSSOM §9's resolved value; CSSOM VIEW §6's
       `clientWidth` on a floated or inline-block box is the ordinary way a page arrives here. */
    if (box == UV_BOX_FLOAT || box == UV_BOX_INLINE_BLOCK) return uv_shrink_to_fit_width(el, len, box);
    /* CSS 2.2 §10.3.7 "Absolutely positioned, non-replaced elements" — the horizontal twin of the arm above,
       through the same solve. Its rules 1 and 3 send the width to a SHRINK-TO-FIT over an available width that
       is not §10.3.5's, which is why `uv_shrink_to_fit_width` refuses this box by name and the formula is
       spelled over §10.3.7's own available width inside the solve. */
    if (box == UV_BOX_ABS) return uv_abs_solve(el, len, false).size;
    /* The two box types §10 does not own at all reach the `auto` arm as well as the declared one, and their
       `auto` case is a DIFFERENT algorithm from their declared case, so each says which. */
    /* A TABLE box with `width: auto` is CSS 2.1 §17.5.2.2 Automatic table layout's, and §17.5.2.1 Fixed table
       layout sends its own `auto` case there too ("A value of 'auto' (for both 'display: table' and 'display:
       inline-table') means use the automatic table layout algorithm"), so `table-layout` does not reach this
       line at all — core/layout/table_width.h owns that dispatch. §10.3.3's equation does not apply to a table
       and never did. */
    /* A CELL never reaches here either — `uv_pass_size` answers it before this function is called, because
       §17.5's grid decides a cell's width whether the declaration is `auto` or a length and the two arms are
       therefore ONE route. A ROW and a ROW GROUP are ONE route for a stronger reason and are answered in the
       same place: §10.2 Content width: the 'width' property does not apply to either, so there is no declared
       arm for their `auto` arm to differ from. What is left is the COLUMN machinery, which is the one question
       the declared arm also has and is refused by the same function. */
    if (box == UV_BOX_TABLE) {
        TableBoxKind kind = uv_table_box_kind(el);

        DCHECK(!vertical,
               "CSS 2.1 §17.5.3 Table height algorithms owns the BLOCK axis of every one of CSS 2.1 §17.2 "
               "The CSS table model's box types, and `uv_pass_size` routes or refuses all ten of them "
               "before this function is reached — so a vertical size arriving at §17.5.2 Table width "
               "algorithms: the 'table-layout' property's arm is that route having been lost, and the "
               "number it would answer with is this box's WIDTH reported as its height");
        if (table_box_kind_generates_table_box(kind)) return uv_table_used_width(el);
        uv_table_non_cell_width_fail(el, kind);
    }
    /* A FLEX ITEM NEVER REACHES THIS LINE: `uv_flex_item_main_size` and `uv_flex_item_cross_axis` answer both of
       its axes from its box-tree container. So an item here is one of two things, told apart by the container
       its box parent is: a grid item, sized from its grid area, or a flex item the box tree did not splice. */
    if (box == UV_BOX_ITEM) {
        CssDisplay pd;
        bool have = css_box_parent_display(lxb_dom_interface_node(el), &pd);

        DCHECK(have, "a box classified as a flex or grid item has no box parent with a `display` — uv_box_kind "
                     "read that same parent to classify it");
        if (css_display_spells(pd, CSS_KEYWORD_GRID) || css_display_spells(pd, CSS_KEYWORD_INLINE_GRID))
            return uv_grid_item_auto_width(el, box);
        DFAIL("a FLEX ITEM spliced into its container by `display: contents` whose box-tree container "
              "(core/layout/box_tree.h's box_tree_parent) is not the flex container its box parent's `display` "
              "names. css-display-3 §2.5 \"Box Generation: the none and contents keywords\": the element with "
              "`contents` \"must be treated as if it had been replaced in the element tree by its contents\", so "
              "css-flexbox-1's algorithms see this box among the flex container's items. BUILD the splice in the "
              "box tree so its parent is that container");
    }
    /* An inline-level grid container "is sized as an atomic inline-level box (such as an inline-block)"
       (css-grid-1 §5.2 "Sizing Grid Containers"), and an inline-level flex container "using the rules of the
       formatting context in which it participates" (css-flexbox-1 §9.2 "Line Length Determination"): §10.3.9's
       shrink-to-fit over the module's own intrinsic sizes, which core/layout/intrinsic_size.h answers for both. */
    if (box == UV_BOX_INLINE_FLEX_GRID) return uv_shrink_to_fit_width(el, len, box);
    DCHECK(box == UV_BOX_BLOCK_FLOW,
           "an `auto` width reached §10.3.3's constraint equation on a box that is not block-level in normal "
           "flow — every other box type in uv_box_kind's list has left through its own section above, so the "
           "two lists have come apart");
    return uv_block_auto_width(el, len, box);
}

/* CSS 2.1 §10.4 "Minimum and maximum widths: 'min-width' and 'max-width'" and §10.7 "Minimum and maximum
 * heights: 'min-height' and 'max-height'" — THE ORDINARY ALGORITHM, three steps, in the spec's own order.
 * §10.4: "The tentative used width is calculated (without 'min-width' and 'max-width') following the rules
 * under 'Calculating widths and margins' above. If the tentative used width is greater than 'max-width', the
 * rules above are applied again, but this time using the computed value of 'max-width' as the computed value
 * for 'width'. If the resulting width is smaller than 'min-width', the rules above are applied again, but this
 * time using the value of 'min-width' as the computed value for 'width'." §10.7 is the same three sentences
 * about `height`, which is why one function takes `vertical`.
 *
 * THE ORDER IS NOT COMMUTATIVE AND IS NOT A `clamp()`. Step 3 is stated over "the RESULTING width" — the
 * output of step 2 — so `min-width` wins when the two conflict, and running them the other way round or as one
 * three-argument min/max would give the box `max-width` instead. That is the whole of what "take the max-width
 * as max(min, max)" achieves in the OTHER algorithm, and it is achieved here by the sequence.
 *
 * WHY THE SUBSTITUTION IS THE ANSWER AND `min`/`max` OVER TWO NUMBERS IS NOT. The re-run is over "the rules
 * above", which is all of §10.3 — so it re-solves whichever MARGIN was `auto`. `margin: 0 auto; max-width:
 * 1200px` on an `auto`-width block is the case: step 1 gives the box the containing block's whole width with
 * both margins at rule 5's zero, and step 2 makes the width 1200 and the margins rules 4 and 6's SLACK, which
 * is what centres it. Clamping the number alone leaves the margins at zero and the box hard against the left
 * edge. It also re-runs css-sizing-3 §3.3's `box-sizing` conversion, which is not the identity: under
 * `border-box` a `max-width` smaller than the paddings and borders floors the CONTENT box at zero and the
 * border box ends up at the surround, not at the limit.
 *
 * AND THE CLAMPED VALUE STAYS CONCOLIC, which is why the substitution goes through `css_px_min`/`css_px_max`
 * rather than taking the limit's `CssPx` whole. Those two are documented for exactly this caller: the result
 * carries the UNION of both operands' environment facts, "because the operand that lost at this viewport is
 * the one that wins at another". A `max-width: 400px` on a `width: 50vw` box picks 400 at 1280 and the ICB's
 * fact still rides it, so a page branching on the used width still forks the narrow-viewport world where 50vw
 * wins. Taking the limit alone would delete that arm exactly as a `min(50vw, 400px)` collapsing to 400 would.
 * The NUMBER is still the second pass's — `css_px_min` picks the limit because the step's own condition says
 * the tentative exceeds it, and `uv_pass_size` then runs the rules on it — so nothing here is arithmetic
 * standing in for the re-run. */
typedef struct {
    CssLength len;   /* the computed size the FINAL pass ran with — the raw value, or §10.4's substituted limit */
    CssPx     used;  /* that pass's used value, in the box css-sizing-3 §3.3 exposes */
} UvSized;

/* `len` is the computed size step 1 runs with: the property's own, or css-sizing-3 §5.2.1's substitution for a
   cyclic percentage, which `cyc` applies to the limits (used_value_replaced_contribution_px). */
static UvSized uv_sized_as(lxb_dom_element_t *el, UvBox box, bool vertical, CssLength len, UvCyclic cyc)
{
#if APICLIENT_DEV
    size_t open;   /* this question's entry on the job's stack; release stacks none */
#endif
    UvSized r;
    UvLimits lim;

    /* The single exit below closes the question on every path; §10.4's flex and table returns are early, so
       they jump to it. A guarding forwarder would cost a C frame per ask. */
    r.len = len;
    LAYOUT_QUESTION_OPEN(open,
                         layout_question(LAYOUT_Q_UV_SIZED, el, vertical ? "height" : "width",
                                         (unsigned) box + 1u),
                         "THE REPEAT IS THIS BOX'S OWN FINAL PASS STANDING AS ITS OWN INPUT, and the two "
                         "shapes that reach it WITHOUT crossing `used_value_px` are the two this kind exists "
                         "to name: css-flexbox-1 §9.4 \"Cross Size Determination\"' step 7 re-entering "
                         "`used_value_block_level_content_px` for the item it is already laying out, and "
                         "CSS 2.1 §10.3.7's solve re-entering `used_value_abs_offset_px` for the box whose "
                         "offset it is already solving. FIX IT AT THE RULE THAT RE-ENTERS: read the chain for "
                         "the first node whose operand the frame below ALREADY HOLDS and pass it down rather "
                         "than re-deriving it, which is what `used_value_block_level_content_px` does one "
                         "line later with css-sizing-3 §3.3's conversion — spelled out in its own words "
                         "rather than taken from `uv_content_size`, because that helper re-enters. AND A "
                         "THIRD SHAPE CROSSES `used_value_px` AND IS STILL INVISIBLE TO ITS KIND: a `width` "
                         "ask and a `margin-left` ask are two DIFFERENT used-value questions that resolve to "
                         "this ONE size question, so the pair repeats here and nowhere else — which is why "
                         "this kind is not redundant with the one above it");
    /* STEP 1 — the TENTATIVE used value, "calculated WITHOUT 'min-width' and 'max-width'". It runs before the
       limits are even read, which is also what sends the box types §10 does not own to their own section — a
       flex or grid item to its crash, and a table box to CSS 2.1 §17.5.2 Table width algorithms: the
       'table-layout' property — rather than to `uv_limits`' assert that they never arrive. */
    /* css-flexbox-1 §9.3 "Main Size Determination"' USED MAIN SIZE, TAKEN BEFORE STEP 1 AND RETURNED WHOLE —
       the same shape as the table return below and for the same reason: §10.4's three steps are not this box's
       algorithm, and §9.7 "Resolving Flexible Lengths" has ALREADY applied the limits its own step names
       ("Clamp each non-frozen item's target main size by its used min and max main sizes and floor its
       content-box size at zero"). Running §10.4 over the answer would not merely repeat that clamp, it would
       ask `uv_limits` for a flex item's `min-width: auto` — which is css-flexbox-1 §4.5 "Automatic Minimum
       Size of Flex Items"' content-based minimum and which `uv_limit` refuses by name, because §4.5 is
       answered INSIDE the flex layout where the container's own inner main size is in hand.
       `len` IS SET TO THE ANSWER for the reason §10.4's own two re-runs set it: a caller reading it back is
       reading the size THE FINAL PASS RAN WITH, and for this box that pass was §9.7. */
    {
        CssPx flexed;

        if (uv_flex_item_main_size(el, box, vertical, &flexed)) {
            r.len = uv_len_px(flexed);
            r.used = flexed;
            goto done;
        }
    }
    r.used = uv_pass_size(el, r.len, box, vertical);
    /* §10.4's THREE STEPS DO NOT RUN OVER A TABLE BOX, and that is the section's own sentence rather than a
       shortcut: "In CSS 2.1, the effect of 'min-width' and 'max-width' on tables, inline tables, table cells,
       table columns, and column groups is undefined", with §10.7 saying the same of rows and row groups. So the
       tentative value IS the used value here, and `uv_limits`' assert that no table box ever reaches it stays
       true — which is what it is for. The comment above used to say the crashes were what kept a table out of
       that assert; §17.5.2 now ANSWERS for a table's width, so the return is what keeps it out. */
    if (box == UV_BOX_TABLE) goto done;
    lim = uv_limits(el, box, vertical, cyc);
    {
        ReplacedElement rep;

        if (uv_ratio_table_applies(el, box, vertical, r.len, &lim, cyc, &rep)) {
            r.len = uv_len_px(uv_ratio_table(el, &rep, box, vertical, cyc));
            r.used = uv_pass_size(el, r.len, box, vertical);
            goto done;
        }
    }
    /* STEP 2 — "if the tentative used width is greater than 'max-width' … using the computed value of
       'max-width' as the computed value for 'width'". */
    if (lim.has_max && r.used.px > lim.max.px) {
        r.len = uv_len_px(css_px_min(r.used, lim.max));
        r.used = uv_pass_size(el, r.len, box, vertical);
    }
    /* STEP 3 — "if the RESULTING width is smaller than 'min-width' …", over step 2's output and not over
       step 1's, which is what makes `min-width` win a conflict. */
    if (lim.has_min && r.used.px < lim.min.px) {
        r.len = uv_len_px(css_px_max(r.used, lim.min));
        r.used = uv_pass_size(el, r.len, box, vertical);
    }
    DCHECK(!lim.has_max || !lim.has_min || lim.min.px <= lim.max.px || r.used.px >= lim.min.px,
           "§10.4/§10.7 ran with a `min-` limit ABOVE the `max-` one and the floor did not win. The two steps "
           "are ordered so that it does — step 3 is stated over step 2's result — and this is the "
           "configuration the OTHER algorithm normalises away with \"take the max-width and max-height as "
           "max(min, max)\". A used value below the floor here means the two steps ran in the wrong order or "
           "step 3's own re-run did not take");
done:
    LAYOUT_QUESTION_CLOSE(open);
    return r;
}

/* One horizontal edge of `el` for its stretch-fit width: an `auto` one is zero (css-sizing-3 §4.2 "Stretch-fit
   Sizing: filling the containing block": "treat auto margins as zero"), a percentage resolves against the
   containing block's width. */
static CssPx uv_stretch_edge(lxb_dom_element_t *el, const char *name, CssPx cb_width)
{
    CssLength l = css_computed_length(el, name);

    if (uv_len_is_auto(l)) return css_px(0.0);
    if (l.kind == CSS_LENGTH_ABSOLUTE) return l.px;
    return css_length_resolve_pct(l, cb_width);
}

/* css-sizing-3 §4.2's stretch-fit inline size of `el` as a content width: the containing block's width less
   its margins, borders and padding (and, for an absolutely positioned box, its two horizontal insets),
   floored at zero. */
static CssPx uv_stretch_fit_content_width(lxb_dom_element_t *el, UvBox box)
{
    CssPx cbw = used_value_containing_block_width(el);
    CssPx a = css_px_sub(cbw, uv_surround_total(uv_surround(el, false)));

    a = css_px_sub(css_px_sub(a, uv_stretch_edge(el, "margin-left", cbw)), uv_stretch_edge(el, "margin-right", cbw));
    if (box == UV_BOX_ABS)
        a = css_px_sub(css_px_sub(a, uv_stretch_edge(el, "left", cbw)), uv_stretch_edge(el, "right", cbw));
    return css_px_max(a, css_px(0.0));
}

/* The preferred size a pass runs with. css-sizing-3 §3.2's intrinsic keywords become the length they size the
   box to: in the inline axis the keyword's size over the box's §5.1 pair and its stretch-fit width
   (core/layout/intrinsic_size.h), in the box-sizing box §3.3 measures; for a block size "this is equivalent to
   its automatic size", so `auto`. */
static CssLength uv_preferred_len(lxb_dom_element_t *el, UvBox box, bool vertical)
{
    CssLength len = css_computed_length(el, vertical ? "height" : "width");
    CssPx w;

    if (!uv_len_is_intrinsic_keyword(len)) return len;
    if (vertical) {
        len.keyword = CSS_KEYWORD_AUTO;
        return len;
    }
    w = intrinsic_keyword_inline_px(el, len.keyword, uv_stretch_fit_content_width(el, box));
    if (uv_is_border_box(el)) w = css_px_add(w, uv_surround_total(uv_surround(el, false)));
    return uv_len_px(w);
}

static UvSized uv_sized(lxb_dom_element_t *el, UvBox box, bool vertical)
{
    return uv_sized_as(el, box, vertical, uv_preferred_len(el, box, vertical), UV_CYCLIC_NONE);
}

static bool uv_len_has_pct(CssLength len)
{
    return len.kind == CSS_LENGTH_PERCENTAGE || len.kind == CSS_LENGTH_CALCULATED;
}

CssPx used_value_replaced_contribution_px(lxb_dom_element_t *el, bool min_content)
{
    UvBox box;
    CssLength width;
    UvSized r;

    DCHECK(el != NULL && replaced_element_of(el).replaced,
           "css-sizing-3 §5.2.1's replaced contribution was asked of no element or of a non-replaced one");
    box = uv_box_kind(el);
    width = uv_preferred_len(el, box, false);
    if (min_content && (uv_len_has_pct(width) || uv_len_has_pct(css_computed_length(el, "max-width")))) {
        /* §5.2.1: "If the box is replaced, a cyclic percentage in the value of any max size property or
           preferred size property (width/max-width/height/max-height), is resolved against zero when
           calculating the min-content contribution in the corresponding axis." Chrome 155.0.8059.84 compresses
           the whole content width to zero instead: an img of width 200 with `max-width: calc(50% + 30px)`, or
           with `width: calc(50% + 30px)`, in a `width: min-content` box contributes 0 where the text gives 30
           (fixture replacedpct, rows d and g). The engine follows Chrome; §10.4's floor still applies. */
        width = uv_len_px(css_px(0.0));
    } else if (uv_len_has_pct(width)) {
        /* "treated ... for the purpose of calculating the box's max-content contributions only as that
           property's initial value". */
        const CssLength as_auto = { CSS_LENGTH_KEYWORD, css_px(0.0), 0.0, CSS_KEYWORD_AUTO, NULL };

        width = as_auto;
    }
    r = uv_sized_as(el, box, false, width, min_content ? UV_CYCLIC_MIN_CONTENT : UV_CYCLIC_MAX_CONTENT);
    if (!uv_is_border_box(el)) return r.used;
    return css_px_sub(r.used, uv_surround_total(uv_surround(el, false)));
}

/* CSS 2.1 §10.6.4 "Absolutely positioned, non-replaced elements"' and §10.3.7's TWO MARGINS, SPLIT OFF FROM
   THE SOLVE IN EVERY CASE THE SOLVE DOES NOT SOLVE THEM — which is what keeps the used-value graph ACYCLIC.
   Reading them out of `uv_abs_solve` unconditionally is a CYCLE on a real page: rules 1 and 3 take "the
   height is based on the content per 10.6.7", §10.6.7's walk is core/layout/block_flow.c's, and that walk
   asks the box for its own `margin-top` — which came back here and ran the same solve again. Nothing bounds
   it, because nothing in it makes progress. Measured on webamp.org: 1209 C frames of one six-frame cycle on
   a `top: 40%` / `bottom: auto` / `height: auto` box and a SIGSEGV on the stack guard page, with the
   `margin-top` the recursion had gone looking for already sitting in the calling frame's `r.m_before`.

   WHY THE SPLIT IS SOUND RATHER THAN A NARROWING, IN THE SECTION'S OWN WORDS. §10.6.4 solves FOR a margin
   in exactly ONE of its three entries — "If none of the three are 'auto': If both 'margin-top' and
   'margin-bottom' are 'auto', solve the equation under the extra constraint that the two margins get equal
   values" — while every one of the six rules of the third entry says instead "set 'auto' values for
   'margin-top' and 'margin-bottom' to 0", which is what `uv_abs_margin_pair` already answers with. §10.3.7
   is that section one axis over with the same shape. So `top` or `bottom` being `auto` is SUFFICIENT to know
   the equation will not be solved for a margin — and it is decidable from two computed values, with no SIZE
   in it, which is the whole point: the size is the term whose resolution re-enters.

   AND THAT PREDICATE IS EXACTLY THE ONE THAT REACHES A CONTENT-BASED SIZE. The three sites that ask for one
   are the first entry (all three `auto`) and rules 1 and 3 ("'top' and 'height' are 'auto'", "'height' and
   'bottom' are 'auto'"), so every one of them has `top` or `bottom` `auto` and is answered by the arm below
   that asks the solve for nothing. What is left for the other arm is both offsets declared, which admits the
   second entry and rule 5 ("'height' is 'auto', 'top' and 'bottom' are not 'auto', then ... solve for
   'height'") — and neither of those consults the content. The cycle is closed BY CONSTRUCTION and not by a
   recursion limit, which §NO BOUNDS forbids and which would have truncated a legitimately deep box tree.

   THE PAIR IS UNCHANGED ON EVERY PATH: `r.m_before` and `r.m_after` are written once at the top of
   `uv_abs_solve` and reassigned ONLY inside its second entry, so wherever this arm answers directly the solve
   would have answered with the identical values. Both roads go through `uv_abs_margin_pair`.

   NAMED RESIDUAL. This closes the ONE cycle the used-value graph is known to have; it asserts nothing about
   the others, so a second one still ends as a stack-guard SIGSEGV rather than as a §Offensive-programming
   abort that names its own operand. The next diff is a dev-only CYCLE DETECTOR over `uv_abs_solve` — an
   intrusive stack of the (element, axis) pairs currently being solved, pushed and popped by a wrapper so no
   `return` can miss it, and a DFAIL when a pair is re-entered. It is a cycle test and NOT a depth cap: an
   arbitrarily deep box tree still passes, and only self-reference fails. Its absence shows as a terminal
   SIGSEGV whose backtrace is a short frame cycle repeated to the stack guard page, with no @WHY line. */
static void uv_abs_margins(lxb_dom_element_t *el, bool vertical, CssPx *before, CssPx *after)
{
    CssLength lb = css_computed_length(el, vertical ? "top" : "left");
    CssLength la = css_computed_length(el, vertical ? "bottom" : "right");
    CssLength mb = css_computed_length(el, vertical ? "margin-top" : "margin-left");
    CssLength ma = css_computed_length(el, vertical ? "margin-bottom" : "margin-right");

    DCHECK(uv_abs_positioned(el, uv_box_kind(el)),
           "CSS 2.1 §10.3.7 and §10.6.4 are stated over an ABSOLUTELY POSITIONED box and this one is not — "
           "`uv_box_kind` is the classification every §10 rule in this file is dispatched on, so a box "
           "arriving here with another kind has had its section decided twice");
    if (uv_len_is_auto(lb) || uv_len_is_auto(la)) {
        uv_abs_margin_pair(mb, ma, used_value_containing_block_width(el), before, after);
        return;
    }
    {
        UvAbs abs = uv_abs_solve(el, uv_sized(el, uv_box_kind(el), vertical).len, vertical);

        *before = abs.m_before;
        *after = abs.m_after;
    }
}

/* The ten physical box-model lengths `used_value_px` answers, in LAYOUT_Q_USED_VALUE_PX's parameter order: a
   question's `code` is its property's index plus one. The four margins and the four paddings are each in CSS 2.1
   §8.1's side order, top, right, bottom and left, so a side's opposite is two entries on. */
static const char *const UV_PX_PROPERTIES[] = {
    "margin-top", "margin-right", "margin-bottom", "margin-left",
    "padding-top", "padding-right", "padding-bottom", "padding-left",
    "width", "height",
};
enum { UV_PX_PADDING = 4, UV_PX_WIDTH = 8, UV_PX_HEIGHT = 9, UV_PX_N = 10 };

const char *used_value_px_property(unsigned code)
{
    return code >= 1 && code <= UV_PX_N ? UV_PX_PROPERTIES[code - 1] : NULL;
}

/* The question parameter of `name`, or 0 after the DFAIL for a property this component does not compute. */
static unsigned uv_px_code(const char *name)
{
    unsigned i;

    DCHECK(name != NULL, "a used value was asked for with no property name");
    for (i = 0; i < UV_PX_N; i++)
        if (strcmp(UV_PX_PROPERTIES[i], name) == 0) return i + 1;
    DFAIL("CSSOM §9 routed a property to CSS 2.1 §10's used value that this component does not compute. It "
          "carries the ten PHYSICAL box-model lengths — the four margins, the four paddings, `width` and "
          "`height`. §9's own used-if-rendered list also names the LOGICAL spellings (`inline-size`, "
          "`margin-block-start`, `padding-inline-end`), which need css-writing-modes §6's mapping to a "
          "physical property before §10 can be asked anything, and `transform-origin`, whose used value is "
          "a position in the TRANSFORM REFERENCE BOX (css-transforms §5) and not a length at all");
    return 0;
}

/* Whether the length `code` names is on the block axis: `height` and the `-top`/`-bottom` sides. */
static bool uv_px_vertical(unsigned code)
{
    unsigned i = code - 1;

    return i < UV_PX_WIDTH ? i % 2 == 0 : i == UV_PX_HEIGHT;
}

/* The used value LAYOUT_Q_USED_VALUE_PX's body computes, over operands its ask phase answered. */
static CssPx uv_px_compute(lxb_dom_element_t *el, unsigned code)
{
    const char *name = UV_PX_PROPERTIES[code - 1];
    unsigned i = code - 1;
    int group = i < UV_PX_PADDING ? 0 : i < UV_PX_WIDTH ? 1 : 2;   /* margin, padding, size */
    int side = i < UV_PX_WIDTH ? (int)(i % 4) : -1;
    bool vertical = uv_px_vertical(code);
    CssLength len;
    UvBox box;
    CssPx out;

    DCHECK(el != NULL && code >= 1 && code <= UV_PX_N, "a used value was computed with no element or no property");
    len = css_computed_length(el, name);
    box = uv_box_kind(el);
    /* CSS 2.1 §10.3.1 "Inline, NON-REPLACED elements" and §10.6.1 are what make `width` and `height` not apply
       to an inline box, and the word that used to be missing from this assert is the one in their titles:
       §10.3.2 "Inline, REPLACED elements" gives an inline `img` a real used width, and §10.2's own
       "Applies to:" line says so too — "all elements but NON-REPLACED inline elements". So the assert is over
       the pair, and the replaced question is asked only when the first two conjuncts have already failed,
       which is exactly the shape whose answer it can change. core/css/css_property_applies.c decides the same
       pair; if these two disagree, one of them read a different image request state than the other. */
    DCHECK(box != UV_BOX_INLINE || group != 2 || replaced_element_of(el).replaced,
           "CSS 2.1 §10.3.1 and §10.6.1 say `width` and `height` do not apply to an inline NON-REPLACED box, "
           "so CSSOM §9's first conjunct is false and the resolved value is the computed value — this call "
           "should never have been made. css_property_applies.c decides it, and the two have come apart");
    /* §10.3.3's margin rules read the `width` §10.4 has already SUBSTITUTED, so a horizontal margin asks
       `uv_sized` for the pass's length before resolving — that is what makes `margin: 0 auto` under a
       `max-width` centre the box. A VERTICAL margin reads no size at all (§10.6.3 gives its `auto` the used
       value 0 outright), so the height is not resolved for it: doing so would run §10.6.3's whole subtree walk
       to answer a question that does not consult it.
       AND THE SAME SENTENCE DECIDES THE HORIZONTAL AXIS PER BOX TYPE — `uv_margin_reads_width` — which this
       arm used not to ask, and the cost was not a wasted walk. §10.3.1's first sentence is "The 'width'
       property does not apply", so an inline non-replaced box has NO used width, and resolving one to hand to
       rules that never read it ran §10.3.3's constraint equation on exactly the box §10.3.3 is not about. Two
       call sites reached it that way — CSSOM VIEW §6's fragment rects and §9.4.2's line-extent test, both
       asking an inline box for the margins §10.3.1 answers with 0. */
    if (group == 0) {
        /* The margin and its opposite, named on both axes: css-flexbox-1 §9.6 step 13 gives a cross-axis pair's
           two `auto` margins different values, as §10.3.3 does a horizontal pair's. */
        const char *self = UV_PX_PROPERTIES[side];
        const char *opposite = UV_PX_PROPERTIES[(side + 2) % 4];

        /* A table item's margins are its wrapper's (css-tables-3 §3.6.1 "Overrides applying in all modes"), and
           the wrapper is the flex or grid item (css-flexbox-1 §4 "Flex Items"), so its container resolves them
           and no table-width equation does. */
        if (box == UV_BOX_TABLE && uv_table_item_container(el) != NULL) box = UV_BOX_ITEM;

        /* CSS 2.1 §10.3.7's and §10.6.4's five values are one answer, so an absolutely positioned box's
           margins come from the one rule chain that solves them with its size and offsets (`uv_abs_margins`),
           never from the dispatch below, which would run that chain a second time and could take another
           branch. The size handed over is the pass's on both axes: §10.4 and §10.7 re-run "the rules above"
           with a limit substituted, so a `margin: auto` box centres against its `max-width`. */
        if (uv_abs_positioned(el, box)) {
            CssPx m_before, m_after;

            uv_abs_margins(el, vertical, &m_before, &m_after);
            /* `side` indexes §8.1's four sides in the order top, right, bottom, left, so the LEADING side of
               either axis is `top` or `left` and the trailing one is its opposite. */
            out = (side == 0 || side == 3) ? m_before : m_after;
        } else if (!vertical && uv_margin_reads_width(box)) {
            CssLength width = uv_sized(el, box, false).len;

            out = uv_margin(el, self, opposite, len, box, &width);
        } else {
            out = uv_margin(el, self, opposite, len, box, NULL);
        }
    }
    else if (group == 1) out = uv_padding(el, len);
    else                 out = uv_sized(el, box, vertical).used;
    return out;
}

/* A used length is LAYOUT_Q_USED_VALUE_PX, a stacked question keyed by (element, property): a function of the
   document, so it is derived once per job and sizing context, and a pair asked while the same pair is open is a
   rule reading a term it is a term of. A rule that needs a term of its own box reaches it internally
   (`uv_block_auto_width` calls `uv_margin`), and css-sizing-3 §5.2.1 "Intrinsic Contributions of
   Percentage-Sized Boxes" resolves a self-referential percentage against zero in core/layout/intrinsic_size.c. */
/* A padding or margin whose computed value is a length is its own used value, so it lays nothing out and is
   answered without stacking: CSS 2.1 §8.4 for a padding, and for a margin every rule of §10.3 and §10.6 but
   §10.3.3's over-constrained horizontal margin of a block in normal flow (`uv_margin`), which reads the width. A
   percentage reads the containing block's width, and `auto` is solved: those are the question. True with `*a`
   written where this answers. */
static bool uv_px_without_question(lxb_dom_element_t *el, unsigned code, LayoutAnswer *a)
{
    CssLength len;

    if (code - 1 >= UV_PX_WIDTH) return false;
    len = css_computed_length(el, UV_PX_PROPERTIES[code - 1]);
    if (len.kind != CSS_LENGTH_ABSOLUTE ||
        (code - 1 < UV_PX_PADDING && !uv_px_vertical(code) && uv_box_kind(el) == UV_BOX_BLOCK_FLOW))
        return false;
    memset(a, 0, sizeof *a);
    a->px = code - 1 >= UV_PX_PADDING ? uv_padding_floor(len.px) : len.px;
    return true;
}

static bool uv_px_question_ask(lxb_dom_element_t *el, unsigned code, LayoutAnswer *a)
{
    LayoutQuestion q = layout_question(LAYOUT_Q_USED_VALUE_PX, el, NULL, code);

    if (uv_px_without_question(el, code, a)) return true;
    LAYOUT_QUESTION_REPEAT_CHECK(q,
        "Fix it at the rule that re-enters and by construction, never by a limit: read the stack for the one link "
        "whose operand the calling frame already holds and split it off there, which is what CSS 2.1 §10.6.4 "
        "\"Absolutely positioned, non-replaced elements\"' two margins are.");
    return layout_job_ask(q, a);
}

bool used_value_px_held(lxb_dom_element_t *el, const char *name)
{
    unsigned code = uv_px_code(name);
    LayoutAnswer a;

    DCHECK(el != NULL, "a used value's residency was asked of no element");
    return code != 0 && (uv_px_without_question(el, code, &a) ||
                         layout_job_peek(layout_question(LAYOUT_Q_USED_VALUE_PX, el, NULL, code), &a));
}

CssPx used_value_px(lxb_dom_element_t *el, const char *name)
{
    unsigned code = uv_px_code(name);
    LayoutJobDrive d;
    LayoutAnswer a;

    DCHECK(el != NULL, "a used value was asked for with no element");
    if (code == 0) return css_px(0.0);
    layout_job_drive_begin(&d);
    while (!uv_px_question_ask(el, code, &a)) (void)block_flow_drive_deferred(&d);
    layout_job_drive_end(&d);
    return a.px;
}

/* The operands a used length of `el` lays out, asked so a resting drive can defer them: the intrinsic inline
   sizes every width on §10.1's containing-block chain reads (`used_value_width_ask`), since a percentage or an
   `auto` width resolves against the next one up, and for a vertical length the box's §10.6.3 content-based
   height where its `height` behaves as auto, or an absolutely positioned box's §10.6.4 solve. False ("not
   yet") when one was deferred. */
/* Whether replaced `el` has initial limits on both axes, so §10.4's ratio table, which reads them, cannot run. */
static bool uv_replaced_limits_initial(lxb_dom_element_t *el)
{
    return css_computed_length_is(el, "min-width", CSS_KEYWORD_AUTO) &&
           css_computed_length_is(el, "max-width", CSS_KEYWORD_NONE) &&
           css_computed_length_is(el, "min-height", CSS_KEYWORD_AUTO) &&
           css_computed_length_is(el, "max-height", CSS_KEYWORD_NONE);
}

/* Whether replaced `el`'s used width reads no containing block: a length or `auto` width with no percentage
   limit, outside a flex or grid container, where CSS 2.1 §10.3.2 answers from its natural sizes or its used height
   (used_value_replaced_auto_width_px) and neither its ratio-only arm nor §10.4's table can run. */
static bool uv_replaced_width_reads_no_cb(lxb_dom_element_t *el, const ReplacedElement *rep)
{
    CssLength w = css_computed_length(el, "width");
    bool w_auto = uv_len_is_auto(w);

    if (uv_box_kind(el) == UV_BOX_ITEM || (!w_auto && w.kind != CSS_LENGTH_ABSOLUTE) ||
        uv_len_has_pct(css_computed_length(el, "min-width")) || uv_len_has_pct(css_computed_length(el, "max-width")))
        return false;
    return !(w_auto && css_computed_length_is(el, "height", CSS_KEYWORD_AUTO) && rep->has_ratio &&
             !(rep->has_width && rep->has_height && uv_replaced_limits_initial(el)));
}

/* Whether that width reads the used height: §10.3.2's ratio arms. */
static bool uv_replaced_width_reads_height(lxb_dom_element_t *el, const ReplacedElement *rep)
{
    if (!uv_len_is_auto(css_computed_length(el, "width")) || !rep->has_ratio) return false;
    return !css_computed_length_is(el, "height", CSS_KEYWORD_AUTO) || (!rep->has_width && rep->has_height);
}

/* Whether replaced `el`'s used height reads its used width: CSS 2.1 §10.6.2's ratio arm where the height behaves
   as auto (`uv_replaced_height`), or §10.4's table, or a flex or grid container's algorithm. */
static bool uv_replaced_height_reads_width(lxb_dom_element_t *el, const ReplacedElement *rep)
{
    bool w_auto = css_computed_length_is(el, "width", CSS_KEYWORD_AUTO);

    if (uv_box_kind(el) == UV_BOX_ITEM) return true;
    if (!used_value_height_behaves_as_auto(el) || !rep->has_ratio) return false;
    return !(w_auto && rep->has_height) ||
           (w_auto && css_computed_length_is(el, "height", CSS_KEYWORD_AUTO) && !uv_replaced_limits_initial(el));
}

static bool uv_operands_ask(lxb_dom_element_t *el, bool vertical)
{
    lxb_dom_element_t *x;
    CssPx h;
    ReplacedElement rep = replaced_element_of(el);

    /* A computed length on `el` or on its containing block chain can be CSS Conditional 5 §7's, which reads the
       content box of an ancestor query container; those are asked before any of them is derived. */
    if (!container_selector_extents_ask(el)) return false;
    /* A width reads the widths on §10.1's chain of containing blocks, except a replaced box's that reads none
       (an atomic inline's contribution to that chain's own intrinsic sizes reads it), which reads at most its
       own used height. A height reads none of them: its walk asks its own content width
       (`block_flow_auto_height_ask`), and a replaced box's ratio, §10.4's constraint table and css-sizing-4
       §4.2's ratio-dependent height read its own used width. */
    if (!vertical && rep.replaced && uv_replaced_width_reads_no_cb(el, &rep))
        return !uv_replaced_width_reads_height(el, &rep) || uv_edge_ask(el, true);
    if (!vertical) {
        for (x = el; x != NULL; x = uv_cb(x).element)
            if (!used_value_width_ask(x)) return false;
    } else if ((rep.replaced ? uv_replaced_height_reads_width(el, &rep)
                             : used_value_height_is_ratio_dependent(el)) &&
               !uv_edge_ask(el, false)) {
        return false;
    }
    /* A table box's height, and a cell's, row's or row group's, is CSS 2.1 §17.5.3's over its table, whose
       operands are the cells' content heights and baselines. */
    if (vertical && uv_box_kind(el) == UV_BOX_TABLE) {
        TableRef table = table_ref_of_element(el);
        const TableUsedHeights *heights;

        if (table_box_kind_generates_table_box(uv_table_box_kind(el)) ? !table_box_ask(table)
                                                                       : !table_box_table_of_ask(el, &table))
            return false;
        if (!table_heights_question_ask(table, true, &heights)) return false;
    }
    /* A flex item's height on its container's cross axis is its line's where it stretches (css-flexbox-1 §9.4
       step 11): the container's inner cross size for a single line, and for several, step 8's measurement of
       every member of every line; otherwise step 7's hypothetical cross size, which reads none of the
       container's cross-axis lengths (`flex_cross_size_used_item_cross_ask` asks each arm's own). A cross-axis
       width is asked with every width on the chain, by `used_value_width_ask`. */
    if (vertical && uv_flex_item_cross_axis(el, uv_box_kind(el), true) &&
        !flex_cross_size_used_item_cross_ask(uv_flex_item_container(el, UV_BOX_ITEM), el))
        return false;
    /* A flex item's length on its container's main axis is its line's css-flexbox-1 §9.7 used main size
       (`uv_flex_item_main_size`), whose operands are its siblings'; `used_value_width_ask` asks it for a `row`
       container's width, and this for a `column` one's height. */
    if (vertical && uv_box_kind(el) == UV_BOX_ITEM) {
        lxb_dom_element_t *flex = uv_flex_item_container(el, UV_BOX_ITEM);

        if (flex != NULL && flex_container_axis_is_vertical(flex, FLEX_AXIS_MAIN) && !flex_line_lines_ask(flex))
            return false;
    }
    /* A grid area's height is its rows' (used_value_containing_block_height): a grid item's auto height
       stretches over it and a percentage resolves against it, so it is asked before either is read — except
       while those rows are being sized, where it is no basis and that entry answers without it. */
    if (vertical && uv_cb(el).box == UV_CB_GRID_AREA && !layout_job_grid_rows_sizing(uv_cb(el).element)) {
        CssPx w;

        if (!grid_item_area_extents_ask(uv_cb(el).element, el, &w, &h)) return false;
    }
    /* A block's auto height is its content's, and a grid item's automatic minimum reads the same content
       height (css-grid-1 §6.6's content size suggestion), so both ask it; a table box's is §17.5.3's, above. */
    if (vertical && uv_box_kind(el) != UV_BOX_INLINE && uv_box_kind(el) != UV_BOX_TABLE &&
        used_value_height_behaves_as_auto(el) && !block_flow_auto_height_ask(el, &h))
        return false;
    /* A non-replaced absolutely positioned box's block-axis lengths are §10.6.4's solve's values, whose operands
       include its static position. Asked whatever its `height` is, since a margin reads the same solve. */
    if (vertical && !replaced_element_of(el).replaced && uv_abs_positioned(el, uv_box_kind(el)))
        return used_value_abs_solve_ask(el, true);
    return true;
}

/* A stacked question (LAYOUT_Q_CONTENT_BOX), so an asker's body pushes it rather than asking its operands in
   its own C frame, and the content extent of a box is derived once per job and sizing context. */
static bool uv_content_question_ask(lxb_dom_element_t *el, bool vertical, LayoutAnswer *a)
{
    LayoutQuestion q = layout_question(LAYOUT_Q_CONTENT_BOX, el, NULL, vertical ? 2u : 1u);

    LAYOUT_QUESTION_REPEAT_CHECK(q,
        "A box's content extent asked for itself: a term of its own used size read the extent being derived. "
        "Fix it at the rule that re-enters, never by a limit.");
    return layout_job_ask(q, a);
}

void used_value_content_question_run(LayoutQuestion q, size_t at)
{
    LayoutAnswer a;
    ThreadWorkSpan tw;
    bool vertical = q.code == 2;

    DCHECKF(q.kind == LAYOUT_Q_CONTENT_BOX && q.element != NULL && (q.code == 1 || q.code == 2),
            "a content extent body was handed a question of kind %d with parameter %u", (int)q.kind, q.code);
    thread_work_begin(&tw);
    if (!uv_operands_ask(q.element, vertical) || !uv_edge_ask(q.element, vertical)) {
        thread_work_end(&tw, THREAD_WORK_LAYOUT_BOX, 0);
        layout_job_suspend(at);
        return;
    }
    memset(&a, 0, sizeof a);
    a.content = uv_content_size(q.element, vertical, uv_surround(q.element, vertical));
    thread_work_end(&tw, THREAD_WORK_LAYOUT_BOX, 1);
    layout_job_answer(at, &a);
}

bool used_value_padding_edge_ask(lxb_dom_element_t *el, bool vertical, CssPx *out)
{
    DCHECK(el != NULL && out != NULL, "a padding edge's extent was asked for with no element or no answer");
    if (!uv_operands_ask(el, vertical) || !uv_edge_ask(el, vertical)) return false;
    *out = used_value_padding_edge_px(el, vertical);
    return true;
}

bool used_value_content_ask(lxb_dom_element_t *el, bool vertical, CssPx *out)
{
    LayoutAnswer a;

    DCHECK(el != NULL && out != NULL, "a content extent was asked for with no element or no answer");
    if (!uv_content_question_ask(el, vertical, &a)) return false;
    *out = a.content;
    return true;
}

bool used_value_px_ask(lxb_dom_element_t *el, const char *name, CssPx *out)
{
    unsigned code;
    LayoutAnswer a;

    DCHECK(el != NULL && out != NULL, "a used value was asked for with no element or no answer");
    code = uv_px_code(name);
    if (code == 0) {
        *out = css_px(0.0);
        return true;
    }
    if (!uv_px_question_ask(el, code, &a)) return false;
    *out = a.px;
    return true;
}

/* The paddings `uv_surround(el, vertical)` reads, asked: none for a box §8.4 gives no padding or a table under
   §17.6.2's collapsing model. False ("not yet") when one was deferred. */
bool used_value_surround_ask(lxb_dom_element_t *el, bool vertical)
{
    UvEdgeModel model = uv_edge_model(el);
    LayoutAnswer a;

    if (model == UV_EDGES_INTERNAL_NONE || model == UV_EDGES_COLLAPSED_TABLE) return true;
    return uv_px_question_ask(el, UV_PX_PADDING + (vertical ? 1u : 4u), &a) &&
           uv_px_question_ask(el, UV_PX_PADDING + (vertical ? 3u : 2u), &a);
}

/* The used lengths `used_value_containing_block_width(el)` reads, asked: an ancestor's width and horizontal
   paddings where §10.1's second or fourth case names its content or padding edge, or §17.4's wrapper its table's
   border edge. Each of those is its own question, whose body asks the next containing block's, so the chain is
   one stacked question per ancestor. False ("not yet") when one was deferred. */
static bool uv_cb_width_ask(lxb_dom_element_t *el)
{
    UvCb cb;
    CssPx w;
    LayoutAnswer a;
    const TableUsedWidths *columns;

    if (uv_grid_item_container(el) != NULL || flow_placement_cb_width_peek(el, &w, NULL)) return true;
    cb = uv_cb(el);
    /* A cell's is its row's (`uv_table_row_used_width`), and an anonymous cell's content width, both §17.5.2's
       columns of their table. */
    if (cb.box == UV_CB_ANON_CELL)
        return table_widths_question_ask(table_box_kind_generates_table_box(uv_table_box_kind(cb.element))
                                             ? table_ref_of_element(cb.element)
                                             : table_box_table_of(cb.element),
                                         true, &columns);
    if ((cb.box == UV_CB_TABLE_WRAPPER || cb.box == UV_CB_ANON_TABLE_WRAPPER) &&
        uv_table_box_kind(el) == TABLE_BOX_CELL)
        return table_widths_question_ask(table_box_table_of(el), true, &columns);
    if (cb.box != UV_CB_PRINCIPAL && cb.box != UV_CB_POSITIONED_PADDING && cb.box != UV_CB_TABLE_WRAPPER)
        return true;
    return uv_px_question_ask(cb.element, UV_PX_WIDTH + 1u, &a) && used_value_surround_ask(cb.element, false);
}

/* The used lengths `uv_edge_px(el, vertical, …)` reads, asked: the box's used size and its surround on the axis,
   except a row group's block-axis edges, which are its §17.5 rule 2 extent. False ("not yet") when one was
   deferred. */
static bool uv_edge_ask(lxb_dom_element_t *el, bool vertical)
{
    LayoutAnswer a;

    if (vertical && uv_box_kind(el) == UV_BOX_TABLE && table_box_kind_is_row_group(uv_table_box_kind(el))) return true;
    return uv_px_question_ask(el, vertical ? UV_PX_HEIGHT + 1u : UV_PX_WIDTH + 1u, &a) &&
           used_value_surround_ask(el, vertical);
}

bool used_value_margins_ask(lxb_dom_element_t *el, bool vertical)
{
    LayoutAnswer a;

    return uv_px_question_ask(el, vertical ? 1u : 4u, &a) && uv_px_question_ask(el, vertical ? 3u : 2u, &a);
}

/* The used lengths `used_value_containing_block_height(el)` reads, asked: a positioned ancestor's padding box, or
   the content height of a containing block whose height does not behave as auto. A grid area's rows and an
   inline containing block's line boxes are asked by their own readers. False ("not yet") when one was
   deferred. */
static bool uv_cb_height_ask(lxb_dom_element_t *el)
{
    UvCb cb = uv_cb(el);
    LayoutAnswer a;
    UvRatio r;

    if (cb.box == UV_CB_POSITIONED_PADDING)
        return uv_content_question_ask(cb.element, true, &a) && used_value_surround_ask(cb.element, true);
    if (cb.box != UV_CB_PRINCIPAL) return true;
    /* A ratio-dependent height's basis is `uv_ratio_basis`'s, over the containing block's width and limits. */
    if (uv_ratio_dependent(cb.element, uv_box_kind(cb.element), true, &r))
        return uv_edge_ask(cb.element, false) && used_value_limits_ask(cb.element, true);
    if (used_value_height_behaves_as_auto(cb.element) && !uv_abs_height_from_insets(cb.element)) return true;
    return uv_content_question_ask(cb.element, true, &a);
}

bool used_value_limits_ask(lxb_dom_element_t *el, bool vertical)
{
    const char *lo = vertical ? "min-height" : "min-width", *hi = vertical ? "max-height" : "max-width";

    DCHECK(el != NULL, "a box's limits' operands were asked of no element");
    if (!used_value_surround_ask(el, vertical)) return false;
    if (!uv_len_has_pct(css_computed_length(el, lo)) && !uv_len_has_pct(css_computed_length(el, hi))) return true;
    return vertical ? uv_cb_height_ask(el) : uv_cb_width_ask(el);
}

bool used_value_insets_ask(lxb_dom_element_t *el, bool vertical, bool resolved)
{
    static const char *const SIDES[2][2] = { { "left", "right" }, { "top", "bottom" } };
    LayoutAnswer a;
    unsigned i;

    DCHECK(el != NULL, "an inset's operands were asked of no element");
    for (i = 0; i < 2; i++) {
        CssLength len = css_computed_length(el, SIDES[vertical ? 1 : 0][i]);

        if (len.kind != CSS_LENGTH_PERCENTAGE && len.kind != CSS_LENGTH_CALCULATED) continue;
        if (!(vertical ? uv_cb_height_ask(el) : uv_cb_width_ask(el))) return false;
        if (vertical && resolved && uv_cb(el).box == UV_CB_PRINCIPAL &&
            !uv_content_question_ask(uv_cb(el).element, true, &a))
            return false;
    }
    return true;
}

/* The columns a table box's or table-internal box's used width reads (`uv_pass_size`): §17.5.2's over its
   table, with the size a flex or grid container assigns, which a table item's width is. False ("not yet") when
   they were deferred. */
static bool uv_table_columns_ask(lxb_dom_element_t *el)
{
    const TableUsedWidths *columns;

    if (uv_box_kind(el) != UV_BOX_TABLE) return true;
    return table_widths_question_ask(table_box_kind_generates_table_box(uv_table_box_kind(el))
                                         ? table_ref_of_element(el)
                                         : table_box_table_of(el),
                                     true, &columns);
}

bool used_value_table_widths_operands_ask(TableRef table)
{
    LayoutAnswer a;

    if (table.element != NULL)
        return uv_operands_ask(table.element, false) && used_value_surround_ask(table.element, false) &&
               uv_cb_width_ask(table.element);
    if (!intrinsic_table_inline_sizes_ask(table)) return false;
    if (css_computed_display_is(table.container, CSS_KEYWORD_INLINE)) return uv_cb_width_ask(table.container);
    return uv_content_question_ask(table.container, false, &a);
}

/* The operands of LAYOUT_Q_USED_VALUE_PX's body for `code` on `el`, exactly what `uv_px_compute` reads: a size's
   are `uv_operands_ask`'s and its own surround's, and the containing block's width or percentage height (and
   for an absolutely positioned height its width too, which §10.6.4's percentage margins read); a
   percentage padding's or margin's the containing block's width; a horizontal margin stated over the used
   `width` (§10.3.3) also the width's; an absolutely positioned box's margins §10.3.7's or §10.6.4's solve; a
   flex item's `auto` margin its container's §9.5 and §9.6 placement. False ("not yet") when one was
   deferred. */
/* Whether `el`'s used height reads its containing block's: a percentage in `height`, `min-height` or
   `max-height` (§10.5, §10.7). */
static bool uv_size_reads_cb_height(lxb_dom_element_t *el)
{
    return uv_len_has_pct(css_computed_length(el, "height")) ||
           uv_len_has_pct(css_computed_length(el, "min-height")) ||
           uv_len_has_pct(css_computed_length(el, "max-height"));
}

static bool uv_px_operands_ask(lxb_dom_element_t *el, unsigned code)
{
    unsigned i = code - 1;
    bool vertical = uv_px_vertical(code);
    CssLength len;
    UvBox box;
    lxb_dom_element_t *flex;

    if (i >= UV_PX_WIDTH) {
        ReplacedElement rep = replaced_element_of(el);

        if (!vertical && rep.replaced && uv_replaced_width_reads_no_cb(el, &rep))
            return uv_operands_ask(el, false) && used_value_surround_ask(el, false);
        return uv_operands_ask(el, vertical) && used_value_surround_ask(el, vertical) &&
               (vertical ? (!uv_size_reads_cb_height(el) || uv_cb_height_ask(el)) &&
                               (!uv_abs_positioned(el, uv_box_kind(el)) || uv_cb_width_ask(el))
                         : uv_cb_width_ask(el) && uv_table_columns_ask(el));
    }
    if (!container_selector_extents_ask(el)) return false;
    len = css_computed_length(el, UV_PX_PROPERTIES[i]);
    if (uv_len_has_pct(len) && !uv_cb_width_ask(el)) return false;
    if (i >= UV_PX_PADDING) return true;
    box = uv_box_kind(el);
    if (box == UV_BOX_TABLE && uv_table_item_container(el) != NULL) box = UV_BOX_ITEM;
    /* §10.3.7's and §10.6.4's margins come out of the solve where neither offset is `auto`, and otherwise
       resolve against the containing block's width alone (`uv_abs_margins`). */
    if (uv_abs_positioned(el, box)) {
        if (uv_len_is_auto(css_computed_length(el, vertical ? "top" : "left")) ||
            uv_len_is_auto(css_computed_length(el, vertical ? "bottom" : "right")))
            return uv_cb_width_ask(el);
        return uv_operands_ask(el, vertical) && used_value_surround_ask(el, vertical) && uv_cb_width_ask(el);
    }
    if (!vertical && uv_margin_reads_width(box) &&
        !(uv_operands_ask(el, false) && used_value_surround_ask(el, false) && uv_cb_width_ask(el)))
        return false;
    if (!uv_len_is_auto(len)) return true;
    flex = uv_flex_item_container(el, box);
    return flex == NULL || flex_position_operands_ask(flex);
}

void used_value_px_question_run(LayoutQuestion q, size_t at)
{
    LayoutAnswer a;
    ThreadWorkSpan tw;

    DCHECKF(q.kind == LAYOUT_Q_USED_VALUE_PX && q.element != NULL && q.code >= 1 && q.code <= UV_PX_N,
            "a used length body was handed a question of kind %d with parameter %u", (int)q.kind, q.code);
    thread_work_begin(&tw);
    if (!uv_px_operands_ask(q.element, q.code)) {
        thread_work_end(&tw, THREAD_WORK_LAYOUT_BOX, 0);
        layout_job_suspend(at);
        return;
    }
    memset(&a, 0, sizeof a);
    a.px = uv_px_compute(q.element, q.code);
    thread_work_end(&tw, THREAD_WORK_LAYOUT_BOX, 1);
    layout_job_answer(at, &a);
}

bool used_value_offset_operands_ask(lxb_dom_element_t *el, bool vertical)
{
    UvCb cb = uv_cb(el);
    UvBox box = uv_box_kind(el);
    LayoutAnswer a;
    unsigned side;

    DCHECK(el != NULL, "a used offset's operands were asked for with no element");
    if (!uv_operands_ask(el, vertical) || !uv_edge_ask(el, vertical)) return false;
    /* The two margins on the axis, except a flex item's `auto` one: that is its container's §9.5 or §9.6
       placement (`flex_position_item_margin`), whose operands are these. */
    if (box == UV_BOX_TABLE && uv_table_item_container(el) != NULL) box = UV_BOX_ITEM;
    for (side = vertical ? 0u : 1u; side < 4u; side += 2u) {
        if (uv_flex_item_container(el, box) != NULL &&
            css_computed_length_is(el, UV_PX_PROPERTIES[side], CSS_KEYWORD_AUTO))
            continue;
        if (!uv_px_question_ask(el, side + 1u, &a)) return false;
    }
    return cb.element == NULL || uv_operands_ask(cb.element, vertical);
}

bool used_value_border_edge_ask(lxb_dom_element_t *el, bool vertical, CssPx *out)
{
    DCHECK(el != NULL && out != NULL, "a border edge's extent was asked for with no element or no answer");
    if (!uv_operands_ask(el, vertical) || !uv_edge_ask(el, vertical)) return false;
    *out = used_value_border_edge_px(el, vertical);
    return true;
}

bool used_value_table_border_box_ask(TableRef table, bool vertical, CssPx *out)
{
    CssPx content = css_px(0.0), edges = css_px(0.0);

    DCHECK(out != NULL, "a table box's extent was asked for with nowhere to put it");
    if (table.element != NULL) return used_value_border_edge_ask(table.element, vertical, out);
    if (!intrinsic_table_inline_sizes_ask(table)) return false;
    /* An anonymous table's available width is its block container's content width (table_width.c). */
    if (!css_computed_display_is(table.container, CSS_KEYWORD_INLINE)) {
        LayoutAnswer a;

        if (!uv_content_question_ask(table.container, false, &a)) return false;
    }
    if (vertical) {
        const TableUsedHeights *heights;

        if (!table_heights_question_ask(table, true, &heights)) return false;
        content = heights->content;
    } else {
        const TableUsedWidths *widths;

        if (!table_widths_question_ask(table, true, &widths)) return false;
        content = widths->content;
    }
    if (table_border_collapse_selected(table)) {
        TableCollapsedEdges e = table_collapsed_table_edges(table);

        edges = vertical ? css_px_add(e.top, e.bottom) : css_px_add(e.left, e.right);
    }
    *out = css_px_add(content, edges);
    return true;
}

bool used_value_margin_edge_ask(lxb_dom_element_t *el, bool vertical, CssPx *out)
{
    DCHECK(el != NULL && out != NULL, "a margin edge's extent was asked for with no element or no answer");
    if (!uv_operands_ask(el, vertical) || !uv_edge_ask(el, vertical) || !used_value_margins_ask(el, vertical))
        return false;
    *out = used_value_margin_edge_px(el, vertical);
    return true;
}

/* CSS 2.1 §10.3.7's and §10.6.4's USED `left` or `top`, out of the same solve that answers this box's size
   and its margins — see `uv_abs_solve`. The SIZE it is solved against is the one §10.4/§10.7's final pass ran
   with, which is what `uv_sized` reports and why this entry does not read the property. */
CssPx used_value_abs_offset_px(lxb_dom_element_t *el, bool vertical)
{
    UvBox box;
    char nbuf[160];

    DCHECK(el != NULL, "§10.3.7's used offset was asked for with no element");
    box = uv_box_kind(el);
    DCHECKF(uv_abs_positioned(el, box),
           "%s: CSS 2.1 §10.3.7 and §10.6.4 are the only sections that SOLVE an offset, and they are stated "
           "over an absolutely positioned box. A relatively positioned box's `left` is CSS 2.1 §9.4.3's PAIR "
           "and a statically positioned one's does not apply at all — core/css/css_computed_value.c's CSSOM "
           "§9 inset arm is where both of those are decided",
           box_subject(el, nbuf, sizeof nbuf));
    return uv_abs_solve(el, uv_sized(el, box, vertical).len, vertical).before;
}

/* THE SAME SOLVE READ AT ITS OTHER END — see used_value.h. */
CssPx used_value_abs_offset_trailing_px(lxb_dom_element_t *el, bool vertical)
{
    UvBox box;
    char nbuf[160];

    DCHECK(el != NULL, "§10.3.7's used trailing offset was asked for with no element");
    box = uv_box_kind(el);
    DCHECKF(uv_abs_positioned(el, box),
           "%s: CSS 2.1 §10.3.7 and §10.6.4 are the only sections that SOLVE an offset, and they are stated "
           "over an absolutely positioned box. A relatively positioned box's `right` is CSS 2.1 §9.4.3's PAIR "
           "and a statically positioned one's does not apply at all — core/css/css_computed_value.c's CSSOM "
           "§9 inset arm is where both of those are decided",
           box_subject(el, nbuf, sizeof nbuf));
    return uv_abs_solve(el, uv_sized(el, box, vertical).len, vertical).after;
}

/* ONE DECLARED INSET AGAINST ITS AXIS'S BASIS — see used_value.h for the contract and for why a sticky
   percentage is not this entry's to answer. THIS BANNER USED TO BE §9.4.3's PAIR ARGUMENT, which describes
   `used_value_rel_offset_px` below and not this function; it is kept where it belongs, in used_value.h, and
   the two paragraphs that are about THIS derivation are the two below. A note binds to its neighbour by
   ADJACENCY and by nothing else, so a note describing the function after next reads as authoritative about
   the one it sits over.
   THE BASIS DIFFERS BY AXIS AND NOT BY MEMBER, which is what the `vertical` parameter is and why there is no
   `trailing` one: css-position-3 §3.1's `<percentage>` arm gives `left` and `right` the containing block's
   WIDTH and `top` and `bottom` its HEIGHT, and says nothing anywhere about which end of an axis a member is.
   AN INSET IS NOT A SIZE, so nothing here floors at zero: §3.1's `<length>` and `<percentage>` entries both
   end "Negative values are allowed", and a `css_px_max` copied from the limit resolver above would silently
   delete every leftward and upward shift on the web. */
/* css-position-3 §3.1's sticky `<percentage>`: "relative to the relevant scrollport's size", css-position-3 §3.4
   "Sticky positioning"'s "nearest scroll container with a matching scrollable axis". css-overflow-3 §2.3
   "Scrolling Overflow" puts the scrollport at the padding box; Chrome 155.0.8059.84 uses the CONTENT box
   (`top: 50%` under `height: 100px; padding: 10px` reads 50px), and the initial containing block when no
   ancestor scrolls that axis. */
static CssPx uv_sticky_inset_px(lxb_dom_element_t *el, CssLength len, bool vertical)
{
    lxb_dom_element_t *sc = scroll_container_nearest_for_axis(el, vertical);

    return css_length_resolve_pct(len, sc == NULL ? used_value_initial_containing_block_px(el, vertical)
                                                  : used_value_content_px(sc, vertical));
}

CssPx used_value_inset_length_px(lxb_dom_element_t *el, CssLength len, bool vertical)
{
    CssPx basis;
    char  nbuf[160];

    if (len.kind == CSS_LENGTH_ABSOLUTE) return len.px;
    if (len.kind != CSS_LENGTH_PERCENTAGE && len.kind != CSS_LENGTH_CALCULATED) {
        DFAILF("%s: CSS 2.2 §9.3.2 \"Box offsets: 'top', 'right', 'bottom', 'left'\" gives all four insets "
              "the value line `<length> | <percentage> | auto | inherit`, and `auto` is decided by the caller "
              "below before any basis is asked for — so a KEYWORD reaching this resolver is a fifth value "
              "that grammar does not admit",
              box_subject(el, nbuf, sizeof nbuf));
        return css_px(0.0);
    }
    if (css_computed_keyword_is(el, "position", CSS_KEYWORD_STICKY)) return uv_sticky_inset_px(el, len, vertical);
    /* §9.3.2's `Percentages:` line, which differs by AXIS and not by member: `left` and `right` "refer to
       width of containing block", `top` and `bottom` "refer to height of containing block". */
    if (!vertical) return css_length_resolve_pct(len, used_value_containing_block_width(el));
    if (!used_value_containing_block_height(el, &basis))
        DFAILF("%s: a percentage `top`/`bottom` was resolved against a containing block whose height is "
               "indefinite, where `used_value_inset_behaves_as_auto` answers that the inset behaves as auto. The "
               "caller resolved it without asking", box_subject(el, nbuf, sizeof nbuf));
    return css_length_resolve_pct(len, basis);
}

/* css-position-3 §3.1's `<percentage>` arm states no case for an indefinite basis. The behaviour is WPT's:
   css/css-position/position-relative-015.html asserts that a relatively positioned box's `top: 50%` leaves it
   unshifted under an auto-height containing block, an unresolvable percentage height, a `fit-content`,
   `min-content` or `max-content` height and an unresolvable `calc()`, and shifts it under every definite one (a
   length, a resolvable percentage, a stretched grid item, an abspos box with both insets), and
   position-relative-016.html the same over out-of-flow containing blocks. That is the inset behaving as `auto`
   where css-sizing-3 §5.1 "Percentage Sizing" would make a percentage size behave as auto, which is
   `used_value_containing_block_height`'s question. A math function is answered with it whatever it holds, as
   the `calc()` case asserts.
   NAMED RESIDUAL. Not covered: the rule cites tests, not a sentence of css-position-3. Next: the sentence, once
   css-position-3 states an indefinite-basis arm for `<percentage>`, cited here in place of the tests. How its
   absence shows: a later css-position-3 text resolving such an inset against something other than auto. */
bool used_value_inset_behaves_as_auto(lxb_dom_element_t *el, CssLength len, bool vertical)
{
    CssPx unused;

    DCHECK(el != NULL, "an inset's auto question was asked of no element");
    if (uv_len_is_auto(len)) return true;
    if (!vertical || (len.kind != CSS_LENGTH_PERCENTAGE && len.kind != CSS_LENGTH_CALCULATED)) return false;
    /* The tests are over relatively positioned boxes; an absolutely positioned box's containing block always
       has a height, and a sticky box's percentage is the scrollport's, not the containing block's. */
    if (!css_computed_keyword_is(el, "position", CSS_KEYWORD_RELATIVE)) return false;
    return !used_value_containing_block_height(el, &unused);
}

/* CSS 2.2 §9.4.3's used translation — see used_value.h. */
static CssPx uv_inset_resolved_px(lxb_dom_element_t *el, CssLength len, bool vertical);

/* One member of the pair, resolved for layout or for the resolved value (`laid_out`). */
static CssPx uv_rel_member(lxb_dom_element_t *el, CssLength len, bool vertical, bool laid_out)
{
    return laid_out ? uv_inset_resolved_px(el, len, vertical) : used_value_inset_length_px(el, len, vertical);
}

/* §9.4.3's pair over `el`'s two members on one axis. With `laid_out`, a block-axis percentage over an indefinite
   containing-block height is resolved against that block's laid-out height rather than behaving as auto: the
   reading CSSOM's resolved value takes (`used_value_rel_offset_resolved_px`). */
static CssPx uv_rel_pair(lxb_dom_element_t *el, bool vertical, bool laid_out)
{
    static const char *const LEADING[2]  = { "left",  "top"    };
    static const char *const TRAILING[2] = { "right", "bottom" };
    CssLength lead, trail;
    bool      lead_auto, trail_auto;
    char      nbuf[160];

    DCHECK(el != NULL, "CSS 2.2 §9.4.3's used offset was asked for with no element");
    DCHECKF(css_computed_keyword_is(el, "position", CSS_KEYWORD_RELATIVE),
           "%s: CSS 2.2 §9.4.3 \"Relative positioning\" is stated over a box that \"has been laid out "
           "according to the normal flow or floated\" and is then \"shifted relative to this position\", and "
           "this box is not relatively positioned. §9.3.1's positioning scheme decides WHICH section places a "
           "box before any offset is resolved — an absolutely positioned one is `used_value_abs_offset_px`'s "
           "§10.3.7 solve and a statically positioned one has no offset at all, §9.3.2's `Applies to:` line "
           "being \"positioned elements\". A caller that reached here without asking has turned this entry "
           "into a second answer to a question §9.3.1 already decides",
           box_subject(el, nbuf, sizeof nbuf));

    /* THE LENGTH IS READ ONCE AND ASKED TWICE. `css_computed_length_is` is the entry for a caller that does
       NOT already hold the value; holding it, this is core/layout's own idiom for the same test and spends
       one cascade walk per member instead of two. */
    lead  = css_computed_length(el, LEADING[vertical ? 1 : 0]);
    trail = css_computed_length(el, TRAILING[vertical ? 1 : 0]);
    lead_auto  = laid_out ? uv_len_is_auto(lead) : used_value_inset_behaves_as_auto(el, lead, vertical);
    trail_auto = laid_out ? uv_len_is_auto(trail) : used_value_inset_behaves_as_auto(el, trail, vertical);

    /* "If both 'left' and 'right' are 'auto' (their initial values), the used values are '0' (i.e., the boxes
       stay in their original position)." — and its vertical twin, "If both are 'auto', their used values are
       both '0'." */
    if (lead_auto && trail_auto) return css_px(0.0);
    /* "If 'left' is 'auto', its used value is minus the value of 'right' (i.e., the boxes move to the left by
       the value of 'right')." — vertically, "If one of them is 'auto', it becomes the negative of the
       other." */
    if (lead_auto) return css_px_sub(css_px(0.0), uv_rel_member(el, trail, vertical, laid_out));
    /* "If 'right' is specified as 'auto', its used value is minus the value of 'left'" — which is a statement
       about the TRAILING member, so the leading one this entry answers is that value unchanged. */
    if (trail_auto) return uv_rel_member(el, lead, vertical, laid_out);
    /* OVER-CONSTRAINED: "If neither 'left' nor 'right' is 'auto', the position is over-constrained, and one of
       them has to be ignored." The horizontal arm reads the CONTAINING BLOCK's `direction` and the vertical
       arm has no such sentence — see the note above `used_value_inset_length_px`. */
    if (used_value_containing_block_ends_at_leading(el, vertical))
        return css_px_sub(css_px(0.0), uv_rel_member(el, trail, vertical, laid_out));
    return uv_rel_member(el, lead, vertical, laid_out);
}

CssPx used_value_rel_offset_px(lxb_dom_element_t *el, bool vertical)
{
    return uv_rel_pair(el, vertical, false);
}

CssPx used_value_rel_offset_resolved_px(lxb_dom_element_t *el, bool vertical)
{
    return uv_rel_pair(el, vertical, true);
}

/* A declared inset against the containing block's laid-out size: `used_value_inset_length_px` where the basis is
   definite, and otherwise a block-axis percentage against the containing block's laid-out content height. */
static CssPx uv_inset_resolved_px(lxb_dom_element_t *el, CssLength len, bool vertical)
{
    UvCb cb;
    char nbuf[160];

    if (!used_value_inset_behaves_as_auto(el, len, vertical) || uv_len_is_auto(len))
        return used_value_inset_length_px(el, len, vertical);
    cb = uv_cb(el);
    if (cb.box != UV_CB_PRINCIPAL) {
        DFAILF("%s: a percentage `top`/`bottom` was asked for its resolved value over a containing block (§10.1 "
               "tag %d) that is not a box's content edge: a grid area while its rows are sized, or a table "
               "wrapper. BUILD the laid-out height of that box", box_subject(el, nbuf, sizeof nbuf), (int)cb.box);
        return css_px(0.0);
    }
    return css_length_resolve_pct(len, uv_content_size(cb.element, true, uv_surround(cb.element, true)));
}

CssPx used_value_inset_resolved_px(lxb_dom_element_t *el, CssLength len, bool vertical)
{
    DCHECK(el != NULL, "an inset's resolved value was asked of no element");
    return uv_inset_resolved_px(el, len, vertical);
}


bool used_value_content_max_px(lxb_dom_element_t *el, bool vertical, CssPx *out)
{
    UvLimits lim;

    DCHECK(el != NULL && out != NULL, "a used maximum size was asked with no element or no out");
    lim = uv_limits(el, uv_box_kind(el), vertical, UV_CYCLIC_NONE);
    uv_limits_to_content(el, &lim, vertical);
    if (lim.has_max) *out = lim.max;
    return lim.has_max;
}

/* css-flexbox-1 §9.4 "Cross Size Determination"' step 7 for a replaced `row` flex item whose height behaves as
   `auto`: "performing layout as if it were an in-flow block-level box with the used main size", so its width is
   the main size §9.7 fixed and not `auto`, and CSS 2.1 §10.6.2 "Inline replaced elements, block-level replaced
   elements in normal flow, 'inline-block' replaced elements in normal flow and floating replaced elements"
   takes its arms past the first: "if 'height' has a computed value of 'auto', and the element has an intrinsic
   ratio then the used value of 'height' is: (used width) / (intrinsic ratio)", else the intrinsic height, else
   the default. "Treating auto as fit-content" is that automatic size (css-sizing-3 §3.2: for a block size it
   "is equivalent to its automatic size"). §10.7's limits then apply on their own axis; §10.4's table does not,
   since the width is not `auto`. A content-box extent, as the entry answers. */
static CssPx uv_flex_replaced_hypothetical_cross(lxb_dom_element_t *el, const ReplacedElement *rep)
{
    CssPx w = uv_content_size(el, false, uv_surround(el, false)), h;
    UvLimits lim = uv_limits(el, UV_BOX_BLOCK_FLOW, true, UV_CYCLIC_NONE);

    if (rep->has_ratio) h = css_px_scale(w, 1.0 / rep->ratio);
    else if (rep->has_height) h = rep->height;
    else h = used_value_default_replaced_size(true);
    uv_limits_to_content(el, &lim, true);
    if (lim.has_max) h = css_px_min(h, lim.max);
    h = css_px_max(h, lim.min);
    DCHECK(h.px >= 0.0, "css-flexbox-1 §9.4 step 7's replaced height came out negative from non-negative operands");
    return h;
}

/* css-flexbox-1 §9.4 "Cross Size Determination"' STEP 7's "as if it were an in-flow block-level box". See
   used_value.h for why this is an entry rather than two lines at its caller and for what `min-height: auto`
   answers through it. */
CssPx used_value_block_level_content_px(lxb_dom_element_t *el, bool vertical)
{
    UvBox box;
    CssPx used;
    char nbuf[160];

    DCHECK(el != NULL, "css-flexbox-1 §9.4 \"Cross Size Determination\"' step 7's layout of a box as an "
                       "in-flow block-level one was asked for with no element");
    box = uv_box_kind(el);
    /* A table item is laid out as its own module states (css-flexbox-1 §4 "Flex Items": the table box sized
       as the item), never by §10.6's stack: css-tables-3 §3.10.1 "Computing the table height"'s rows, with a
       declared height as their minimum, and §3.9.1 "Computing the table width"'s columns. */
    if (table_wrapper_generates(css_computed_display(el))) {
        DCHECKF(uv_table_item_container(el) != NULL,
                "%s: step 7's layout of an item was asked of a table no flex or grid container holds",
                box_subject(el, nbuf, sizeof nbuf));
        return used_value_table_unassigned_px(el, vertical);
    }
    /* THE PRECONDITION IS WHAT MAKES THE RECLASSIFICATION HONEST rather than a way past a crash. This entry
       exists because §9.4's step 7 says to lay a box out as something it is NOT, and the only box that step
       is stated over is a FLEX ITEM — so a box whose real kind is already §10.3.3's has nothing to be read
       "as if", and asking here for one would be a caller that could have called `used_value_px` and did not.
       Every OTHER kind is a route this entry would silently take away from its own section. */
    DCHECK(box == UV_BOX_ITEM,
           "css-flexbox-1 §9.4 \"Cross Size Determination\"' step 7's \"as if it were an in-flow block-level "
           "box\" was asked of a box that is not a FLEX OR GRID ITEM. That step is stated over the items of a "
           "flex container and over nothing else, so for any other box this entry would be running §10.6's "
           "rules in place of the section `uv_box_kind` classified it into — `used_value_px` is the entry "
           "that asks a box its own question");
    /* §10.6.2 and CSS 2.1 §17.5.3 Table height algorithms are the two sections a BLOCK-LEVEL reading would
       take the box away from, and they are refused rather than approximated for css-flexbox-1 §9.4's own
       reason: step 8 takes the LARGEST outer hypothetical cross size on the line, so one item measured by the
       wrong algorithm is the line's cross size and therefore the container's. */
    /* A replaced item with a declared size on the asked axis takes the arm every other box takes, since "a
       declared length is the used value for a replaced element and a non-replaced one alike". With that size
       behaving as `auto`, a `row` flex item's height is §10.6.2 over its used main size
       (`uv_flex_replaced_hypothetical_cross`). */
    if (replaced_element_of(el).replaced &&
        (vertical ? used_value_height_behaves_as_auto(el)
                  : uv_len_is_auto(css_computed_length(el, "width")))) {
        lxb_dom_element_t *container = uv_flex_item_container(el, box);
        ReplacedElement rep = replaced_element_of(el);

        if (vertical && container != NULL && !flex_container_axis_is_vertical(container, FLEX_AXIS_MAIN))
            return uv_flex_replaced_hypothetical_cross(el, &rep);
        DFAILF("%s: a REPLACED grid item, or a `column` flex item, with no declared size on the axis asked for. "
               "css-flexbox-1 §9.4 step 7 lays it out \"as if it were an in-flow block-level box with the used "
               "main size\"; BUILD CSS 2.1 §10.6.2 or §10.3.2 over the size its container's algorithm fixes on "
               "the other axis, as `uv_flex_replaced_hypothetical_cross` does for a `row` flex item",
               box_subject(el, nbuf, sizeof nbuf));
    }
    used = uv_sized(el, UV_BOX_BLOCK_FLOW, vertical).used;
    /* css-sizing-3 §3.3 "Box Edges for Sizing: the box-sizing property"' conversion, spelled here rather than
       taken from `uv_content_size` because that helper re-enters `used_value_px`, which would re-derive the
       box kind this entry has deliberately overridden and crash on the flex item it was handed. */
    if (!uv_is_border_box(el)) return used;
    return css_px_max(css_px_sub(used, uv_surround_total(uv_surround(el, vertical))), css_px(0.0));
}

/* CSS 2.1 §8's BOX MODEL — "the padding edge surrounds the box padding", and the padding box is the content box
   plus the padding on each side — over css-sizing-3 §3.3, which is the only thing that varies: WHICH BOX the used
   size is the size of. That is why the paddings are added ONCE below, to the content box `uv_content_size`
   derives, rather than in two arms that would each have to remember the other's convention.
   THE ASSERT IS THE WHOLE MECHANISM AND IT IS TWO-SIDED. css-sizing-3 §3.3 floors the content box at zero as
   a step of this very conversion — "the content box width and height are calculated by subtracting the border
   and padding in the corresponding axis from the specified <length-percentage>, and flooring the result at
   zero (as the inner size of a box cannot be negative)" — and `uv_border_box_size`
   IMPLEMENTS that floor, by returning the LARGER of the declared length and the four-term surround rather than
   the declared length alone. So under `border-box` the used size is a number that same sum already dominates,
   and subtracting the sum back out cannot go below zero: the floored case cancels to exactly zero because it is
   the identical `uv_surround_total` result going back, and the other case is a subtraction the `>` that chose
   it already decided the sign of. A negative content box here is therefore not a strange page and not a
   rounding artifact — it is the two derivations having stopped describing the same box: a used size that did
   not come through §3.3's floor, or a surround computed from different terms than the one that produced it.
   THE SECTION USED TO READ §5 AT BOTH LINES, and §5 is "Intrinsic Size Determination" — it states no floor
   at all, so the number this assert rests on was attributed to a section that does not produce it. This is
   the one site of the eight whose SECTION differed from its siblings', and it was the wrong one on both
   axes; §3.3 is right HERE, uniquely among the eight, because this conversion is the computation §3.3's
   floor is a step of.
   Under `content-box` the same assert says something simpler and just as necessary — CSS 2.1 §10.2's `width`
   is a non-negative <length>, so a negative used size is a derivation that lost an operand.
   AND THE TWO EDGES ARE ONE DERIVATION, which is why §8.1's border edge is a `with_border` here and not a
   second function that adds the border widths to what this one returned. §8.1 states the box model as one
   nesting — content, then padding, then border — so the border edge is the padding edge plus the same two
   border widths `uv_surround` already computed for it, and reading them a second time from a second surround
   is the one way the two edges could come to describe different boxes. */
static CssPx uv_edge_px(lxb_dom_element_t *el, bool vertical, bool with_border)
{
    UvSurround s;
    CssPx content;

    s = uv_surround(el, vertical);
    /* A row group's block-axis edges are its rule 2 extent: it has no used height to start from, and CSS 2.1
       §8.4 and §17.6.1 give it no padding or border, so its content, padding and border edges coincide. */
    if (vertical && uv_box_kind(el) == UV_BOX_TABLE && table_box_kind_is_row_group(uv_table_box_kind(el))) {
        DCHECK(s.padding.px == 0.0 && s.border.px == 0.0,
               "a row group box reports block-axis padding or border — uv_edge_model gives the internal table "
               "boxes none, and §17.5 rule 2's extent is then all three of its edges");
        return uv_table_row_group_extent(el);
    }
    content = uv_content_size(el, vertical, s);
    DCHECK(content.px >= 0.0,
           "the CONTENT box derived from a used size is NEGATIVE. Under `box-sizing: border-box` css-sizing-3 §3.3 "
           "floors it at zero and this component's border-box arm implements that floor by taking the larger of "
           "the declared length and the four-term surround, so subtracting that same sum back out cannot reach "
           "a negative — a negative one means the used size and this surround were computed from "
           "different terms and no longer describe the same box. Under `content-box` the used size IS the "
           "content box, and CSS 2.1 §10.2's `width` is a non-negative <length>, so a negative one is a "
           "derivation that lost an operand");
    return css_px_add(content, with_border ? uv_surround_total(s) : s.padding);
}

CssPx used_value_padding_edge_px(lxb_dom_element_t *el, bool vertical)
{
    DCHECK(el != NULL, "a padding edge's extent was asked for with no element");
    return uv_edge_px(el, vertical, false);
}

CssPx used_value_border_edge_px(lxb_dom_element_t *el, bool vertical)
{
    DCHECK(el != NULL, "a border edge's extent was asked for with no element");
    return uv_edge_px(el, vertical, true);
}

CssPx used_value_leading_border_px(lxb_dom_element_t *el, bool vertical)
{
    DCHECK(el != NULL, "CSS 2.1 §8.1's leading border width was asked for with no element");
    return uv_leading_side(el, vertical).border;
}

/* CSS 2.1 §8.5 "Border properties"' FOUR USED WIDTHS AT ONCE, in the top/right/bottom/left order §8.5.1's
   `border-width` shorthand is defined over ("If there are four values, they apply to the top, right, bottom,
   and left, respectively") and `UvSide`'s index already carries.
   IT IS ONE ENTRY FOR FOUR SIDES RATHER THAN FOUR ASKS OF THE ENTRY ABOVE, which is `uv_collapsed_edges`'
   own cost argument read one level out: CSS 2.1 §17.6.2 The collapsing border model's widths are answered by
   GATHERING THE TABLE'S BOXES AND BUILDING ITS GRID per ask, so four separate asks would build one table's
   grid four times for one box. The model and the collapsed edges are therefore derived once here and the four
   sides read off them, which is also what makes the four ANSWERS one derivation: a caller assembling four
   independent asks could be handed widths from two different builds of one grid.
   ITS CALLER IS core/paint/box_paint.c's CSS 2.1 §E.2 "Painting order" BORDER MARK, which needs all four and
   needs them together — the corner between two sides belongs to neither of them alone, so a painter holding
   one side's width cannot place that side's own edge. */
void used_value_border_widths_px(lxb_dom_element_t *el, CssPx out[4])
{
    TableCollapsedEdges collapsed = { { 0.0, CSS_ENV_NONE, NULL }, { 0.0, CSS_ENV_NONE, NULL },
                                      { 0.0, CSS_ENV_NONE, NULL }, { 0.0, CSS_ENV_NONE, NULL } };
    UvEdgeModel model;
    int side;

    DCHECK(el != NULL, "CSS 2.1 §8.5's four used border widths were asked for with no element");
    DCHECK(out != NULL, "CSS 2.1 §8.5's four used border widths were derived with nowhere to put them");
    model = uv_edge_model(el);
    if (uv_edge_model_is_collapsed(model)) collapsed = uv_collapsed_edges(el, model);
    for (side = 0; side < 4; side++) out[side] = uv_side(el, model, &collapsed, side).border;
}

void used_value_border_radii_px(lxb_dom_element_t *el, CssPx width, CssPx height, CssPx out[4][2])
{
    /* §4.5's sides as the corners they join, top, right, bottom, left, and which radius of each runs along it. */
    static const int SIDE[4][2] = { { 0, 1 }, { 1, 2 }, { 2, 3 }, { 3, 0 } };
    CssLength r[2];
    double f = 1.0;
    int c, i;

    DCHECK(el != NULL && out != NULL, "§4's used border radii were asked with no element or nowhere to put them");
    DCHECKF(width.px >= 0.0 && height.px >= 0.0, "§4's used border radii were asked of a %g x %g border box",
            width.px, height.px);
    for (c = 0; c < 4; c++) {
        if (uv_edge_model_is_collapsed(uv_edge_model(el))) {
            r[0] = r[1] = (CssLength){ .kind = CSS_LENGTH_ABSOLUTE, .px = css_px(0.0) };
        } else {
            css_computed_border_radius(el, c, r);
        }
        out[c][0] = css_px_max(r[0].kind == CSS_LENGTH_ABSOLUTE ? r[0].px : css_length_resolve_pct(r[0], width),
                               css_px(0.0));
        out[c][1] = css_px_max(r[1].kind == CSS_LENGTH_ABSOLUTE ? r[1].px : css_length_resolve_pct(r[1], height),
                               css_px(0.0));
        /* §4.1: "If either length is zero, the corner is square, not rounded." */
        if (out[c][0].px == 0.0 || out[c][1].px == 0.0) out[c][0] = out[c][1] = css_px(0.0);
    }
    /* §4.5: "Let f = min(Li/Si), where i ∈ {top, right, bottom, left}, Si is the sum of the two corresponding
       radii of the corners on side i, and Ltop = Lbottom = the width of the box, and Lleft = Lright = the height
       of the box. If f < 1, then all corner radii are reduced by multiplying them by f." */
    for (i = 0; i < 4; i++) {
        int axis = (i == 0 || i == 2) ? 0 : 1;
        double l = axis == 0 ? width.px : height.px;
        double sum = out[SIDE[i][0]][axis].px + out[SIDE[i][1]][axis].px;

        if (sum > 0.0 && l / sum < f) f = l / sum;
    }
    if (f < 1.0)
        for (c = 0; c < 4; c++) {
            out[c][0] = css_px_scale(out[c][0], f);
            out[c][1] = css_px_scale(out[c][1], f);
        }
}

CssPx used_value_leading_edge_px(lxb_dom_element_t *el, bool vertical)
{
    UvSide s;

    DCHECK(el != NULL, "CSS 2.1 §8.1's leading border and padding were asked for with no element");
    s = uv_leading_side(el, vertical);
    return css_px_add(s.border, s.padding);
}

/* CSS 2 §8.1's OUTERMOST NESTING, stated over the border edge above rather than over a third surround — "the
   margin edge surrounds the box margin", and the two margins on the axis are the only terms between the two
   boxes. It is written here and not at the caller for `uv_edge_px`'s reason one level out: `used_value_px`'s
   answer for a margin is CSS 2.1 §10.3's, whose `auto` rule differs by BOX TYPE (§10.3.1, §10.3.5 and §10.3.9
   each make a horizontal `auto` margin 0 while §10.3.3 may give it the slack), so a caller adding "the
   margins" would be choosing a section it has no reason to know it was choosing.
   NO FLOOR AND NO ASSERT ON THE SIGN, which is CSS 2.2 §8.3's own "negative values for margin properties are
   allowed" — see used_value.h. The border edge inside it IS asserted non-negative, by `uv_edge_px`. */
CssPx used_value_margin_edge_px(lxb_dom_element_t *el, bool vertical)
{
    CssPx border;

    DCHECK(el != NULL, "a margin edge's extent was asked for with no element");
    border = uv_edge_px(el, vertical, true);
    border = css_px_add(border, used_value_px(el, vertical ? "margin-top" : "margin-left"));
    return css_px_add(border, used_value_px(el, vertical ? "margin-bottom" : "margin-right"));
}

/* §10.4/§10.7's CLAMP RUNS HERE TOO, and it is the one place it runs over a tentative value the caller
   computed rather than one `uv_pass_size` produced. That is not a second implementation of the algorithm: the
   extent handed in IS §10.6.3's answer, which is step 1's "tentative used height", and steps 2 and 3 substitute
   a LENGTH — whose pass is the declared arm and therefore needs no walk and cannot re-enter the caller. So the
   substitution is written as the same `css_px_min`/`css_px_max` the outer algorithm uses, for the same reason:
   the clamped extent stays a joint function of both operands' environment facts.
   IT MUST RUN, because the caller stacks this box inside its parent's own §10.6.3 walk — a child with
   `min-height: 400px` that reported its content height unclamped would make its parent's height wrong as well
   as its own, and nothing downstream would say so. */
CssPx used_value_border_edge_from_content_px(lxb_dom_element_t *el, CssPx content, bool vertical)
{
    UvSurround s;
    UvLimits lim;
    UvBox box;
    CssPx used;

    DCHECK(el != NULL, "a border edge was asked for from a content extent with no element");
    DCHECK(content.px >= 0.0,
           "CSS 2.1 §8.1's border edge was derived from a NEGATIVE content extent. The caller is §10.6.3's "
           "walk, whose answer is a running sum of used heights and collapsed margins — and a collapsed margin "
           "is a maximum of positives minus a maximum of negatives, so a negative total is a run whose "
           "operands were not the box's own margins");
    s = uv_surround(el, vertical);
    box = uv_box_kind(el);
    /* A `table-cell` is a BLOCK CONTAINER (core/layout/block_flow.h's own list), so the walk can hand one to
       this entry — and CSS 2.1 §17.5.3 owns its height, not §10.6.3. It crashes with §17.5's message here
       rather than through `uv_limits`' assert, which is about the two classifications agreeing and would say
       the wrong thing about a real page. A `table-caption` is a block container too and is NOT one of these:
       `uv_box_kind` classifies it as block-level in normal flow, so it arrives with `box` already answering
       §10.6.3 and this conversion is the right one for it. A table box's content extent is css-tables-3
       §3.10.1's rows, whose declared height is already folded in as their minimum, so its border box is that
       extent and its own border and padding, with no §10.7 pass. */
    if (box == UV_BOX_TABLE && table_wrapper_generates(css_computed_display(el)))
        return css_px_add(content, uv_surround_total(s));
    if (box == UV_BOX_TABLE)
        DFAIL("a TABLE-INTERNAL box reached §8.1's border edge through §10.6.3's walk, and the content extent "
              "handed in is NOT this box's height. CSS 2.1 §17.5.3 Table height algorithms is BUILT "
              "(core/layout/table_height.h) and it is precisely what makes this a crash rather than an "
              "arithmetic: a CELL's used box height is the ROW's, not the cell's own content — \"Cell boxes "
              "that are smaller than the height of the row receive extra top or bottom padding\" — and the "
              "row is \"the maximum of the row's computed 'height', the computed 'height' of each cell in the "
              "row, and the minimum height (MIN) required by the cells\", so every OTHER cell in the row is "
              "an input to this one's box. Converting the extent in hand would answer with the cell's own "
              "content height, which is one term of one term of the answer. `used_value_px` on a cell routes "
              "to §17.5.3 and gets the whole of it. A CAPTION CANNOT REACH THIS ARM AT ALL ANY MORE and the "
              "sentence that stood here said it could: §17.4 Tables in the visual formatting model renders it "
              "as a normal block box in the table WRAPPER, so `uv_box_kind` classifies it as block-level in "
              "normal flow and it arrives with a `box` that is not `UV_BOX_TABLE` — §10.6.3 owns its height "
              "and this conversion is simply the right one for it. §10.4/§10.7 say outright that their own "
              "effect on table boxes is undefined, so the clamp below is not what this arm is skipping "
              "either. WHO CAN REACH THIS: core/layout/block_flow.c's stack holds no cell, because a cell is "
              "a block container and not a block-level box (§9.2.1) — so a box here is that walk having "
              "descended somewhere §9.4.1 does not go");
    lim = uv_limits_over(el, box, vertical, UV_CYCLIC_NONE, &content);
    /* The tentative value in the box css-sizing-3 §3.3 exposes, which is the box the two limits are measured
       in — "it affects the interpretation of all sizing properties". A ratio-dependent size is css-sizing-4
       §4.2's transfer of the used width, and the extent handed in is §4.3's minimum above instead. */
    used = uv_is_border_box(el) ? css_px_add(content, uv_surround_total(s)) : content;
    {
        UvRatio r;

        if (uv_ratio_dependent(el, box, vertical, &r))
            used = uv_ratio_transfer(el, &r, used_value_px(el, vertical ? "width" : "height"), vertical);
    }
    if (lim.has_max && used.px > lim.max.px) used = css_px_min(used, lim.max);
    if (lim.has_min && used.px < lim.min.px) used = css_px_max(used, lim.min);
    if (!uv_is_border_box(el)) return css_px_add(used, uv_surround_total(s));
    /* css-sizing-3 §3.3's floor, which is a step of this same conversion: the content box is "calculated by
       subtracting the border and padding in the corresponding axis from the specified <length-percentage>,
       and flooring the result at zero (as the inner size of a box cannot be negative)" — so a limit smaller
       than the surround leaves the border box AT the surround. Identical to the declared arm's
       `uv_border_box_size`, and stated through it so the two cannot come to disagree. */
    return uv_border_box_size(el, used, vertical);
}
