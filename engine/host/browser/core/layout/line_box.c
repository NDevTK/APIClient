/* CSS 2.2 §9.4.2's inline formatting context and §10.8's line height calculation. See line_box.h for which box
   establishes this formatting context, for the input a line box's height does not need, and for why §9.4.2's
   zero-height line box is a second answer. */
#include <math.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include <unicode/uchar.h>
#include <unicode/uscript.h>

#include <lexbor/dom/dom.h>
#include <lexbor/encoding/decode.h>

#include "check.h"
#include "core/dom/flat_tree.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_style_declaration.h"
#include "core/css/css_length.h"
#include "core/css/css_value_parse.h"
#include "core/css/font_metrics.h"   /* the parent's x-height `middle` aligns against */
#include "core/layout/block_flow.h"
#include "core/layout/image_fallback.h"
#include "core/layout/box_subject.h"
#include "core/layout/box_tree.h"
#include "core/layout/control_text.h"
#include "core/layout/flex_container_baseline.h"
#include "core/layout/flex_item.h"
#include "core/layout/flex_line.h"
#include "core/layout/flex_position.h"
#include "core/layout/grid_anonymous_item.h"
#include "core/layout/grid_placement.h"
#include "core/layout/float_placement.h"
#include "core/layout/flow_placement.h"
#include "core/layout/flow_position.h"
#include "core/layout/grid_baseline.h"
#include "core/layout/inline_run_walk.h"
#include "core/layout/intrinsic_size.h"
#include "core/layout/layout_job.h"   /* the line box record of the job whose activation holds the thread */
#include "core/layout/layout_text_control.h"
#include "core/layout/layout_unit.h"
#include "core/dom/pseudo_element.h"
#include "core/layout/line_box.h"
#include "core/layout/line_break_strategy.h"
#include "core/layout/line_clamp.h"
#include "core/layout/phrasing_break.h"
#include "core/layout/replaced_element.h"
#include "core/layout/scroll_container.h"
#include "core/layout/shaped_string.h"
#include "core/layout/table_box.h"
#include "core/layout/table_grid.h"
#include "core/layout/table_width.h"
#include "core/layout/table_wrapper.h"
#include "core/layout/text_run.h"
#include "core/layout/used_value.h"
#include "core/timing/thread_work.h"   /* the residency span a paid fill is re-derived in */
#include "solver/metrics.h"   /* `_layoutFillRests`, `_layoutFillsShed`, `_layoutFillsRederived` */
#include <lexbor/core/base.h>   /* lexbor_realloc: the allocator the engine gives its refusal edge */
#include "solver/reclaim.h"

static char *lb_computed(lxb_dom_element_t *el, const char *name)
{
    char *v = css_computed_value(el, name);

    DCHECK(v != NULL, "the cascade produced no computed value for a property this engine models — every one of "
                      "them is in lexbor's registry with an initial value, so the last layer always answers");
    return v;
}

/* CSS 2 §8.1 "Box dimensions"' border width on one side, in CSS pixels, read as a computed value:
   css-backgrounds-3 §3.3's `Computed value:` line is "absolute length, snapped as a border width", so the
   computed value is the used one for the inline boxes this file reads it of. */
static CssPx lb_border_px(lxb_dom_element_t *el, const char *side)
{
    char name[32];
    CssLength b;

    snprintf(name, sizeof name, "border-%s-width", side);
    b = css_computed_length(el, name);
    DCHECK(b.kind == CSS_LENGTH_ABSOLUTE,
           "a `border-*-width` computed to something that is not an absolute length. css-backgrounds-3 §3.3's "
           "`Computed value:` line is `absolute length, snapped as a border width`, so every arm of that "
           "derivation produces one and a percentage or a keyword here is a rule that did not run");
    return b.px;
}

static char *lb_strdup(const char *s)
{
    char *out = reclaim_strdup(s);

    CHECK(out != NULL, "out of memory copying a computed keyword while measuring CSS 2.2 §9.4.2's line boxes");
    return out;
}

/* CSS 2.2 §9.4.2's axes are physical ("boxes are laid out horizontally, one after the other, beginning at the
   top of a containing block"; "in general, the left edge of a line box touches the left edge of its containing
   block"), which are a `horizontal-tb` writing mode's, as is css-text-4 §7.1's note about `left` and `right`
   ("in vertical writing modes, this can be either the physical top or bottom, depending on writing-mode").
   This component reports offsets on those axes, so a vertical-mode box would get a distance on the wrong one.
   It is asked of the box and of the establishing container separately because css-writing-modes-4 §7.3
   "Orthogonal Flows" is where they differ. */
static void lb_require_horizontal_tb(lxb_dom_element_t *el)
{
    if (!css_computed_keyword_is(el, "writing-mode", CSS_KEYWORD_HORIZONTAL_TB))
        DFAIL("this box's computed `writing-mode` is not `horizontal-tb`, so CSS 2.2 §9.4.2's line boxes do not "
              "run along its physical horizontal axis and do not stack down its physical vertical one — "
              "css-writing-modes-4 §3.2 \"Block Flow Direction: the writing-mode property\" gives `vertical-rl` "
              "and `sideways-rl` a right-to-left block flow and `vertical-lr` and `sideways-lr` a left-to-right "
              "one. This file measures §9.4.2 and §10.8 PHYSICALLY, so placing a vertical-mode box by them "
              "would answer an offset on the wrong axis. BUILD css-writing-modes-4 §7.4 \"Flow-Relative "
              "Mappings\", which restates the layout over the block and inline axes, and §6.4 "
              "\"Abstract-to-Physical Mappings\" applied once at the end — the same subproblem "
              "core/layout/flow_position.c names for §9.4.1's stacking, and it lands with it. Where this box "
              "and its establishing container disagree it is additionally §7.3 \"Orthogonal Flows\"");
}

/* ---- §10.8's step 2, asked before step 1 ------------------------------------------------------------------
   "The inline-level boxes are aligned vertically according to their 'vertical-align' property." Step 3
   measures "the distance between the uppermost box top and the lowermost box bottom", and where each box's top
   and bottom are is step 2's decision, so an unread `vertical-align` would be a height over an alignment
   nobody chose. It is read as its three longhands (css-inline-3 §4.2 "Transverse Box Alignment: the
   vertical-align property": `[ first | last ] || <'alignment-baseline'> || <'baseline-shift'>`): §4.2.2's
   alignment baseline places the box against its parent (`lb_box_shift`) and §4.2.3's baseline-relative shift
   raises it off that position. This asks the value the line walk does not build: a `baseline-source` other than
   `auto`. */
static void lb_require_baseline_alignment(lxb_dom_element_t *el)
{
    if (!css_computed_keyword_is(el, "baseline-source", CSS_KEYWORD_AUTO))
        DFAIL("css-inline-3 §4.2.1 \"Alignment Baseline Source: the baseline-source longhand\" gives this "
              "inline-level box a source of `first` or `last`, which selects WHICH of its own baseline sets "
              "aligns to the line — \"when an inline-level box has more than one possible source for baseline "
              "information (such as for a multi-line inline block or inline flex container)\". A box with more "
              "than one baseline set is a box with more than one LINE inside it, and no box that reaches this "
              "check has a set to choose from at all. An `inline` box's own two baseline sets are the SAME set, "
              "which §4.2.1's `Applies to:` line still admits and which makes the source a choice between one "
              "thing. A REPLACED element reaches this check too and has NO baseline set — CSS 2.2 §10.8's "
              "`vertical-align` definition gives a baseline to an `inline-table` and to an `inline-block` and "
              "to nothing else, which is why `lb_atomic_aligned_extent` aligns its BOTTOM MARGIN EDGE to the "
              "line — so "
              "the source selects between none. THE THIRD BOX HERE IS AN ATOMIC INLINE AND IT IS THE ONE THAT "
              "GENUINELY HAS TWO SETS TO CHOOSE FROM. An `inline-block` whose `overflow` computes to `visible` "
              "and which has in-flow line boxes is measured by `lb_atomic_aligned_extent` through §10.8.1's MAIN arm, "
              "and a box with several line boxes has one baseline per line — so this longhand now names a real "
              "alternative and not an empty one. §4.2.1's own `auto` is \"last-baseline alignment for "
              "inline-block, first-baseline alignment for everything else\", which is exactly the LAST line box "
              "§10.8.1 states (\"the baseline of its last line box in the normal flow\") and is what "
              "`LbLines.last_baseline` carries. THE `first` ARM'S NUMBER IS NOW CARRIED and this line used to "
              "say it was not: `lb_reduce` keeps BOTH running positions, `line_box_content_height` reports the "
              "pair, and core/layout/block_flow.h's `block_flow_first_line_box_baseline` reduces §9.4.1's whole "
              "STACK to the FIRST box on it that has a line box — which is the distinction that made this more "
              "than one field, since a stack's first line is in a different box from its last. WHAT IS STILL "
              "NOT BUILT IS THE SELECTION: `lb_atomic_aligned_extent` reads the LAST-baseline entry "
              "unconditionally, so "
              "§4.2.1's `first` and `last` keywords choose nothing here. READ THIS LONGHAND at that call and "
              "route it to whichever of the two entries it names. An `inline-block` the "
              "exception sends to its bottom margin edge (a scroll container, or one with no in-flow line box) "
              "still has ONE source and is not a set this longhand indexes into. DECIDE which of the four is "
              "here, before reading a source that may select nothing");
}

/* css-inline-3 §4.2.3's line-relative shift values, which align a box's aligned subtree against its line box
   rather than shift it off the baseline: `top` aligns "the line-over edge of the aligned subtree with the
   line-over edge of the line box", `center` "the center of the aligned subtree with the center of the line box",
   and `bottom` the line-under edges. CSS 2.2 §10.8 "Line height calculations: the 'line-height' and
   'vertical-align' properties" adds that boxes aligned top or bottom "must be aligned so as to minimize the
   line box height". An atomic inline's aligned subtree is its margin box. Chrome 155.0.8059.84 aligns a box
   against its nearest line-relative ancestor rather than the line box (a `bottom` inline-block in a `top` span
   ends at the span's bottom), and its subtree holds its line-relative descendants (`lb_line_walk_settle`). */
typedef enum {
    LB_REL_NONE = 0,
    LB_REL_TOP,
    LB_REL_CENTER,
    LB_REL_BOTTOM
} LbLineRelative;

static LbLineRelative lb_line_relative(lxb_dom_element_t *el)
{
    CssLength shift = css_computed_length(el, "baseline-shift");

    if (shift.kind != CSS_LENGTH_KEYWORD) return LB_REL_NONE;
    if (shift.keyword == CSS_KEYWORD_TOP) return LB_REL_TOP;
    if (shift.keyword == CSS_KEYWORD_CENTER) return LB_REL_CENTER;
    if (shift.keyword == CSS_KEYWORD_BOTTOM) return LB_REL_BOTTOM;
    return LB_REL_NONE;
}

/* ---- §10.8's step 1 and §10.8.1's half-leading, for one inline box --------------------------------------- */

/* The two distances §10.8's step 3 takes a maximum of, for one box on the line: §10.8.1's `A' = A + L/2` and
   `D' = D + L/2`. They stay apart because step 3 is "the distance between the uppermost box top and the
   lowermost box bottom", two independent maxima that a per-box total cannot answer. */
typedef struct {
    CssPx above;
    CssPx below;
} LbExtent;

/* What one reduction over one fill answers; `lb_reduce` says why these are one pass. */
typedef struct {
    CssPx height;         /* §10.6.3's first bullet: to the bottom edge of the last line box that exists */
    CssPx first_baseline; /* css-inline-3 §4.2.1's `first` arm and CSS 2.1 §17.5.3's cell baseline: to the
                             baseline of the first line box that exists */
    CssPx last_baseline;  /* §10.8.1's `inline-block` arm: to the baseline of the last one */
    bool  any;            /* §9.4.2's other answer; false says the three distances are about no line box */
} LbLines;

/* Whether two sums of one real number, taken in different orders, agree to rounding: the tolerance of the
   identities `lb_strut_extent` and `line_box_inline_fragments` assert. It scales with the magnitude because a
   CSS pixel length is not fixed-point (a 1e6px `line-height` rounds at 1e-10, a 16px one at 1e-15). */
static bool lb_close(double a, double b)
{
    double scale = a < 0.0 ? -a : a;
    double other = b < 0.0 ? -b : b;
    double diff = a - b;

    if (other > scale) scale = other;
    if (diff < 0.0) diff = -diff;
    return diff <= 1e-9 * (1.0 + scale);
}

/* The alignment context of inline-level box `el` (css-inline-3 §4.2.2): its box-tree parent, an inline box or the
   container whose root inline box the line holds. */
static lxb_dom_element_t *lb_box_parent(lxb_dom_element_t *el)
{
    lxb_dom_element_t *parent = box_tree_parent(box_tree_child_of_node(lxb_dom_interface_node(el)));

    DCHECK(parent != NULL, "an inline-level box on a line has no box-tree parent to align against");
    return parent;
}

/* Whether `el`, a line item's element, is the anonymous inline box Chrome wraps a text in where its flat-tree
   parent is spliced out of the box tree (css-display-3 §2.5: a `contents` element or a slot): Blink's
   LayoutTreeBuilderForText gives the wrapper that parent's inherited style and initial non-inherited ones.
   Chrome for Testing 155.0.8059.84 measures it: the parent's `line-height` raises the line, its `vertical-align`
   does not move the text. So the wrapper contributes its strut and aligns on its box parent's baseline. */
static bool lb_is_text_wrapper(lxb_dom_element_t *el)
{
    return css_display_spells(css_computed_display(el), CSS_KEYWORD_CONTENTS);
}

/* css-inline-3 §4.2.3 "Post-Alignment Shift: the baseline-shift longhand"'s baseline-relative shift of `el`'s own
   box, positive upward: a <length>, a <percentage> "of the line-height" (its "Percentages: refer to the used
   value of line-height", `el`'s own), `sub` "dropping by one fifth of the parent's used font-size" and
   `super` "raising by one third of the parent's used font-size", the defaults where no font metric is
   consulted. The line-relative keywords are refused by `lb_require_baseline_alignment` first. */
static CssPx lb_own_baseline_shift(lxb_dom_element_t *el)
{
    CssLength shift = css_computed_length(el, "baseline-shift");
    lxb_dom_element_t *parent;

    /* A <length> lands on Blink's LayoutUnit grid through its LayoutUnit(double) constructor, truncated toward
       zero: Chrome for Testing 155.0.8059.84 puts a meter lowered by `vertical-align: -0.2em` at 1.1875px into its
       18px paragraph at 16px and 2.796875px into its 28px one at 24px (paint12-chrome/meter-chrome155.txt), where
       an unsnapped shift gives 1.2 and 2.8. */
    if (shift.kind == CSS_LENGTH_ABSOLUTE) return layout_unit_truncate(shift.px);
    if (shift.kind != CSS_LENGTH_KEYWORD) return css_length_resolve_pct(shift, css_used_line_height_px(el));
    DCHECKF(shift.keyword == CSS_KEYWORD_SUB || shift.keyword == CSS_KEYWORD_SUPER,
            "`baseline-shift: %s` reached the baseline-relative shift; lb_require_baseline_alignment refuses "
            "the line-relative keywords first", css_keyword_name(shift.keyword));
    parent = lb_box_parent(el);
    return css_px_scale(css_font_size_px(parent), shift.keyword == CSS_KEYWORD_SUB ? -1.0 / 5.0 : 1.0 / 3.0);
}

/* `e` with its baseline raised by `s`, still measured from the baseline it was measured from. */
static LbExtent lb_raised(LbExtent e, CssPx s)
{
    e.above = css_px_add(e.above, s);
    e.below = css_px_sub(e.below, s);
    return e;
}

/* §10.8's step 2 for one inline-level box: how far its baseline rises above its parent's, its layout bounds on
   this line being `m` from its own baseline. css-inline-3 §4.2.2's alignment baseline places it as Chrome
   155.0.8059.84 measures (Blink's InlineLayoutStateStack::ApplyBaselineShift): `text-top` puts the top of `m` at
   the parent's `A` above the parent's baseline, `text-bottom` its bottom at the parent's `D` below, and `middle`
   its midpoint half the parent's x-height above (CSS 2.2 §10.8.1's `middle`). `m` is the box's aligned subtree on the line, descendants included, where CSS 2.2
   aligns "the box whose height is the 'line-height'". §4.2.3's baseline-relative shift is added after.
   Chrome gives a box's `alignment-baseline` no effect, so the five other `<baseline-metric>` values align as
   `baseline`. */
/* Named residual. Not covered: Chrome's `vertical-align` is one longhand with CSS 2.2's grammar, and it ignores
   a declared `alignment-baseline` or `baseline-shift`; here both spellings reach these longhands. Next diff
   builds: `vertical-align` as a longhand that this function reads. Absence shows as a box declaring
   `alignment-baseline: middle` aligning at its middle where Chrome aligns its baseline. */
static CssPx lb_box_shift(lxb_dom_element_t *el, LbExtent m)
{
    CssKeyword align = css_computed_keyword(el, "alignment-baseline");
    CssPx s = css_px(0.0);
    lxb_dom_element_t *parent;

    if (align == CSS_KEYWORD_TEXT_TOP || align == CSS_KEYWORD_TEXT_BOTTOM || align == CSS_KEYWORD_MIDDLE) {
        parent = lb_box_parent(el);
        if (align == CSS_KEYWORD_TEXT_TOP) s = css_px_sub(css_font_ascent_px(parent), m.above);
        else if (align == CSS_KEYWORD_TEXT_BOTTOM) s = css_px_sub(m.below, css_font_descent_px(parent));
        else s = css_px_sub(css_px_scale(css_font_size_px(parent), font_metrics_x_height_em(css_first_available_font(parent)) * 0.5),
                            css_px_scale(css_px_sub(m.above, m.below), 0.5));
    }
    return css_px_add(s, lb_own_baseline_shift(el));
}

/* §10.8.1 for an inline box containing no glyphs, the case the section states itself: "if the inline box
   contains no glyphs at all, it is considered to contain a strut (an invisible glyph of zero width) with the
   `A` and `D` of the element's first available font". The box is measured as a glyph would be: "still for
   each glyph, determine the leading `L` to add, where `L = 'line-height' - AD`. Half the leading is added
   above `A` and the other half below `D`." Every inline box this component measures is measured this way.
   `A' + D'` is `line-height` by construction ("the height of the inline box … is thus exactly 'line-height'"),
   asserted rather than substituted: deriving the pair from the line height would lose where the baseline
   sits. `L` may be negative (§10.8.1's note), so `line-height: 0` contributes negative half-leading.
   The half above is floored to a whole pixel and the rest goes below, as real Chrome splits it (Chromium
   0842759f third_party/blink/renderer/core/layout/inline/line_utils.cc's CalculateLeadingSpace): a 24px line of
   16px Liberation Serif has its baseline 17px down, not 17.5px. */
static LbExtent lb_leading_extent(CssPx a, CssPx d, CssPx lh)
{
    CssPx lead = css_px_sub(lh, css_px_add(a, d));
    CssPx half = css_px_atom("Blink CalculateLeadingSpace: floor(leading / 2)", &lead, 1, floor(lead.px / 2.0));
    LbExtent out;

    out.above = css_px_add(a, half);
    out.below = css_px_add(d, css_px_sub(lead, half));
    /* §10.8.1's consequence, asserted: "the height of the inline box encloses all glyphs and their
       half-leading on each side and is thus exactly 'line-height'". It catches the three operands read for
       different elements, which is off by whole pixels; the tolerance is IEEE-754's for one real number
       reached by two orders of addition, never slack in the spec. */
    DCHECK(lb_close(css_px_add(out.above, out.below).px, lh.px),
           "CSS 2.2 §10.8.1's `A' + D'` came out different from the `line-height` it is built out of — the "
           "section's own \"the height of the inline box … is thus exactly 'line-height'\" is an identity over "
           "`A + L/2` and `D + L/2` with `L = 'line-height' - AD`, so a disagreement here is one of the three "
           "operands having been read for a different element than the other two");
    return out;
}

static LbExtent lb_strut_extent(lxb_dom_element_t *el)
{
    return lb_leading_extent(css_font_ascent_px(el), css_font_descent_px(el), css_used_line_height_px(el));
}

/* One disjunct of the exception in CSS 2.2 §10.8.1 "Leading and half-leading"'s `inline-block` sentence, "if
   its 'overflow' property has a computed value other than 'visible', in which case the baseline is the bottom
   margin edge", as css-align-3 §9.1 "Determining the Baselines of a Box" restates it for the values CSS 2.2
   predates: "for legacy reasons if its baseline-source is auto (the initial value) a block-level or
   inline-level block container that is a block-axis scroll container always has a last baseline set, whose
   baselines all correspond to its block-end margin edge". So `clip`, which is no scroll container, keeps the
   box's line-box baseline. css-overflow-3 §3.1's pairing makes a box scrollable in one axis scrollable in both,
   so core/layout/scroll_container.h's scroll container is the block-axis one. A computed value, answerable
   without laying out the box, so `lb_atomic_aligned_extent` asks it before flowing the inside for a baseline. */
static bool lb_inline_block_overflow_excepts_baseline(lxb_dom_element_t *el)
{
    return scroll_container_is(el);
}

/* CSS 2 §8.1 "Box dimensions"' three edges between a box's top margin edge and its top content edge: the
   frame conversion §10.8.1's inner baseline needs, since line boxes stack from the top content edge (§9.4.2)
   while §10.8's step 1 measures the box from its margin box ("for all other elements, the box used for
   alignment is the margin box"). No floor: §8.3 "Margin properties" allows a negative margin, so the content
   edge may sit above the margin edge. */
static CssPx lb_content_top_from_margin_edge(lxb_dom_element_t *el)
{
    return css_px_add(css_px_add(used_value_px(el, "margin-top"), lb_border_px(el, "top")),
                      used_value_px(el, "padding-top"));
}

static bool lb_is_inline_flex(CssDisplay d)
{
    return css_display_is_flex(d) && d.outer == CSS_KEYWORD_INLINE;
}

/* §10.8's step 1 for an atomic inline: "The height of each inline-level box in the line box is calculated. For
   replaced elements, inline-block elements, and inline-table elements, this is the height of their margin
   box; for inline boxes, this is their 'line-height'." So the box is measured by its margin box
   (core/layout/used_value.h), not by `lb_strut_extent`.
   What this decides is where the baseline splits the margin box. §10.8's `vertical-align` definition: "for
   inline non-replaced elements, the box used for alignment is the box whose height is the 'line-height' …
   for all other elements, the box used for alignment is the margin box", and `baseline`: "align the baseline
   of the box with the baseline of the parent box. If the box does not have a baseline, align the bottom
   margin edge with the parent's baseline." §10.8 gives a baseline to an `inline-table` ("the baseline of the
   first row of the table") and an `inline-block` (§10.8.1's sentence) and nothing else.
   A replaced element (no baseline: a text descender shows below an image), an `inline-block` whose
   `overflow` is not `visible`, and one with no in-flow line boxes all split at the bottom margin edge:
   `above` is the whole margin box and `below` zero. */
/* The fourth box is the one this function looks inside: §10.8.1's main arm, "the baseline of its last line
   box in the normal flow", is a position in a context that must be flowed first. core/layout/block_flow.h
   flows it, because §9.2.1 says a block container "either contains only block-level boxes or establishes an
   inline formatting context": an `inline-block` holding a block-level box has its last line box inside
   whichever box §9.4.1's stack placed last that has one, at an offset only that walk knows. The same walk
   answers "no in-flow line boxes", so the main arm and that disjunct come from one reading, and both shapes
   of container go through the one entry.
   This is the box's layout bounds from its own baseline, which `lb_line_walk_place` aligns. Neither number has
   a floor (§8.3 allows negative margins, and a declared `height` below the box's line boxes puts its last
   baseline under its bottom margin edge, so `below` is negative). `lb_take` is a maximum
   against the line's strut, non-negative for a non-negative `line-height`, so neither can pull a line box
   below zero. */
static LbExtent lb_atomic_aligned_extent(lxb_dom_element_t *el)
{
    CssPx margin_box = used_value_margin_edge_px(el, true);
    bool inline_block = css_computed_display_is(el, CSS_KEYWORD_INLINE_BLOCK);
    bool inline_grid = css_computed_display_is(el, CSS_KEYWORD_INLINE_GRID);
    bool inline_flex = lb_is_inline_flex(css_computed_display(el));
    bool replaced = replaced_element_of(el).replaced;
    LbExtent out;
    CssPx inner_baseline = css_px(0.0);

    /* The other half of `lb_child`'s routing, asserted where the geometry is chosen: that walk emits an
       atomic item for a replaced element and for an `inline-block` of either kind (CSS 2.2 §10.3.10
       "'Inline-block', replaced elements in normal flow": "Exactly as inline replaced elements") and crashes for
       every other atomic inline-level box. A box outside that union here would be a silently wrong pair, since
       a too-small extent loses every maximum. The two facts are independent (HTML §15.4 "Replaced elements"'
       question and the cascade's `display`), so a box can be both; `replaced` is read first because §10.8.1
       gives a replaced element no baseline whatever its `display`. */
    DCHECK(replaced || inline_block || inline_grid || inline_flex,
           "CSS 2.2 §10.8's step 1 for an ATOMIC INLINE-LEVEL box was asked of a box that is neither a "
           "REPLACED element nor an `inline-block`. `lb_child` collects a run item of the atomic kind for "
           "exactly those — css-text-3 §5.5 \"Line Breaking Details\"' \"each replaced element or other atomic "
           "inline\" — an `inline-grid` and an `inline-flex` too, and crashes for an `inline-table`, so any "
           "other box reaching here is that walk and this measurement disagreeing about what was collected");
    out.above = margin_box;
    out.below = css_px(0.0);
    if (replaced) return out;
    /* An `inline-grid` or `inline-flex` aligns its first baseline (css-inline-3 §4.2.1's `auto`: first-baseline
       alignment for everything but an inline-block), css-grid-1 §10.6's or css-flexbox-1 §8.5's. With no item
       it has none, and an inline-level box synthesizes from its margin edges (css-align-3 §9.1), which is the
       bottom margin edge above. */
    if (inline_grid || inline_flex) {
        bool has = inline_grid ? grid_container_first_baseline(el, &inner_baseline)
                               : flex_container_first_baseline(el, &inner_baseline);

        if (!has) return out;
        out.above = css_px_add(lb_content_top_from_margin_edge(el), inner_baseline);
        out.below = css_px_sub(margin_box, out.above);
        return out;
    }
    if (layout_text_control_baseline(el, &inner_baseline)) {
        out.above = css_px_add(lb_content_top_from_margin_edge(el), inner_baseline);
        out.below = css_px_sub(margin_box, out.above);
        return out;
    }
    if (lb_inline_block_overflow_excepts_baseline(el)) return out;
    /* §10.8.1's "no in-flow line boxes" disjunct, answered by the reading that runs anyway: a line box §9.4.2
       says "must be treated as not existing for any other purpose" is what `block_flow_last_line_box_baseline`
       reports false for, so an empty `inline-block`, one holding only empty inline boxes, and one whose
       block-level stack holds no line box all take this arm, as a scroll container does. */
    if (!block_flow_last_line_box_baseline(el, &inner_baseline)) return out;
    out.above = css_px_add(lb_content_top_from_margin_edge(el), inner_baseline);
    out.below = css_px_sub(margin_box, out.above);
    return out;
}

/* The walks `lb_atomic_aligned_extent` reads for `el`, asked without a drive: an `inline-block`'s content-based height
   where its `height` behaves as auto (css-sizing-3 §3.2.1) and, where §10.8.1 gives it a baseline, its last
   line box's. A replaced element reads neither, but its margin box's ratio arm and percentages read §10.1's
   chain of widths, so that read is asked. False ("not yet") when one was deferred. */
static bool lb_atomic_ask(lxb_dom_element_t *el)
{
    CssPx unused;
    bool has;

    if (!layout_text_control_baseline_ask(el)) return false;
    if (replaced_element_of(el).replaced) return used_value_margin_edge_ask(el, true, &unused);
    if (used_value_height_behaves_as_auto(el) && !block_flow_auto_height_ask(el, &unused)) return false;
    if (!used_value_margin_edge_ask(el, true, &unused)) return false;
    if (css_computed_display_is(el, CSS_KEYWORD_INLINE_GRID)) return grid_container_first_baseline_ask(el, &has, &unused);
    if (lb_is_inline_flex(css_computed_display(el))) return flex_container_first_baseline_ask(el, &has, &unused);
    if (lb_inline_block_overflow_excepts_baseline(el)) return true;
    return block_flow_last_line_box_baseline_ask(el, &unused, &has);
}

static void lb_take(LbExtent *line, LbExtent box)
{
    line->above = css_px_max(line->above, box.above);
    line->below = css_px_max(line->below, box.below);
}

/* ---- §9.4.2's zero-height line box ------------------------------------------------------------------------
   "…no inline elements with non-zero margins, padding, or borders…": the test is over all four sides because
   §9.4.2 names none. A non-replaced inline box's vertical margins do not affect the line box's height
   (§10.8.1: "although margins, borders, and padding of non-replaced elements do not enter into the line box
   calculation, they are still rendered around inline boxes"), but this sentence is about whether the line box
   exists, which a rendered border on any edge makes true. */
static bool lb_has_nonzero_box_edges(lxb_dom_element_t *el)
{
    static const char *const SIDE[] = { "top", "right", "bottom", "left" };
    unsigned i;

    for (i = 0; i < sizeof(SIDE) / sizeof(SIDE[0]); i++) {
        char name[32];
        CssLength border;

        snprintf(name, sizeof(name), "margin-%s", SIDE[i]);
        if (used_value_px(el, name).px != 0.0) return true;
        snprintf(name, sizeof(name), "padding-%s", SIDE[i]);
        if (used_value_px(el, name).px != 0.0) return true;
        snprintf(name, sizeof(name), "border-%s-width", SIDE[i]);
        border = css_computed_length(el, name);
        DCHECK(border.kind == CSS_LENGTH_ABSOLUTE,
               "a `border-*-width` computed to something that is not an absolute length. css-backgrounds-3 "
               "§3.3's `Computed value:` line is `absolute length, snapped as a border width` and every arm of "
               "that derivation produces one, so a percentage or a keyword here is a rule that did not run");
        if (border.px.px != 0.0) return true;
    }
    return false;
}


/* ---- the two elements that break the line without putting a glyph on it ------------------------------------
   css-text-3 §5.5 "Line Breaking Details": "out-of-flow boxes and inline box boundaries do not introduce a
   forced line break or soft wrap opportunity in the flow", so core/layout/text_run.h collects an inline box as
   two edge items invisible to [UAX14]. HTML §15.3.4 "Phrasing content" declares the two elements that are
   more than boundaries, and core/layout/phrasing_break.h answers which (the fact is HTML's, so no CSS property
   can be asked, and a name test here would duplicate core/layout/intrinsic_size.c's).
   The forced break is collected: text_run.h's forced-break item carries the U+000A css-text-3 §4 names, the
   fill divides the run there. The opportunity (`wbr`) is collected as U+200B. The answer says whether the element
   was placed: neither emits a pair of edges or is descended into, since §15.3.4's declaration replaces the box. */
static bool lb_phrasing_break(TextRunMeasure *m, lxb_dom_element_t *el)
{
    switch (phrasing_break_of(el)) {
    case PHRASING_BREAK_FORCED:
        text_run_measure_add_forced_break(m, el);
        return true;
    case PHRASING_BREAK_OPPORTUNITY:
        text_run_measure_add_break_opportunity(m, el);
        return true;
    case PHRASING_BREAK_NONE:
        return false;
    }
    DFAIL("HTML §15.3.4's line-breaking classification answered a value this walk has no arm for. "
          "core/layout/phrasing_break.h enumerates exactly what the section declares — a forced break, a soft "
          "wrap opportunity, and neither — so a fourth value is a keyword added there and not routed here");
    return false;
}

/* ---- the walk over the formatting context's content ------------------------------------------------------- */

/* What `lb_child` left for its caller: nothing, a text node whose characters are the next items, an inline
   box whose opening edge it emitted and whose box-tree children are next, with its closing edge after them, or
   "not yet" for an atomic inline whose intrinsic sizes are not ready, with nothing added. */
typedef enum { LB_CHILD_PLACED = 0, LB_CHILD_TEXT, LB_CHILD_SEQUENCE, LB_CHILD_INLINE_BOX, LB_CHILD_NOT_YET } LbChildNext;

/* One member of the inline formatting context; `*node` receives the text node or inline box the answer names.
   Every text node is collected, white space only included: CSS 2.2 §9.2.2.1 "Anonymous inline boxes" drops
   white space "that would subsequently be collapsed away", and inside a formatting context that is decided over
   the whole context, by css-text-3 §4.1.1's collapsing (the accumulator joins a run split across text nodes) and
   §4.1.2's trimming at line ends. The space in `<span></span> <span></span>` between two inline-blocks is kept.
   block_flow.h's per-node predicate is exact only between block-level boxes, where no line holds the run. */
static LbChildNext lb_child(TextRunMeasure *m, lxb_dom_element_t *parent, BoxTreeChild c, lxb_dom_node_t **node)
{
    lxb_dom_node_t *n;
    lxb_dom_element_t *el;
    CssDisplay d;
    bool atomic, inline_box, inline_block, inline_grid, inline_flex, on_the_line;

    /* css-lists-3 §3.5's outside marker box "is placed outside the principal block box", so it is on no line
       box of the list item's content. An item without a line keeps one for it (block_flow.c's bf_fabricate_line).
       Named residual. Not covered: a marker whose line is taller above its baseline than the item's first line,
       which Chrome 159 pushes that line down by. Next diff: the difference as a strut on the first line box.
       Absence shows as a `::marker` of a larger font reaching above its item. */
    if (box_tree_child_is_marker(c)) {
        DCHECK(block_flow_child_kind(parent, c) == BLOCK_FLOW_CHILD_OUTSIDE_MARKER,
               "a pseudo-element member of a list item's inline formatting context was classified as something "
               "other than css-lists-3 §3.5's outside marker, which is the one arm core/layout/block_flow.h "
               "answers for it");
        return LB_CHILD_PLACED;
    }
    /* A text sequence (an input button's label, a generated box's text) under a text node's rule, styled by its
       own element. */
    if (box_tree_child_is_text(c)) {
        *node = c.node;
        return block_flow_text_sequence_generates_box(lxb_dom_interface_element(c.node)) ? LB_CHILD_SEQUENCE
                                                                                         : LB_CHILD_PLACED;
    }
    n = c.node;
    switch (n->type) {
    case LXB_DOM_NODE_TYPE_TEXT:
        *node = n;
        return LB_CHILD_TEXT;
    case LXB_DOM_NODE_TYPE_COMMENT:
    case LXB_DOM_NODE_TYPE_PROCESSING_INSTRUCTION:
    case LXB_DOM_NODE_TYPE_DOCUMENT_TYPE:
        /* CSS 2.2 §9.2 generates boxes for elements and for text, and for neither of these three. */
        return LB_CHILD_PLACED;
    case LXB_DOM_NODE_TYPE_ELEMENT:
        break;
    default:
        DFAIL("a node type CSS 2.2 §9.2's box generation does not describe is inside a block container being "
              "laid out — the tree this walk iterates holds elements, text, comments, processing instructions "
              "and a doctype, and a CDATA section, a document or a fragment is not a child any parser this "
              "engine runs produces there. Find the writer that inserted it");
        return LB_CHILD_PLACED;
    }
    el = lxb_dom_interface_element(n);
    /* §9.4.2's line box holds in-flow inline-level boxes; an absolutely positioned box is out of flow and
       introduces no break (css-text-3 §5.5: "out-of-flow boxes and inline box boundaries do not introduce a
       forced line break or soft wrap opportunity in the flow"). Its position is §9.3.2's over a static
       position, which for an inline-level hypothetical box is a position on this line (css-position-3 §3.5.3),
       so that one leaves a placeholder. */
    if (css_computed_keyword_is(el, "position", CSS_KEYWORD_ABSOLUTE) ||
        css_computed_keyword_is(el, "position", CSS_KEYWORD_FIXED)) {
        if (!block_flow_hypothetical_is_block_level(el)) text_run_measure_add_placeholder(m, el);
        return LB_CHILD_PLACED;
    }
    d = css_computed_display(el);
    if (css_display_spells(d, CSS_KEYWORD_NONE)) { return LB_CHILD_PLACED; }
    /* CSS 2.2 §9.5 takes a float out of the line and puts it beside the line boxes. Its place in the content
       decides which line box it is placed at ("if there is a line box, the outer top of the floated box is aligned
       with the top of the current line box"), so it is collected there, with no size and no break. */
    if (block_flow_is_floated(el)) {
        text_run_measure_add_float(m, el, css_px(0.0));
        return LB_CHILD_PLACED;
    }
    if (css_display_spells(d, CSS_KEYWORD_CONTENTS)) {
        DFAIL("css-display-3 §2.5 \"Box Generation: the none and contents keywords\" gives this child "
              "`display: contents`: \"The element itself does not generate any boxes, but its children and "
              "pseudo-elements still generate boxes and text sequences as normal.\" So the boxes on this line "
              "are the child's children spliced in at its position. THE SPLICE IS BUILT — "
              "core/layout/box_tree.h is §2.5's \"the element must be treated as if it had been replaced in "
              "the element tree by its contents\" as a child sequence — so ROUTE this walk to it rather than "
              "descending here. WHAT THE ROUTING MUST NOT DISTURB IS THE `parent` THIS WALK THREADS: "
              "`lb_child` re-passes the element it descended into, so `parent` is already the node's OWN "
              "parent at every depth, and that is what §2.5's Note requires — \"any semantics based on the "
              "document tree, such as selector-matching, event handling, and property inheritance, are not "
              "affected\" — so only the CONTAINER's child enumeration moves to the box tree while every "
              "inherited property stays read off the node's document parent. AND THIS WALK DOES NOT LAND "
              "ALONE: the walk's `end` is a `BlockFlowRun`'s `end`, so this walk is BOUNDED by one of "
              "§9.2.1.1's anonymous block boxes, and that type reads its bounds as SIBLINGS of the container. "
              "core/layout/intrinsic_size.c's walk over the same content is bounded the same way. So the run "
              "type, core/layout/block_flow.c's five walks and both of these are ONE landing rather than "
              "four, and core/layout/table_box.c's array-materialising walk is the only one that is free");
        return LB_CHILD_PLACED;
    }
    inline_block = css_display_spells(d, CSS_KEYWORD_INLINE_BLOCK);
    atomic = inline_block || lb_is_inline_flex(d) ||
             css_display_spells(d, CSS_KEYWORD_INLINE_GRID) || css_display_spells(d, CSS_KEYWORD_INLINE_TABLE);
    inline_box = css_display_spells(d, CSS_KEYWORD_INLINE);
    inline_grid = css_display_spells(d, CSS_KEYWORD_INLINE_GRID);
    inline_flex = lb_is_inline_flex(d);
    /* Which atomic inline-level boxes this walk collects. §10.8.1's whole sentence (its main arm, its "no
       in-flow line boxes" disjunct and its `overflow` disjunct) is decided in `lb_atomic_aligned_extent`; what is left
       here is whether §10.8's step 1 and a used inline size exist for the box type at all.
       A replaced `inline-block` takes the replaced route: §10.3.9 "'Inline-block', non-replaced elements in
       normal flow" and §10.6.6 "Complicated cases" ("'Inline-block', non-replaced elements. … If 'height' is
       'auto', the height depends on the element's descendants per 10.6.7") are the non-replaced half, §10.3.10
       "'Inline-block', replaced elements in normal flow" is the other in one sentence ("Exactly as inline
       replaced elements."), and §10.6.2's title names "'inline-block' replaced elements in normal flow" beside
       "Inline replaced elements". core/layout/used_value.c reads `replaced_element_of` before `uv_box_kind`,
       so the sizes follow with nothing arranged here. Both halves emit `used_value_margin_edge_px` (§9.4.2:
       "Horizontal margins, borders, and padding are respected between these boxes."); the baseline differs,
       and `lb_atomic_aligned_extent` decides it. The replaced test runs at most once on any path, after the `display`
       test, so replaced_element.c's own crashes never pre-empt the classification crash below. */
    on_the_line = (inline_block || inline_grid || inline_flex) && !replaced_element_of(el).replaced;
    /* The crash is over the `display` alone, so a replaced `inline-block` falls through to the replaced arm
       below (§10.3.10's "exactly as inline replaced elements"). An `inline-table` crashes whether or not it is
       replaced. An `inline-grid` is collected like an `inline-block`: css-grid-1 §5.2 "Sizing Grid Containers"
       sizes it "as an atomic inline-level box (such as an inline-block)", and §10.6 gives it its baseline. An
       `inline-flex` is too: css-flexbox-1 §9.2 sizes it "using the rules of the formatting context in which it
       participates", and §8.5 gives it its baseline. */
    if (atomic && !inline_block && !inline_grid && !inline_flex)
        DFAIL("an `inline-table` on a line: CSS 2.2 §9.2.2 makes it an atomic inline-level box, collected like an "
              "`inline-grid` once its baseline exists. BUILD CSS 2.2 §10.8.1 \"Leading and half-leading\"'s "
              "\"baseline of the first row of the table\", a row baseline core/layout/table_height.h computes "
              "and does not export");
    /* §9.2.1.1's second paragraph is run by core/layout/block_flow.h's content-order box list: a block-level
       box inside an inline box is on the container's §9.4.1 stack, so it is this run's exclusive end and the
       walk stopped at it before this line. Neither origin can arrive here, which the one assert below says. */
    if (!inline_box && !atomic)
        DFAIL("a computed `display` inside an INLINE formatting context that is neither `inline`, nor an "
              "atomic inline-level box, nor `none`, nor `contents`, nor out of flow. §9.4.2's own condition is "
              "that the establishing block container \"contains no block-level boxes\", and "
              "core/layout/block_flow.c decides that over the SAME content before calling this component — so "
              "a block-level or table box reaching this walk is those two classifications having come apart, "
              "and the one to fix is whichever list this `display` is missing from. IT COVERS §9.2.1.1's OWN "
              "INVARIANT IN BOTH OF ITS SHAPES, and they are one sentence: \"then we force it to have only "
              "block-level boxes inside it\" puts a block-level box OUTSIDE the anonymous box as its SIBLING "
              "whether it is a child of the container or was reached through an inline box the section breaks "
              "around it — so no run this walk is ever handed may contain one, at any depth, and the run's "
              "exclusive end is where it stops. Whichever of `block_flow_establishes_inline_context_ask` and "
              "`block_flow_next_block_box` stopped agreeing with the other is the fix");
    /* §10.8's step 2 for this box, asked at the walk because it is about the box (whether its `A'` and `D'`
       are measured from its neighbours' baseline) and the walk reaches each box once, while the per-line pass
       reaches it once per item. It is not asked of a `br` or a `wbr`, whose own style reaches nothing
       (text_run_measure_add_forced_break). It is asked of a replaced element before its item is collected, because `lb_atomic_aligned_extent` puts that box
       wholly above the baseline only under `baseline`'s "if the box does not have a baseline, align the bottom
       margin edge with the parent's baseline". */
    if (inline_box && lb_phrasing_break(m, el)) return LB_CHILD_PLACED;
    lb_require_baseline_alignment(el);
    /* CSS 2.2 §9.2.2's atomic inline-level box, collected as the one opaque box it is: css-text-3 §5.5's
       atomic item, a margin-box inline size carrying U+FFFC (class CB), identical to the replaced arm's. Where
       its baseline sits is asked once, at `lb_atomic_aligned_extent`. Its inline size is CSS 2.2 §10.3.9
       "'Inline-block', non-replaced elements in normal flow"'s shrink-to-fit and its block size §10.6.6
       "Complicated cases"' redirection to §10.6.7, both through core/layout/used_value.h; §10.6.6's last
       sentence ("For 'inline-block' elements, the margin box is used when calculating the height of the line
       box") is why the height is read at the line and the width here.
       The walk does not descend: §9.2.2 makes it "a single opaque box" in this context, so its contents are not
       this run's items. Its inside is flowed by its own questions (used_value.h for its height, and
       core/layout/block_flow.h's §9.4.1 walk for the baseline, which reaches this file again for the box
       holding the last line box). */
    if (on_the_line) {
        /* One used width, stated as both of css-sizing-3 §2.1's members: the line is filled at an available
           width its containing block has determined, so §10.3.9's shrink-to-fit is resolved and the box has one
           width here. `text_run_fill_step` asserts the atomics it is handed carry one number, which keeps
           this walk's items apart from core/layout/intrinsic_size.c's §5.2 contributions.
           Shrink-to-fit reads the box's intrinsic sizes and §10.1's chain of containing-block widths, which
           can cross a grid area, so all of them are asked first and the read is served from the job. */
        CssPx used;

        if (!used_value_margin_edge_ask(el, false, &used)) return LB_CHILD_NOT_YET;

        text_run_measure_add_atomic(m, el, used, used);
        return LB_CHILD_PLACED;
    }
    /* HTML §15.4 "Replaced elements" makes this a replaced element: css-text-3 §5.5's "each replaced element
       or other atomic inline" reached through the element's nature rather than its `display` (an `img` is
       `display: inline` and is not an inline box). Its item carries both consequences: §5.5's opportunities
       before and after it, and CSS 2.2 §9.4.2's horizontal margins, borders and padding on the line. The width
       is core/layout/used_value.h's margin box, which runs §10.3.2 "Inline, replaced elements" over
       core/layout/replaced_element.h's natural dimensions. The walk does not descend and emits no edges: CSS
       2.1 §3.1 puts replaced content "outside the scope of the CSS formatting model", and §9.2.2 makes it "a
       single opaque box". Its height is read at the line (`lb_atomic_aligned_extent`). */
    if (replaced_element_of(el).replaced) {
        /* One used width, stated twice, for the `inline-block` arm's reason; css-sizing-3 §5.1 "Intrinsic
           Sizes" would also give a replaced box two equal numbers, but that is not the reason that governs.
           A percentage in it resolves against the containing block's width, so §10.1's chain is asked first. */
        CssPx used;

        if (!used_value_margin_edge_ask(el, false, &used)) return LB_CHILD_NOT_YET;
        text_run_measure_add_atomic(m, el, used, used);
        return LB_CHILD_PLACED;
    }
    /* css-text-3 §5.5 puts this box's two edges at its boundaries and not at every break inside it ("inline
       box boundaries do not introduce a forced line break or soft wrap opportunity in the flow"), so they are
       emitted around the descent and the run's break mapping decides each one's line: a box spanning three
       lines has its opening edge on the first and its closing edge on the third, the fact CSSOM View §6's
       `getClientRects()` step 3 reports as a fragment count. They are emitted even when zero, because an
       edge's position says which line an otherwise-empty inline box is on, which §9.4.2's zero-height rule asks.
       The size is core/layout/intrinsic_size.h's `used_` entry: §9.4.2's "horizontal margins, borders, and
       padding are respected between these boxes" and css-sizing-3 §2.2's outer size are the same six lengths.
       It is the used entry, not the intrinsic one, because they differ in how a percentage resolves:
       css-sizing-3 §5.2.1 "Intrinsic Contributions of Percentage-Sized Boxes" resolves a cyclic one against
       zero while a contribution is measured, and otherwise "the percentage is resolved against the containing
       block's size". A line is filled at a determined width (the one `lb_fill` reads), so `margin-left: 5%`
       occupies 5% of it here and contributes zero to §5.2's measurement. The box's margins and paddings on both
       axes, which its edges here and its line's extent read, are asked first. */
    if (!used_value_margins_ask(el, false) || !used_value_margins_ask(el, true) ||
        !used_value_surround_ask(el, false) || !used_value_surround_ask(el, true))
        return LB_CHILD_NOT_YET;
    text_run_measure_add_box_edge(m, el, used_inline_box_edge_px(el, false));
    /* §10.8's step 1 is over every inline-level box on the line, nested ones included (§10.8.1's "boxes of
       child elements do not influence this height" is about the parent's own height), so the walk descends
       and each box's items carry it onto their lines. */
    *node = n;
    return LB_CHILD_INLINE_BOX;
}

/* ---- §10.8 over one of the fill's line boxes -------------------------------------------------------------
   §10.8's steps 1 to 3 for the line box holding items `[line.from, line.to)`, and §9.4.2's second question
   about it on the same pass. The strut is seeded per line, in §10.8's words: "exactly as if each line box
   starts with a zero-width inline box with the element's font and line height properties. We call that
   imaginary box a 'strut'." Step 3 counts it ("this includes the strut, as explained under 'line-height'
   below"), so a line with nothing else is the strut's height. For §9.2.1.1's anonymous block box the strut
   is the enclosing element's: "the font of the anonymous box is inherited from the DIV", as is `line-height`.
   A box is on this line exactly when one of its items is, or one of its descendants' is, which is why this walks
   items: an inline box whose text spans three lines contributes its `A'` and `D'` to all three, and so does
   every inline box enclosing that text, as Chrome 155.0.8059.84 measures (a 40px `line-height` span holding a
   12px one gives every line of the inner text 40px). */
/* `*exists` is §9.4.2's other answer, per line: "line boxes that contain no text, no preserved white space, no
   inline elements with non-zero margins, padding, or borders, and no other in-flow content … and do not end
   with a preserved newline must be treated as zero-height line boxes … and must be treated as not existing
   for any other purpose."
   A kept character is text. A collapsible space is not: §4.1.2 trims it at both ends of a line, so one left on a
   line lies between two kept items, and `<div><span></span> </div>` has no line box. A character's element is
   its containing box, whose edges are items of their own, so its edges are not asked of it. An atomic inline
   item is "other in-flow content", so `<div><img alt=""></div>` has a line box even though the image is 0 by 0. */
/* "Do not end with a preserved newline" is answered over the last item that renders. A forced break closes its
   line at the boundary after it, so it is its line's last item except at [UAX14] LB3's end of text, where the
   last line runs to the end of the collection and trailing box edges follow it; an edge renders nothing, so
   `<div>a<br><span></span></div>` is one line of text height. A line holds at most one forced break, asserted:
   LB5 `LF !` makes the boundary after every forced break mandatory. */
/* The walk holds one line's §10.8 between items, so a line is taken one item at a time: `begin` seeds the strut,
   `item` takes the next item and `end` closes the line. Each answers the box metrics it derived (a strut's or an
   atomic inline's extent). The inline boxes open at the current item are a stack of frames, outermost first, as
   Blink's InlineLayoutStateStack keeps them: a frame holds its box's layout bounds on this line from its own
   baseline, seeded with its strut, and a box is aligned when it closes (`lb_box_shift`), because `middle`,
   `text-top` and `text-bottom` read the bounds of everything inside it. The root inline box is `out`. */
typedef struct {
    lxb_dom_element_t *el;
    size_t   slot;     /* its entry in the fill's `LbShifts` */
    LbExtent m;        /* its layout bounds so far, from its own baseline */
    LbLineRelative rel;
} LbFrame;

/* A closed line-relative box waiting for the box it aligns against, `owner`, to close. */
typedef struct {
    size_t   slot, owner;   /* `owner` is the aligning frame's slot, or LB_SHIFT_ROOT for the line box */
    LbExtent m;
    LbLineRelative rel;
} LbPending;

/* One inline box on one line: how far its baseline rises above its parent's (`rel`) and above the line's
   (`abs`). Entries are in the order the boxes open, so a parent's precedes its children's. */
typedef struct {
    lxb_dom_element_t *el;
    size_t parent;     /* the enclosing box's entry, or LB_SHIFT_ROOT for a child of the root inline box */
    CssPx  rel, abs;
} LbBoxShift;

#define LB_SHIFT_ROOT SIZE_MAX

typedef struct {
    LbBoxShift *v;
    size_t      n, cap;
} LbShifts;

/* What a fill knows of one line box once its walk closed. */
typedef struct {
    LbExtent e;
    bool     exists;
    CssPx    top;                  /* §9.4.2's stacking position at this line box's top edge */
    size_t   shift_from, shift_to; /* its boxes' entries in the fill's `LbShifts` */
} LbLineFacts;

typedef struct {
    TextRunLine line;
    size_t      i, breaks, last_rendering;
    lxb_dom_element_t *style;
    LbExtent    out;
    bool        exists;
    LbFrame    *frames;            /* owned, kept across lines */
    size_t      depth, frames_cap;
    lxb_dom_element_t **chain;     /* owned scratch: the boxes holding the current item, innermost first */
    size_t      chain_cap;
    size_t      shift_from;        /* this line's first entry in the fill's `LbShifts` */
    LbPending  *pend;              /* owned, kept across lines; empty between them */
    size_t      npend, pend_cap;
    lxb_dom_element_t *faced;      /* the box and the face of the last character lb_line_walk_face took */
    FontId      face;
} LbLineWalk;

static size_t lb_line_walk_begin(LbLineWalk *w, lxb_dom_element_t *style, TextRunLine line, const LbShifts *s)
{
    DCHECK(line.from < line.to,
           "CSS 2.2 §9.4.2's fill reported a line box holding NO items. \"Line boxes are created as needed to "
           "hold inline-level content\", so a line with nothing on it is not one the section creates — and its "
           "height would be the strut's, added to §10.6.3's total for content that is not there");
    w->line = line;
    w->i = line.from;
    w->breaks = 0;
    w->last_rendering = line.to;
    w->style = style;
    w->out = lb_strut_extent(style);
    w->exists = false;
    w->depth = 0;
    w->shift_from = s->n;
    w->faced = NULL;
    DCHECK(w->npend == 0, "a line box's walk began with line-relative boxes of the previous line still waiting");
    return 1;
}

static bool lb_line_walk_done(const LbLineWalk *w)
{
    return w->i == w->line.to;
}

/* The line-relative boxes waiting on `owner` are aligned against its bounds `m`, which they first grow where
   taller: `top` boxes extend it under, `bottom` boxes over and `center` boxes both by half, so the line box is as
   short as §10.8 asks; any order of the growth gives the same height. Each is then placed at the edge it names. */
static void lb_line_walk_settle(LbLineWalk *w, LbShifts *s, size_t owner, LbExtent *m)
{
    static const LbLineRelative ORDER[] = { LB_REL_TOP, LB_REL_BOTTOM, LB_REL_CENTER };
    size_t k, o, kept = 0;

    for (o = 0; o < sizeof ORDER / sizeof ORDER[0]; o++)
        for (k = 0; k < w->npend; k++) {
            const LbPending *p = &w->pend[k];
            CssPx h = css_px_add(p->m.above, p->m.below);

            if (p->owner != owner || p->rel != ORDER[o]) continue;
            if (p->rel == LB_REL_TOP) m->below = css_px_max(m->below, css_px_sub(h, m->above));
            else if (p->rel == LB_REL_BOTTOM) m->above = css_px_max(m->above, css_px_sub(h, m->below));
            else {
                CssPx extra = css_px_sub(h, css_px_add(m->above, m->below));

                if (extra.px > 0.0) {
                    CssPx half = css_px_scale(extra, 0.5);

                    m->above = css_px_add(m->above, half);
                    m->below = css_px_add(m->below, css_px_sub(extra, half));
                }
            }
        }
    for (k = 0; k < w->npend; k++) {
        const LbPending *p = &w->pend[k];

        if (p->owner != owner) {
            w->pend[kept++] = *p;
            continue;
        }
        if (p->rel == LB_REL_TOP) s->v[p->slot].rel = css_px_sub(m->above, p->m.above);
        else if (p->rel == LB_REL_BOTTOM) s->v[p->slot].rel = css_px_sub(p->m.below, m->below);
        else s->v[p->slot].rel = css_px_scale(css_px_sub(css_px_sub(m->above, m->below),
                                                         css_px_sub(p->m.above, p->m.below)), 0.5);
    }
    w->npend = kept;
}

/* A box at slot `slot` with bounds `m` is closed: a line-relative one waits for its nearest line-relative ancestor
   or the line box, and any other is placed in its parent's baseline (`lb_box_shift`) and joins its parent's
   bounds. */
static void lb_line_walk_place(LbLineWalk *w, LbShifts *s, lxb_dom_element_t *el, size_t slot, LbExtent m,
                               LbLineRelative rel)
{
    size_t d = w->depth;
    CssPx up;

    if (rel != LB_REL_NONE) {
        while (d > 0 && w->frames[d - 1].rel == LB_REL_NONE) d--;
        if (w->npend == w->pend_cap) {
            w->pend_cap = w->pend_cap ? w->pend_cap * 2 : 8;
            w->pend = lexbor_realloc(w->pend, w->pend_cap * sizeof *w->pend);
            CHECK(w->pend != NULL, "out of memory holding the line-relative boxes of one line box");
        }
        w->pend[w->npend].slot = slot;
        w->pend[w->npend].owner = d > 0 ? w->frames[d - 1].slot : LB_SHIFT_ROOT;
        w->pend[w->npend].m = m;
        w->pend[w->npend].rel = rel;
        w->npend++;
        return;
    }
    up = lb_is_text_wrapper(el) ? css_px(0.0) : lb_box_shift(el, m);
    s->v[slot].rel = up;
    lb_take(d > 0 ? &w->frames[d - 1].m : &w->out, lb_raised(m, up));
}

/* The innermost box's frame closes, once the line-relative boxes aligned against it are placed. */
static void lb_line_walk_close(LbLineWalk *w, LbShifts *s)
{
    LbFrame fr;

    DCHECK(w->depth > 0, "CSS 2.2 §10.8's walk closed an inline box on a line with none open");
    fr = w->frames[--w->depth];
    lb_line_walk_settle(w, s, fr.slot, &fr.m);
    lb_line_walk_place(w, s, fr.el, fr.slot, fr.m, fr.rel);
}

/* A new entry for box `el` on the line, under the innermost open frame. */
static size_t lb_line_walk_slot(LbLineWalk *w, LbShifts *s, lxb_dom_element_t *el)
{
    if (s->n == s->cap) {
        s->cap = s->cap ? s->cap * 2 : 16;
        s->v = lexbor_realloc(s->v, s->cap * sizeof *s->v);
        CHECK(s->v != NULL, "out of memory holding the baseline shifts of one inline formatting context's boxes");
    }
    s->v[s->n].el = el;
    s->v[s->n].parent = w->depth > 0 ? w->frames[w->depth - 1].slot : LB_SHIFT_ROOT;
    s->v[s->n].rel = css_px(0.0);
    s->v[s->n].abs = css_px(0.0);
    return s->n++;
}

static void lb_line_walk_open(LbLineWalk *w, LbShifts *s, lxb_dom_element_t *el)
{
    size_t slot = lb_line_walk_slot(w, s, el);

    if (w->depth == w->frames_cap) {
        w->frames_cap = w->frames_cap ? w->frames_cap * 2 : 8;
        w->frames = lexbor_realloc(w->frames, w->frames_cap * sizeof *w->frames);
        CHECK(w->frames != NULL, "out of memory holding the inline boxes open on one line box");
    }
    w->frames[w->depth].el = el;
    w->frames[w->depth].slot = slot;
    w->frames[w->depth].m = lb_strut_extent(el);
    w->frames[w->depth].rel = lb_is_text_wrapper(el) ? LB_REL_NONE : lb_line_relative(el);
    w->depth++;
}

/* Makes the open frames the inline boxes holding `owner` (itself included when it is one): those no longer
   holding it close, innermost first, and those newly holding it open, outermost first. Answers how many opened.
   The chain ends at the establishing container, whose root inline box `out` is. */
static size_t lb_line_walk_enter(LbLineWalk *w, LbShifts *s, lxb_dom_element_t *owner)
{
    lxb_dom_element_t *x = owner;
    size_t k = 0, common = 0, opened = 0;

    /* A text's wrapper is the innermost box holding it; its box parent holds it in turn. */
    if (lb_is_text_wrapper(owner)) {
        w->chain_cap = w->chain_cap ? w->chain_cap : 8;
        w->chain = lexbor_realloc(w->chain, w->chain_cap * sizeof *w->chain);
        CHECK(w->chain != NULL, "out of memory listing the inline boxes holding one line box item");
        w->chain[k++] = owner;
        x = lb_box_parent(owner);
    }
    for (; css_computed_display_is(x, CSS_KEYWORD_INLINE); x = lb_box_parent(x)) {
        if (k == w->chain_cap) {
            w->chain_cap = w->chain_cap ? w->chain_cap * 2 : 8;
            w->chain = lexbor_realloc(w->chain, w->chain_cap * sizeof *w->chain);
            CHECK(w->chain != NULL, "out of memory listing the inline boxes holding one line box item");
        }
        w->chain[k++] = x;
    }
    DCHECK(x == w->style,
           "the inline boxes holding a line box item end at an element that is not the container establishing "
           "the inline formatting context, so the item's alignment context and the line's root inline box are "
           "two boxes");
    while (common < w->depth && common < k && w->frames[common].el == w->chain[k - 1 - common]) common++;
    while (w->depth > common) lb_line_walk_close(w, s);
    for (; common < k; common++, opened++) lb_line_walk_open(w, s, w->chain[k - 1 - common]);
    return opened;
}

/* The used lengths `lb_line_walk_item` reads of item `i`'s box through `lb_has_nonzero_box_edges`, asked: its
   margins and paddings on both axes. False ("not yet") when one was deferred. */
static bool lb_line_walk_item_ask(const TextRunMeasure *m, size_t i)
{
    lxb_dom_element_t *box = text_run_measure_item_style(m, i);

    if (text_run_measure_item_is_float(m, i) || text_run_measure_item_is_placeholder(m, i) ||
        text_run_measure_item_is_text(m, i) || text_run_measure_item_is_atomic(m, i) ||
        text_run_measure_item_is_forced_break(m, i) || text_run_measure_item_is_break_opportunity(m, i) ||
        lb_is_text_wrapper(box))
        return true;
    return used_value_margins_ask(box, false) && used_value_margins_ask(box, true) &&
           used_value_surround_ask(box, false) && used_value_surround_ask(box, true);
}

/* CSS 2.2 §10.8.1 leaves the content area of a box in several fonts open. Where its `line-height` is `normal` each of them has the
   leading of its own metrics, as Blink's InlineBoxState::AccumulateUsedFonts has it. `box` is open and holds character `i`. */
static void lb_line_walk_face(LbLineWalk *w, const TextRunMeasure *m, size_t i, lxb_dom_element_t *box)
{
    const FontId face = text_run_measure_item_face(m, i);
    CssPx a, d, lh;

    if (w->faced == box && w->face == face) return;
    w->faced = box;
    w->face = face;
    if (face == css_first_available_font(box) || css_computed_line_height(box).kind != CSS_LINE_HEIGHT_NORMAL) return;
    css_face_line_metrics(box, face, text_run_measure_item_font_size(m, i), &a, &d, &lh);
    lb_take(w->depth > 0 ? &w->frames[w->depth - 1].m : &w->out, lb_leading_extent(a, d, lh));
}

static size_t lb_line_walk_item(LbLineWalk *w, const TextRunMeasure *m, LbShifts *s)
{
    size_t i = w->i++, derived = 0;
    lxb_dom_element_t *box = text_run_measure_item_style(m, i);
    bool text = text_run_measure_item_is_text(m, i);
    bool kept = text && text_run_measure_item_is_kept_text(m, i);
    bool brk = text_run_measure_item_is_forced_break(m, i);
    bool wbr = text_run_measure_item_is_break_opportunity(m, i);
    bool atom = text_run_measure_item_is_atomic(m, i);

    DCHECK(i < w->line.to, "CSS 2.2 §10.8's walk over one line box took an item past the line's end");
    /* A float is beside the line box, not on it, and a placeholder is out of flow: no extent, and neither makes
       the line exist. */
    if (text_run_measure_item_is_float(m, i) || text_run_measure_item_is_placeholder(m, i)) return 0;
    /* §10.8's step 1 has a semicolon: "for replaced elements, inline-block elements, and inline-table
       elements, this is the height of their margin box; for inline boxes, this is their 'line-height'." An
       atomic item's box is on the first side and is measured into its parent's frame; every other item's box
       is on the second, its frame's strut. */
    derived += lb_line_walk_enter(w, s, atom ? lb_box_parent(box) : box);
    if (atom) {
        lb_line_walk_place(w, s, box, lb_line_walk_slot(w, s, box), lb_atomic_aligned_extent(box),
                           lb_line_relative(box));
        derived++;
    }
    if (kept) lb_line_walk_face(w, m, i, box);
    /* The box-edges test runs last because `lb_has_nonzero_box_edges` reads used values, which crash for box
       types this engine does not lay out; asking it of a box an earlier conjunct answered for would turn a
       measured line into an abort. */
    if (text ? kept : atom || wbr || (!brk && !lb_is_text_wrapper(box) && lb_has_nonzero_box_edges(box)))
        w->exists = true;
    if (brk) w->breaks++;
    /* An atomic inline renders, so a line can end with one; that keeps the last conjunct from reading a forced
       break through a following image, though LB5 `LF !` already makes that unreachable. */
    if (kept || brk || atom) w->last_rendering = i;
    return derived;
}

/* Whether some line box of measured run `m` exists for CSS 2.2 §9.4.2, decided over the content alone: the union
   over the run of `lb_line_walk_item`'s test and `lb_line_walk_end`'s forced-break conjunct (a forced break ends
   its line, so it is that line's last rendering item). A float or a placeholder makes no line exist. */
static bool lb_run_has_line_box(const TextRunMeasure *m)
{
    size_t i;

    for (i = 0; i < m->count; i++) {
        if (text_run_measure_item_is_float(m, i) || text_run_measure_item_is_placeholder(m, i)) continue;
        if (text_run_measure_item_is_text(m, i)) {
            if (text_run_measure_item_is_kept_text(m, i)) return true;
            continue;
        }
        if (text_run_measure_item_is_atomic(m, i) || text_run_measure_item_is_forced_break(m, i) ||
            text_run_measure_item_is_break_opportunity(m, i) || lb_has_nonzero_box_edges(text_run_measure_item_style(m, i)))
            return true;
    }
    return false;
}

/* Closes the line: every open box is aligned, then each box's rise above the line's baseline is its own plus its
   parent's, its parent's entry being earlier. `v` receives the line's extent, whether it exists, and its range of
   entries; its `top` is the caller's. */
static void lb_line_walk_end(LbLineWalk *w, const TextRunMeasure *m, LbShifts *s, LbLineFacts *v)
{
    size_t breaks = w->breaks, last_rendering = w->last_rendering, k;
    TextRunLine line = w->line;
    bool *exists = &v->exists;

    DCHECK(lb_line_walk_done(w), "CSS 2.2 §10.8's walk over one line box was closed before its last item");
    while (w->depth > 0) lb_line_walk_close(w, s);
    lb_line_walk_settle(w, s, LB_SHIFT_ROOT, &w->out);
    DCHECK(w->npend == 0, "a line-relative box on a line box was left unplaced when the line closed");
    for (k = w->shift_from; k < s->n; k++)
        s->v[k].abs = s->v[k].parent == LB_SHIFT_ROOT ? s->v[k].rel
                                                       : css_px_add(s->v[k].rel, s->v[s->v[k].parent].abs);
    v->shift_from = w->shift_from;
    v->shift_to = s->n;
    *exists = w->exists;
    DCHECK(breaks <= 1,
           "CSS 2.2 §9.4.2's fill put TWO forced line breaks on ONE line box. [UAX14] LB5 \"Treat CR followed "
           "by LF, as well as CR, LF, and NL, as hard line breaks\" ends with `LF !`, which makes the boundary "
           "after each of them MANDATORY — so the fill closes the line at the first and the second opens the "
           "next one, and two on a line is the fill and the break pass disagreeing about where a mandatory "
           "action is");
    /* §9.4.2's last conjunct. `last_rendering` is `line.to` exactly when the line holds nothing that renders,
       which is the empty-inline-box case the box-edges test above already answered. */
    if (last_rendering < line.to && text_run_measure_item_is_forced_break(m, last_rendering)) *exists = true;
    v->e = w->out;
}

/* CSS 2.2 §9.4.2's "The width of a line box is determined by a containing block", stated or derived (see
   line_box.h's `LineBoxAvailableWidth`). Constructors rather than literals, so an unstated width's `px` is a
   zero no reader is meant to take, as `line_box_content_height`'s baselines are when no line box exists. */
LineBoxAvailableWidth line_box_available_width_derived(void)
{
    LineBoxAvailableWidth w;

    w.stated = false;
    w.px = css_px(0.0);
    return w;
}

LineBoxAvailableWidth line_box_available_width_stated(CssPx px)
{
    LineBoxAvailableWidth w;

    /* Every producer of this number has floored it (css-flexbox-1 §9.7 "Resolving Flexible Lengths" floors
       "its content-box size at zero", css-sizing-3 §3.3 "Box Edges for Sizing: the box-sizing property" floors
       the `border-box` conversion "(as the inner size of a box cannot be negative)"), so a negative is a lost
       operand. It is asserted here, at its origin, because the fill reads the value only for a run with a
       break position, so a check there would be silent for single-line runs and name the wrong site. */
    DCHECKF(px.px >= 0.0,
            "CSS 2.2 §9.4.2's line box width was stated as %g CSS pixels. \"The width of a line box is "
            "determined by a containing block and the presence of floats\", and a containing block's content "
            "box is an inner size that cannot be negative — css-sizing-3 §3.3 \"Box Edges for Sizing: the "
            "box-sizing property\" floors its own conversion \"(as the inner size of a box cannot be "
            "negative)\" and css-flexbox-1 §9.7 \"Resolving Flexible Lengths\" floors \"its content-box size "
            "at zero\" — so this is a derivation that lost an operand and not a declaration",
            px.px);
    w.stated = true;
    w.px = px;
    return w;
}

/* The one read of that value, apart from the fill so the derived arm stays lazy (line_box.h: CSS 2.1 §10.3
   is not run over `style` for a run with no break position in it). A derived width is `style`'s used content
   width, whose percentage or `auto` resolves up §10.1's containing block chain, so it is asked over that
   chain: false ("not yet") leaves `*out` unwritten and the deferred question on the current job. */
static bool lb_available_width_ask(lxb_dom_element_t *style, LineBoxAvailableWidth avail, CssPx *out)
{
    if (!avail.stated) return used_value_content_ask(style, false, out);
    *out = avail.px;
    return true;
}

/* ---- §9.4.2's content, collected and distributed — the half every answer below shares ----------------------
   One collection and one fill per question, shared by every answer, for core/layout/text_run.h's reason: the
   fill is a function of where [UAX14] says the run may break, so two collections could disagree about which
   line a box is on. The collection is core/layout/inline_run_walk.h's walk held between steps and, inside a
   text node, its character position. The caller owes the measurement exactly one
   `text_run_measure_release`, because the collection must live as long as the `TextRunLine`s index it. */
typedef struct {
    TextRunMeasure *m;
    lxb_dom_element_t *style;
    BlockFlowRun run;
    InlineRunWalk walk;
    bool in_text;
    TextRunText text;
} LbCollect;

static void lb_collect_begin(LbCollect *k, TextRunMeasure *m, lxb_dom_element_t *style, BlockFlowRun run)
{
    /* §9.4.2's content is collected before any of it is measured, because [UAX14]'s rules read past the
       boundary they decide (core/layout/text_run.h). */
    text_run_measure_init(m);
    k->m = m;
    k->style = style;
    k->run = run;
    k->in_text = false;
    inline_run_walk_begin(&k->walk, style, run);
}

/* A collection abandoned inside a commit, back at its start. */
static void lb_collect_restart(void *held)
{
    LbCollect *k = held;
    lxb_dom_element_t *style = k->style;
    BlockFlowRun run = k->run;

    inline_run_walk_release(&k->walk);
    text_run_measure_finish_begin(k->m);
    text_run_measure_release(k->m);
    lb_collect_begin(k, k->m, style, run);
}

static bool lb_collect_done(const LbCollect *k)
{
    return k->walk.done && !k->in_text;
}

/* One step of the walk: a character of the text node it is in, one child, or the end of a box. Answers the
   items it took, at least one, so a walk over content that adds no item still spends; or zero for a child that
   is not ready, which the walk still names. */
static size_t lb_collect_step(LbCollect *k)
{
    TextRunMeasure *m = k->m;
    size_t before = m->count;
    lxb_dom_element_t *parent;
    lxb_dom_node_t *node = NULL;
    LayoutJobCommit commit;
    LbChildNext kind;
    BoxTreeChild c;

    DCHECK(!lb_collect_done(k), "an inline formatting context's collection was stepped after it ended");
    if (k->in_text) {
        layout_job_commit_begin(&commit, lb_collect_restart, k);
        text_run_measure_text_step(m, &k->text);
        k->in_text = !text_run_measure_text_done(&k->text);
        layout_job_commit_end(&commit);
        return m->count > before ? m->count - before : 1;
    }
    switch (inline_run_walk_next(&k->walk, &parent, &c)) {
    case INLINE_RUN_END:
        return 1;
    case INLINE_RUN_CLOSE: {
        /* The box's closing edge is on this run's last line. */
        CssPx edge = used_inline_box_edge_px(parent, true);

        layout_job_commit_begin(&commit, lb_collect_restart, k);
        text_run_measure_add_box_edge(m, parent, edge);
        inline_run_walk_take(&k->walk, NULL);
        layout_job_commit_end(&commit);
        return 1;
    }
    case INLINE_RUN_CHILD:
        break;
    }
    kind = lb_child(m, parent, c, &node);
    if (kind == LB_CHILD_NOT_YET) return 0;
    /* Whatever `lb_child` adds is its last act, after its reads. */
    layout_job_commit_begin(&commit, lb_collect_restart, k);
    switch (kind) {
    case LB_CHILD_NOT_YET:
        break;
    case LB_CHILD_PLACED:
        inline_run_walk_take(&k->walk, NULL);
        break;
    case LB_CHILD_TEXT:
        inline_run_walk_take(&k->walk, NULL);
        text_run_measure_text_begin(m, node, &k->text);
        k->in_text = !text_run_measure_text_done(&k->text);
        break;
    case LB_CHILD_SEQUENCE: {
        size_t len = 0;
        lxb_dom_element_t *own = lxb_dom_interface_element(node);
        const lxb_char_t *d = box_tree_text(own, &len);

        inline_run_walk_take(&k->walk, NULL);
        text_run_measure_chars_begin(m, own, d, len, &k->text);
        k->in_text = !text_run_measure_text_done(&k->text);
        break;
    }
    case LB_CHILD_INLINE_BOX:
        inline_run_walk_take(&k->walk, lxb_dom_interface_element(node));
        break;
    }
    layout_job_commit_end(&commit);
    return m->count > before ? m->count - before : 1;
}

/* Close the collected content: the walk's end, and the checks over the whole of it. */
static void lb_collect_end(LbCollect *k, lxb_dom_element_t *style, BlockFlowRun run)
{
    DCHECK(lb_collect_done(k), "an inline formatting context's collection was closed before its walk ended");
    DCHECK(k->walk.end == run.end, "an inline formatting context's collection was closed over another run");
    inline_run_walk_end(&k->walk);
    text_run_measure_finish_begin(k->m);
    /* CSS 2.2 §9.5's floats reach these line boxes through the fill's bands (`lb_fill_bands_ask`), and a float
       inside the run is refused by `lb_child`. */
}

static char *lb_line_alignment(lxb_dom_element_t *style, bool last);

/* The distribution begun at §9.4.2's width, once css-sizing-3 §2.1's walk has answered whether the run splits.
   False ("not yet") when that width was deferred, leaving `d` unbegun. */
static bool lb_fill_distribute_begin_ask(TextRunFill *d, TextRunMeasure *m, lxb_dom_element_t *style, BlockFlowRun run,
                                         LineBoxAvailableWidth avail)
{
    CssPx available = css_px(0.0);
    LayoutJobCommit commit;
    const CssTextIndent indent = image_fallback_text_indent(style);
    const bool first = block_flow_run_is_first(style, run);
    char *last = lb_line_alignment(style, true);
    const bool justifies = strcmp(last, "justify") == 0;

    free(last);
    /* §9.4.2: "The width of a line box is determined by a containing block and the presence of floats". This
       is the first line box's width with no float beside it, the establishing container's content box, which a
       banded fill then narrows line by line (`lb_fill_band`); `avail` names it: `style` answers
       for §9.2.1.1's anonymous block box, whose non-inherited properties "have their initial value" so
       §10.3.3's equation with six zero terms gives it the parent's content width, and a caller states it for
       css-flexbox-1 §4 "Flex Items"' anonymous block container flex item, whose width is css-flexbox-1 §9.7
       "Resolving Flexible Lengths"'.
       It is derived only where it is an operand: §9.4.2's overflow sentence makes a run with no break position
       one line box at every width, and for many containers (`<div><span></span></div>`) the layout that
       derivation runs is one `used_value.c` may crash for. The fill asserts the theorem. A percentage indent and a
       last line that is justified are the other operands of it. */
    if ((text_run_measure_splits(m) || indent.length.kind != CSS_LENGTH_ABSOLUTE || justifies) &&
        !lb_available_width_ask(style, avail, &available))
        return false;
    layout_job_commit_begin(&commit, NULL, NULL);
    text_run_measure_set_indent(m, indent, first, available);
    text_run_fill_begin(d, m, available);
    layout_job_commit_end(&commit);
    return true;
}

/* ---- one fill per layout job -------------------------------------------------------------------------------
   A fill, with the per-line facts every reduction reads, is held by the current layout job's record
   (`layout_job_line_boxes`) for the job's lifetime, so a container's line boxes are laid out once per job however
   many of its descendants, passes and reductions ask. The key is every operand the fill reads besides the tree
   and the cascade: `style`, the run's two bounds, and the stated width (a derived width is `style`'s own used
   content width, so it adds nothing). No baseline pass is an operand: both baselines come out of one reduction.
   The tree and the cascade are constant for the job's lifetime (core/layout/layout_job.h's validity argument).
   Every ask and reader is made under a drive or an entered job, so a record is always held (asserted). The
   asks take the fill and its extents; a reader asserts they did. */

/* Where a fill stands. Its lines are complete at LB_FILL_LINES; the extents and the block-axis span are walks over
   them, taken when a reader asks. */
typedef enum {
    LB_FILL_COLLECT = 0,  /* the content's collection */
    LB_FILL_WALK,         /* [UAX14]'s pass and css-sizing-3 §2.1's walk over the code point positions */
    LB_FILL_DISTRIBUTE,   /* CSS 2.2 §9.4.2's distribution */
    LB_FILL_WRAP,         /* css-text-4 §5.4's `balance` or `pretty` over its lines */
    LB_FILL_JUSTIFY,      /* the expansion of the lines css-text-4 §7.1's `justify` fills */
    LB_FILL_CHECK,        /* a dev build's second derivation of the lines, compared line for line */
    LB_FILL_LINES
} LbFillPhase;

/* Whether the block-axis span of `line_box_content_span_ask` is untaken, part-taken or held. */
typedef enum { LB_SPAN_NONE = 0, LB_SPAN_PART, LB_SPAN_DONE } LbSpanState;

/* A fill and the walks over it that a resting drive takes one item at a time, each holding its place: the
   distribution in `dist`, the extents (`extents` lines written into `partial`, the open one in `walk`, `top` the
   stacking position at it) and the span (`span`). The key is held so a
   step needs no caller to restate it. */
/* What of a fill is computed once and paid for apart (core/layout/layout_cost.h): its phases up to the measurement and up to
   its lines, the three walks over them, and where each line is aligned. */
typedef enum { LB_COST_MEASURE = 0, LB_COST_LINES, LB_COST_ATOMICS, LB_COST_EXTENTS, LB_COST_SPAN, LB_COST_ALIGN, LB_COST_N } LbCost;

/* An inline box a walk over a line is inside: the item it begins at there, `opens` where that is its opening edge, the walk's two
   counts of items then, how far its baseline rises above the line's, and `moved` where it or a box around it is translated on the
   line (CSS 2.2 §9.4.3). */
typedef struct {
    lxb_dom_element_t *el;
    size_t from, some, by_line;
    CssPx  abs;
    bool   opens, moved;
} LbOpenBox;

/* The walk that finds where the boxes on the lines reach, held between two steps of it: its line and item, the line's next baseline
   shift, and the boxes it is inside. Of the open line, how far the text's boxes and the inline boxes reach from its baseline,
   `whole` where the text's reach all of the line box. Then the extremes: of the text, with the first and the last whole line apart,
   whose tops only descend; and of the inline boxes on each axis, where they pass what the text and the lines reach. `some` and
   `by_line` count the items that take room (core/layout/text_run.h), and `known` holds larger ones found before: alike lines
   compare the same lengths. */
typedef struct {
    LbSpanState state;
    size_t      line, item, shift;
    LbOpenBox  *open;
    size_t      n, cap, some, by_line;
    struct { CssPx a, b, out; } known[8];
    unsigned    next_known;
    lxb_dom_element_t *text_of;   /* whose text was taken last on the line, or NULL */
    LbExtent    text, boxes;
    bool        any_text, any_box, whole;
    size_t      first, last;      /* SIZE_MAX for no whole line */
    CssPx       text_lo, text_hi, lo[2], hi[2];
    bool        any[2];
} LbSpan;

typedef struct LbFill {
    LayoutCostNode cost[LB_COST_N];
    SizingReads    reads;      /* what its parts asked of the sizing context (core/layout/sizing_context.h) */
    TextRunMeasure m;
    LbCollect      col;        /* live while `phase` is LB_FILL_COLLECT */
    TextRunFill    dist;       /* live while `phase` is LB_FILL_DISTRIBUTE */
    LineBreakStrategy *wrap;   /* owned, while `phase` is LB_FILL_WRAP and it holds the lines */
    TextRunJustifyWalk justify;   /* over line `justified`, live where `justifying` */
    size_t         justified;
    bool           justifying;
    LbFillPhase    phase;
    lxb_dom_element_t *style;
    BlockFlowRun   run;
    LineBoxAvailableWidth avail;
    TextRunLine   *lines;
    size_t         n;
    TextRunVisualLine *visual; /* one per line, placed when it is first read; `left` NULL before that */
    LbLineFacts   *facts;      /* one per line, published once every one is written */
    LbLineFacts   *partial;
    size_t         extents;
    size_t         atomics;    /* items below this have had their atomic inline's walks answered */
    bool           walking;
    bool           closing;    /* line `extents` is walked and its waiting floats are being placed */
    LbLineWalk     walk;
    LbShifts       shifts;     /* every line's boxes, each line's range in its facts */
    CssPx          top;
    LbSpan         span;
    CssPx         *align;      /* css-text-4 §7.1's offset of each line, where `aligned` */
    bool           aligned;
    /* CSS 2.2 §9.5's shortening: the placed margin boxes of the context's floats before this run (`bands_n`), the
       run's line box top and its establishing box's left content edge in the context root's frame, that box's
       content width, and per line the band's left edge (from the content edge) and width. `bands` false is a
       run no float precedes, every line the content box's width. */
    bool           bands, bands_asked;
    bool           escape_resolved;   /* the bands resolved the margins escaping to this run (block_flow.h) */
    size_t         banded;     /* lines whose band is set: the open line's is set once the line before it closes */
    size_t         inner;      /* the open line's placed floats before the first one that follows content, or SIZE_MAX */
    FlowFloatBox  *bands_v;
    size_t         bands_n, bands_cap;
    /* The run's own floats: the next item to look at for one, and those waiting for the open line to close
       because they did not fit beside its content. */
    size_t         float_next;
    lxb_dom_element_t **waiting;
    size_t         waiting_n;
    CssPx          origin_top, origin_left, content_w;
    CssPx         *line_left, *line_w;
    bool           checks;     /* a dev build re-derives this fill; false for that re-derivation */
    bool           second;     /* it is that re-derivation, which no path pays for */
    struct LbFill *check;      /* the re-derivation, from LB_FILL_CHECK until its extents are compared */
} LbFill;

/* `fill` NULL is a paid key: the job completed this fill on its path and a shed released it (line_box_record_shed). The nodes of its
   parts say which were whole, and each of those is made again when it is asked (lb_part_pull). */
typedef struct LbEntry {
    lxb_dom_element_t *style;   /* NULL is empty; nothing is removed, so there are no tombstones */
    unsigned           v;       /* a key has an entry, numbered from 0, for each way its fill found the sizing context */
    lxb_dom_node_t    *after, *end;
    bool               stated;
    double             px;      /* the stated width; 0 when not `stated` */
    LbFill            *fill;    /* owned, allocated apart so a consumer's pointer survives the table's growth */
    LayoutCostNode     paid_cost[LB_COST_N];
    SizingReads        paid_reads;
} LbEntry;

/* A fill at the start of its lines, its content collected and measured. */
static void lb_lines_init(LbFill *f)
{
    f->wrap = NULL;
    f->justified = 0;
    f->justifying = false;
    f->lines = NULL;
    f->n = 0;
    f->visual = NULL;
    f->facts = NULL;
    f->partial = NULL;
    f->extents = 0;
    f->atomics = 0;
    f->walking = false;
    f->closing = false;
    f->walk.frames = NULL;
    f->walk.frames_cap = 0;
    f->walk.depth = 0;
    f->walk.chain = NULL;
    f->walk.chain_cap = 0;
    f->walk.pend = NULL;
    f->walk.npend = 0;
    f->walk.pend_cap = 0;
    f->shifts.v = NULL;
    f->shifts.n = 0;
    f->shifts.cap = 0;
    f->top = css_px(0.0);
    memset(&f->span, 0, sizeof f->span);
    f->align = NULL;
    f->aligned = false;
    f->bands = false;
    f->bands_asked = false;
    f->escape_resolved = false;
    f->banded = 0;
    f->inner = SIZE_MAX;
    f->bands_cap = 0;
    f->float_next = 0;
    f->waiting = NULL;
    f->waiting_n = 0;
    f->bands_v = NULL;
    f->bands_n = 0;
    f->line_left = NULL;
    f->line_w = NULL;
    f->check = NULL;
}

/* A fill at the start of its collection; every step after this is `lb_fill_lines_pull`'s. */
static void lb_fill_init(LbFill *f, lxb_dom_element_t *style, BlockFlowRun run, LineBoxAvailableWidth avail,
                         bool checks)
{
    f->style = style;
    f->run = run;
    f->avail = avail;
    f->checks = checks;
    f->second = !checks;
    memset(f->cost, 0, sizeof f->cost);
    f->reads = 0;
    lb_lines_init(f);
    lb_collect_begin(&f->col, &f->m, style, run);
    f->phase = LB_FILL_COLLECT;
}

static void lb_fill_release(LbFill *f);

/* Releases what a fill holds past its measurement, and leaves the fields dangling. */
static void lb_lines_release(LbFill *f)
{
    if (f->phase == LB_FILL_DISTRIBUTE) text_run_fill_release(&f->dist);
    if (f->wrap != NULL) line_break_strategy_release(f->wrap);
    free(f->wrap);
    for (size_t i = 0; f->visual != NULL && i < f->n; i++)
        if (f->visual[i].left != NULL) text_run_visual_line_release(&f->visual[i]);
    free(f->visual);
    free(f->lines);
    free(f->facts);
    free(f->partial);
    free(f->span.open);
    free(f->align);
    free(f->bands_v);
    free(f->waiting);
    free(f->line_left);
    free(f->line_w);
    free(f->walk.frames);
    free(f->walk.chain);
    free(f->walk.pend);
    free(f->shifts.v);
    if (f->check != NULL) {
        lb_fill_release(f->check);
        free(f->check);
    }
}

static void lb_fill_release(LbFill *f)
{
    if (f->phase == LB_FILL_COLLECT) {
        /* An abandoned collection is closed so the measurement can be released. */
        inline_run_walk_release(&f->col.walk);
        text_run_measure_finish_begin(&f->m);
    }
    lb_lines_release(f);
    text_run_measure_release(&f->m);
}

/* A fill abandoned inside a commit, back at its collection's start. */
static void lb_fill_restart(void *held)
{
    LbFill *f = held;
    lxb_dom_element_t *style = f->style;
    BlockFlowRun run = f->run;
    LineBoxAvailableWidth avail = f->avail;
    bool checks = f->checks, second = f->second;
    LayoutCostNode cost[LB_COST_N];
    const SizingReads reads = f->reads;

    memcpy(cost, f->cost, sizeof cost);
    lb_fill_release(f);
    lb_fill_init(f, style, run, avail, checks);
    f->second = second;
    memcpy(f->cost, cost, sizeof cost);
    f->reads = reads;
}

/* One step's writes to fill `f`, after the step's last read (core/layout/layout_job.h's commit). */
#define LB_FILL_COMMIT(f, ...) do {                           \
    LayoutJobCommit commit_;                                  \
                                                              \
    layout_job_commit_begin(&commit_, lb_fill_restart, (f));  \
    __VA_ARGS__;                                              \
    layout_job_commit_end(&commit_);                          \
} while (0)

static CssPx lb_align_offset(lxb_dom_element_t *style, TextRunLine line, size_t index, size_t n, const CssPx *band);

/* §9.4.2's width of line box `i`: its band beside floats, the width its caller stated, or its box's content width. */
static CssPx lb_line_width(const LbFill *f, size_t i)
{
    if (f->bands) return f->line_w[i];
    return f->avail.stated ? f->avail.px : used_value_content_px(f->style, false);
}

static bool lb_fill_align_pull(LbFill *f);

/* css-text-4 §7.1's offset of line `i`. */
static CssPx lb_fill_align(LbFill *f, size_t i)
{
    DCHECK(i < f->n, "a line box's alignment was asked for a line the fill does not have");
    LAYOUT_READ(lb_fill_align_pull(f));
    return f->align[i];
}

static size_t lb_key_slot(lxb_dom_element_t *style, BlockFlowRun run, double px, unsigned v, size_t cap)
{
    uint64_t h = (uint64_t)(uintptr_t)style * 0x9E3779B97F4A7C15ull, bits;

    memcpy(&bits, &px, sizeof bits);
    h ^= (uint64_t)(uintptr_t)run.after * 0xC2B2AE3D27D4EB4Full;
    h ^= (uint64_t)(uintptr_t)run.end * 0x165667B19E3779F9ull;
    h ^= (bits + v) * 0x27D4EB2F165667C5ull;
    h ^= h >> 31;
    h *= 0xbf58476d1ce4e5b9ull;
    h ^= h >> 29;
    return (size_t)h & (cap - 1);
}

/* The slot entry `v` of `style`'s run at `avail` occupies, or the empty slot it would be inserted at. A stated width is
   compared by its bits, so the key is the number the fill was handed. */
static size_t lb_key_probe(const LbEntry *tab, size_t cap, lxb_dom_element_t *style, BlockFlowRun run,
                           bool stated, double px, unsigned v)
{
    size_t i = lb_key_slot(style, run, px, v, cap);

    while (tab[i].style != NULL &&
           (tab[i].style != style || tab[i].after != run.after || tab[i].end != run.end ||
            tab[i].v != v || tab[i].stated != stated || memcmp(&tab[i].px, &px, sizeof px) != 0))
        i = (i + 1) & (cap - 1);
    return i;
}

static void lb_record_grow(LineBoxRecord *r)
{
    size_t cap = r->cap != 0 ? r->cap * 2 : 64, i;
    LbEntry *tab = lexbor_calloc(cap, sizeof *tab);

    CHECK(tab != NULL, "the layout job's line box record could not grow");
    for (i = 0; i < r->cap; i++) {
        BlockFlowRun run;

        if (r->tab[i].style == NULL) continue;
        run.after = r->tab[i].after;
        run.end = r->tab[i].end;
        tab[lb_key_probe(tab, cap, r->tab[i].style, run, r->tab[i].stated, r->tab[i].px, r->tab[i].v)] = r->tab[i];
    }
    free(r->tab);
    r->tab = tab;
    r->cap = cap;
}

void line_box_record_release(LineBoxRecord *r)
{
    size_t i;

    DCHECKF(r->asks == r->served + r->built + r->resumed + r->deferred,
            "a layout job's line box record does not close: %lld asks against %lld served, %lld fills begun, "
            "%lld continued and %lld deferred; every ask has exactly one of the four outcomes, so a gap is a "
            "return between the ask and its outcome", r->asks, r->served, r->built, r->resumed, r->deferred);
    DCHECKF(r->built >= 0 && (size_t)r->built == r->used,
            "a layout job's line box record holds %zu entries after %lld fills; each fill records exactly one "
            "new key", r->used, r->built);
    for (i = 0; i < r->cap; i++) {
        if (r->tab[i].style == NULL || r->tab[i].fill == NULL) continue;
        lb_fill_release(r->tab[i].fill);
        free(r->tab[i].fill);
    }
    free(r->tab);
    memset(r, 0, sizeof *r);
}

/* A fill no walk stands inside: its lines are laid and its extents and span are untaken or taken whole, so what it
   holds is a function of its key and of how far those walks went. */
static bool lb_fill_complete(const LbFill *f)
{
    return f->phase == LB_FILL_LINES && !f->walking && !f->closing && f->partial == NULL &&
           f->span.state != LB_SPAN_PART;
}

void line_box_record_shed(LineBoxRecord *r)
{
    size_t i;

    for (i = 0; i < r->cap; i++) {
        LbEntry *e = &r->tab[i];

        if (e->style == NULL || e->fill == NULL) continue;
        if (!lb_fill_complete(e->fill)) {
            /* The answers its lines were derived from go with the job's, so a dev build has none to derive them from
               a second time. */
            e->fill->checks = false;
            continue;
        }
        memcpy(e->paid_cost, e->fill->cost, sizeof e->paid_cost);
        e->paid_reads = e->fill->reads;
        lb_fill_release(e->fill);
        free(e->fill);
        e->fill = NULL;
        METRIC_ADD(fills_shed, 1);
    }
}

#if APICLIENT_DEV
/* A held fill against its second derivation from the same key, which a dev build takes unpriced and without
   resting, so it retires the work a release build does: a key that omits an operand of the fill answers a second
   asker with the first asker's lines. */
static void lb_fill_compare_lines(const LbFill *held, const LbFill *fresh)
{
    char sbuf[160];
    size_t i;

    DCHECKF(fresh->n == held->n,
            "%s: a layout job holds a fill of %zu line boxes for a context that fills to %zu now, so the line "
            "box record's key omits an operand of the fill", box_subject(held->style, sbuf, sizeof sbuf),
            held->n, fresh->n);
    for (i = 0; i < fresh->n; i++)
        DCHECKF(fresh->lines[i].from == held->lines[i].from && fresh->lines[i].to == held->lines[i].to &&
                    layout_example_same(fresh->lines[i].size, held->lines[i].size),
                "%s, line box %zu: a layout job holds items [%zu, %zu) at %g px where a fresh fill puts "
                "[%zu, %zu) at %g px, so the line box record's key omits an operand of the fill",
                box_subject(held->style, sbuf, sizeof sbuf), i, held->lines[i].from, held->lines[i].to,
                held->lines[i].size.px, fresh->lines[i].from, fresh->lines[i].to, fresh->lines[i].size.px);
}

static void lb_fill_compare_facts(const LbFill *held, const LbFill *fresh)
{
    char sbuf[160];
    size_t i;

    for (i = 0; i < fresh->n; i++)
        DCHECKF(fresh->facts[i].exists == held->facts[i].exists &&
                    layout_example_same(fresh->facts[i].e.above, held->facts[i].e.above) &&
                    layout_example_same(fresh->facts[i].e.below, held->facts[i].e.below) &&
                    layout_example_same(fresh->facts[i].top, held->facts[i].top),
                "%s, line box %zu: a layout job holds CSS 2.2 §10.8's extent (%g above, %g below, top %g) "
                "where a fresh derivation gives (%g, %g, %g)", box_subject(held->style, sbuf, sizeof sbuf), i,
                held->facts[i].e.above.px, held->facts[i].e.below.px, held->facts[i].top.px,
                fresh->facts[i].e.above.px, fresh->facts[i].e.below.px, fresh->facts[i].top.px);
    DCHECKF(fresh->shifts.n == held->shifts.n,
            "%s: a layout job holds %zu inline box baseline shifts where a fresh derivation gives %zu",
            box_subject(held->style, sbuf, sizeof sbuf), held->shifts.n, fresh->shifts.n);
    for (i = 0; i < fresh->shifts.n; i++)
        DCHECKF(fresh->shifts.v[i].el == held->shifts.v[i].el &&
                    layout_example_same(fresh->shifts.v[i].abs, held->shifts.v[i].abs),
                "%s, inline box %zu: a layout job holds a baseline shift of %g where a fresh derivation gives %g",
                box_subject(held->style, sbuf, sizeof sbuf), i, held->shifts.v[i].abs.px,
                fresh->shifts.v[i].abs.px);
}
#endif

/* Whether an ask's next step fits the resting drive's allowance; outside one, or under a drive nested in a body,
   it always does. */
static bool lb_left(void)
{
    return !layout_job_allowance_spent();
}

/* The fill's lines: css-sizing-3 §2.1's walk, then §9.4.2's distribution, then a dev build's second derivation.
   False when the allowance ran out first, with every walk holding its place. */
/* CSS 2.2 §9.5: "the current and subsequent line boxes created next to the float are shortened as necessary to
   make room for the margin box of the float". The floats that reach this run's line boxes are those of its block
   formatting context that precede it in tree order: a float inside the run is refused by `lb_child`, and a later
   one sits at or below the line holding the box before it ("The outer top of an element's floating box may not be
   higher than the top of any line-box containing a box generated by an element earlier in the source document").
   They are placed, with the run's line box top the walk recorded. A stated width is a run sized outside a block
   formatting context's walk (a flex item's anonymous box, an intrinsic size), which no outer float reaches. False
   ("not yet") when a search or placement was deferred. */
static bool lb_fill_bands_ask(LbFill *f)
{
    lxb_dom_node_t *sn = lxb_dom_interface_node(f->style), *first = sn;
    lxb_dom_element_t **v, *after = f->run.after != NULL ? lxb_dom_interface_element(f->run.after) : NULL;
    CssPx top, unused;
    size_t n, i, k = 0, anchors = 0;
    char sbuf[160], fbuf[160];

    if (f->bands_asked) return true;
    for (i = 0; i < f->m.count; i++)
        if (text_run_measure_item_is_float(&f->m, i)) anchors++;
    if (f->avail.stated) {
        DCHECKF(anchors == 0, "%s: a float sits in a run of line boxes sized at a stated width, outside a block "
                "formatting context's walk. BUILD the float's placement in that box's own formatting context",
                box_subject(f->style, sbuf, sizeof sbuf));
        f->bands_asked = true;
        return true;
    }
    if (f->run.after != NULL && !box_tree_next_in_ask(f->run.after, sn, false)) return false;
    if (!block_flow_context_floats_ask(f->style, &v, &n)) return false;
    if (f->run.after != NULL) first = box_tree_next_in(f->run.after, sn, false);
    if (first != NULL) k = block_flow_floats_before(v, n, first);
    if (k == 0 && anchors == 0) {
        layout_job_scratch_free(v);
        f->bands_asked = true;
        return true;
    }
    if (!flow_placement_run_top_peek(f->style, after, &top)) {
        /* The walk of `style` records the top; a reader that reaches these line boxes first (a paint, a
           fragment's position) asks it, as a question of its own, and is asked again once it has run. */
        if (!block_flow_walk_ask(f->style)) {
            layout_job_scratch_free(v);
            return false;
        }
    }
    if (!flow_placement_run_top_peek(f->style, after, &top)) {
        DFAILF("%s: a float precedes or sits in this run of line boxes, and the walk recorded no top for the run's "
               "line boxes", box_subject(f->style, sbuf, sizeof sbuf));
        layout_job_scratch_free(v);
        f->bands_asked = true;
        return true;
    }
    for (i = 0; i < k; i++) {
        lxb_dom_element_t *fcb = block_flow_static_position_containing_block(v[i]);
        FlowFloatBox fb;
        lxb_dom_element_t *x;
        bool open = false;

        if (flow_placement_float_box_peek(v[i], &fb) || flow_placement_bfc_frame_peek(fcb, &unused)) continue;
        for (x = f->style; x != NULL; x = box_tree_parent(box_tree_child_of_node(lxb_dom_interface_node(x))))
            if (x == fcb) open = true;
        if (!open) continue;
        /* The edge is open because the margins escape to this run; an existing line box resolves them. */
        if (!f->escape_resolved && lb_run_has_line_box(&f->m) &&
            block_flow_escape_resolve_at_line_box(f->style, top)) {
            f->escape_resolved = true;
            continue;
        }
        DFAILF("%s's line boxes follow %s, whose containing block's top content edge is not resolved yet: the run "
               "holds no existing line box, or a box whose margin escapes to it has a `clear`. BUILD the float's "
               "placement deferred to where that edge resolves (CSS 2.2 §9.5.2's hypothetical position before "
               "the box's walk)", box_subject(f->style, sbuf, sizeof sbuf), box_subject(v[i], fbuf, sizeof fbuf));
        layout_job_scratch_free(v);
        f->bands_asked = true;
        return true;
    }
    if (f->bands_v == NULL) {
        f->bands_cap = k + anchors;
        LB_FILL_COMMIT(f, {
            f->bands_v = lexbor_malloc(f->bands_cap * sizeof *f->bands_v);
            f->waiting = lexbor_malloc((anchors + 1) * sizeof *f->waiting);
        });
        CHECK(f->bands_v != NULL && f->waiting != NULL, "out of memory holding the floats beside one run of line boxes");
    }
    for (i = 0; i < k; i++)
        if (!float_placement_ask(v[i], &f->bands_v[i])) {
            layout_job_scratch_free(v);
            return false;
        }
    layout_job_scratch_free(v);
    /* The content box's width the bands narrow, asked over §10.1's chain its percentage or `auto` reads, and
       the used lengths of the chain that places its left edge in the context root's frame. */
    if (!used_value_content_ask(f->style, false, &f->content_w) ||
        !float_placement_content_left_ask(f->style, block_flow_context_root(f->style)))
        return false;
    f->bands_n = k;
    f->origin_top = top;
    f->origin_left = float_placement_content_left(f->style, block_flow_context_root(f->style));
    LB_FILL_COMMIT(f, {
        f->line_left = lexbor_malloc((f->m.count + 1) * sizeof *f->line_left);
        f->line_w = lexbor_malloc((f->m.count + 1) * sizeof *f->line_w);
        f->partial = lexbor_malloc((f->m.count + 1) * sizeof *f->partial);
    });
    CHECK(f->line_left != NULL && f->line_w != NULL && f->partial != NULL,
          "out of memory holding the line bands of one run of line boxes");
    f->bands = true;
    f->bands_asked = true;
    return true;
}

/* The band of line `line`, whose top is `y` below the run's line box top: the content box's left and right edges
   narrowed by the floats beside that line. Named residual. Not covered: the band is taken at the line's top
   alone, so a float starting lower beside a line box does not shorten it. Next: the band over the line's own
   height, which the line's extent fixes only once its content is chosen. How its absence shows: content on a line
   reaching into a float that starts below the line's top. Answers the nearest bottom, below the run's line box
   top, of the floats beside the line. */
static CssPx lb_fill_band(LbFill *f, size_t line, CssPx y)
{
    CssPx left = f->origin_left, right = css_px_add(f->origin_left, f->content_w), next = css_px(0.0);

    (void)float_placement_band(f->bands_v, f->bands_n, css_px_add(f->origin_top, y), css_px(0.0), &left, &right,
                               &next);
    f->line_left[line] = css_px_sub(left, f->origin_left);
    f->line_w[line] = css_px_max(css_px_sub(right, left), css_px(0.0));
    return css_px_sub(next, f->origin_top);
}

/* CSS 2.2 §9.5: "If a shortened line box is too small to contain any content, then the line box is shifted
   downward (and its width recomputed) until either some content fits or there are no more floats present."
   Line `k`, standing at `f->top` with content `size` wide, moves to each nearest float bottom in turn. A float of the run
   before the content stays where it is. One inside its first piece narrows a line that is not moved for it, as in Chrome
   159.0.8154.112, where the content before it was already on that line. */
static void lb_fill_shift(LbFill *f, size_t k, CssPx size)
{
    char sbuf[160];
    CssPx next;

    if (text_run_fits(size, f->line_w[k]) || f->line_w[k].px >= f->content_w.px) return;
    if (f->inner != SIZE_MAX) {
        CssPx left = f->origin_left, right = css_px_add(f->origin_left, f->content_w), unused = css_px(0.0);

        if (!float_placement_band(f->bands_v, f->inner, css_px_add(f->origin_top, f->top), css_px(0.0), &left, &right,
                                  &unused))
            return;
        DFAILF("%s: a line box beside a float is too narrow for its first piece of content, which holds another "
               "float. BUILD CSS 2.2 §9.5's shift of the line box with the inner float placed again at its new top",
               box_subject(f->style, sbuf, sizeof sbuf));
    }
    for (next = lb_fill_band(f, k, f->top);
         !text_run_fits(size, f->line_w[k]) && f->line_w[k].px < f->content_w.px;
         next = lb_fill_band(f, k, f->top)) {
        DCHECK(next.px > f->top.px, "a float narrowing a line box ends at or above the line's top");
        f->top = next;
    }
}

/* Places float `fl` of the run from `y` below the run's line box top, and adds it to the floats the bands read. */
static bool lb_fill_place_float(LbFill *f, lxb_dom_element_t *fl, CssPx y)
{
    FlowFloatBox b;

    if (!float_placement_place_at(fl, css_px_add(f->origin_top, y), &b)) return false;
    DCHECK(f->bands_n < f->bands_cap, "a run placed more floats than it collected");
    f->bands_v[f->bands_n++] = b;
    return true;
}

/* The run's floats on line `k` before item `upto`, `line` holding that line's content so far (`closed` once the
   fill has closed it), each placed at the line it falls on. CSS 2.2 §9.5: "if there is a line box, the outer top
   of the floated box is aligned with the top of the current line box", when its margin box fits beside the content
   before it on that line, which then starts beside it; otherwise it waits and starts at the next line box's top.
   False ("not yet") when a measurement or placement was deferred; a float is passed only once it is placed or
   waiting. */
static bool lb_fill_floats_on_line(LbFill *f, size_t k, TextRunLine line, size_t upto, bool closed)
{
    char sbuf[160];

    for (; f->float_next < upto; f->float_next++) {
        size_t a = f->float_next;
        lxb_dom_element_t *fl;
        CssPx w, before;

        if (!text_run_measure_item_is_float(&f->m, a)) continue;
        fl = text_run_measure_item_style(&f->m, a);
        if (!float_placement_margin_width_ask(fl, &w)) return false;
        before = text_run_measure_line_offset(&f->m, line, a);
        if (f->waiting_n == 0 && before.px + w.px <= f->line_w[k].px) {
            if (before.px > text_run_measure_line_offset(&f->m, line, line.from).px && f->inner == SIZE_MAX)
                f->inner = f->bands_n;
            if (!lb_fill_place_float(f, fl, f->top)) return false;
            (void)lb_fill_band(f, k, f->top);
            /* A line the fill closed before reaching the float keeps its content, which must still fit. */
            DCHECKF(!closed || text_run_fits(line.size, f->line_w[k]),
                    "%s: a float placed beside a closed line box leaves too little room for the content after it "
                    "on that line. BUILD the line's break taken again at the narrowed width",
                    box_subject(f->style, sbuf, sizeof sbuf));
            if (!closed) text_run_fill_set_available(&f->dist, f->line_w[k]);
        } else {
            f->waiting[f->waiting_n++] = fl;
        }
    }
    return true;
}

/* With floats beside the run, each line box's extent is taken as the fill closes it, since it fixes where the
   next line box stands and so the band the fill fits that line to. One item per step, holding its place. */
static bool lb_fill_band_pull(LbFill *f)
{
    const TextRunLine *lines;
    size_t n = text_run_fill_lines(&f->dist, &lines);

    while (f->extents < n) {
        LbLineFacts *v = &f->partial[f->extents];

        if (!f->walking && !f->closing) {
            if (!lb_left()) return false;
            /* A step can close two lines (an overflow and then a forced break or the end of the text), so the
               second takes its band here, at its own top, from the line just walked. */
            if (f->banded <= f->extents) {
                (void)lb_fill_band(f, f->extents, f->top);
                f->banded = f->extents + 1;
                f->inner = SIZE_MAX;
            }
            /* A line a forced break closed at its first piece is shifted once its content is known. */
            lb_fill_shift(f, f->extents, lines[f->extents].size);
            if (!lb_fill_floats_on_line(f, f->extents, lines[f->extents], lines[f->extents].to, true)) return false;
            LB_FILL_COMMIT(f, {
                layout_job_line_metrics_charge(lb_line_walk_begin(&f->walk, f->style, lines[f->extents], &f->shifts));
                f->walking = true;
            });
            layout_job_line_items_charge(1);
        }
        while (!f->closing && !lb_line_walk_done(&f->walk)) {
            size_t i = f->walk.i;

            if (!lb_left() || !lb_line_walk_item_ask(&f->m, i)) return false;
            if (text_run_measure_item_is_atomic(&f->m, i) && !lb_atomic_ask(text_run_measure_item_style(&f->m, i)))
                return false;
            LB_FILL_COMMIT(f, layout_job_line_metrics_charge(lb_line_walk_item(&f->walk, &f->m, &f->shifts)));
            layout_job_line_items_charge(1);
        }
        /* The line closes once: a placement below that rests comes back here, past the walk, with its extent
           taken. */
        if (!f->closing) {
            LB_FILL_COMMIT(f, {
                lb_line_walk_end(&f->walk, &f->m, &f->shifts, v);
                v->top = f->top;
                if (v->exists) f->top = css_px_add(f->top, css_px_add(v->e.above, v->e.below));
                f->walking = false;
                f->closing = true;
            });
        }
        /* The floats that waited for this line start at the next one's top, in the order the run holds them. */
        while (f->waiting_n > 0) {
            if (!lb_fill_place_float(f, f->waiting[0], f->top)) return false;
            memmove(f->waiting, f->waiting + 1, (f->waiting_n - 1) * sizeof *f->waiting);
            f->waiting_n--;
        }
        f->closing = false;
        f->extents++;
    }
    if (!text_run_fill_done(&f->dist) && f->banded == n) {
        (void)lb_fill_band(f, n, f->top);
        f->banded = n + 1;
        f->inner = SIZE_MAX;
        text_run_fill_set_available(&f->dist, f->line_w[n]);
    }
    if (!text_run_fill_done(&f->dist)) {
        TextRunLine open;
        CssPx first;

        /* The open line's first piece overflowing its band moves the line down before the fill takes more. */
        if (text_run_fill_open_overflows(&f->dist, &f->m, &first)) {
            lb_fill_shift(f, n, first);
            text_run_fill_set_available(&f->dist, f->line_w[n]);
        }

        open.from = n == 0 ? 0 : lines[n - 1].to;
        open.to = text_run_fill_items_taken(&f->dist, &f->m);
        open.size = css_px(0.0);
        open.hyphenated = false;
        return lb_fill_floats_on_line(f, n, open, open.to, false);
    }
    /* The floats that waited past the run's last line start below it. */
    while (f->waiting_n > 0) {
        if (!lb_fill_place_float(f, f->waiting[0], f->top)) return false;
        memmove(f->waiting, f->waiting + 1, (f->waiting_n - 1) * sizeof *f->waiting);
        f->waiting_n--;
    }
    return true;
}

/* Part `part` of a fill does not stand after a write: it is at its start again, and so is every part computed from it. */
static void lb_part_begin_again(LbFill *f, LbCost part)
{
    LayoutCostNode cost[LB_COST_N];
    LayoutJobCommit commit;

    layout_job_commit_begin(&commit, NULL, NULL);
    switch (part) {
    case LB_COST_MEASURE:
        memcpy(cost, f->cost, sizeof cost);
        lb_fill_release(f);
        lb_fill_init(f, f->style, f->run, f->avail, true);
        memcpy(f->cost, cost, sizeof cost);
        break;
    case LB_COST_LINES:
        /* The collection a shed left at its start has no line. */
        if (f->phase > LB_FILL_WALK || f->bands_v != NULL) {
            lb_lines_release(f);
            lb_lines_init(f);
            f->phase = LB_FILL_WALK;
        }
        f->bands_asked = f->escape_resolved = false;
        break;
    case LB_COST_ATOMICS:
        f->atomics = 0;
        break;
    case LB_COST_EXTENTS:
        /* The extents of lines beside floats are their own (lb_fill_band_pull). */
        DCHECK(!f->bands, "a banded fill's extents were computed apart from its lines");
        if (f->check != NULL) {
            lb_fill_release(f->check);
            free(f->check);
            f->check = NULL;
        }
        free(f->facts);
        free(f->partial);
        f->facts = f->partial = NULL;
        f->extents = f->shifts.n = 0;
        f->walking = f->closing = false;
        f->top = css_px(0.0);
        break;
    case LB_COST_SPAN:
        f->span.state = LB_SPAN_NONE;
        break;
    case LB_COST_ALIGN:
        f->aligned = false;
        break;
    case LB_COST_N:
        break;
    }
    layout_job_commit_end(&commit);
    for (unsigned p = part; p < (part <= LB_COST_LINES ? LB_COST_N : part + 1); p++)
        if (f->cost[p] != 0) layout_cost_restart(f->cost[p]);
}

/* Whether it is told that part `part` of a fill stands after the writes since it was read last, and begun again where it does not.
   False ("not yet") when a question that decides it was deferred. */
static bool lb_part_told(LbFill *f, LbCost part, bool *stands)
{
    const LayoutCostStanding is =
        f->second || f->cost[part] == 0 ? LAYOUT_COST_STANDS : layout_cost_stands(f->cost[part], true);

    *stands = is == LAYOUT_COST_STANDS;
    if (is == LAYOUT_COST_STALE) lb_part_begin_again(f, part);
    return is != LAYOUT_COST_NOT_YET;
}

/* One of a fill's parts, computed by `steps` where it is not `whole`, and read. One a shed released is made again inside a
   residency span (core/timing/thread_work.h), on a drive nested at the ask that takes no allowance and computes what it defers, so
   the asker is served as the job's no-pressure twin was. A dev build's second derivation is no answer of its own. */
static bool lb_part_pull(LbFill *f, LbCost part, bool whole, bool (*steps)(LbFill *f))
{
    bool stands, done;

    if (f->second) return whole || steps(f);
    if (!lb_part_told(f, part, &stands)) return false;
    done = whole && stands;
    if (!done) {
        const bool paid = f->cost[part] != 0 && !layout_cost_is_open(f->cost[part]), span = paid && !thread_work_residency_open();
        SizingFrame frame;
        LayoutJobDrive d;

        if (f->cost[part] == 0) f->cost[part] = layout_cost_new(f->style);
        if (span) {
            thread_work_residency_begin();
            layout_job_drive_begin(&d);
        }
        layout_cost_open(f->cost[part]);
        sizing_frame_begin(&frame, &f->reads, false);
        while (!(done = steps(f)) && span) (void)block_flow_drive_deferred(&d);
        sizing_frame_end(&frame);
        layout_cost_close(f->cost[part], done);
        if (span) {
            layout_job_drive_end(&d);
            thread_work_residency_end();
        }
    }
    if (done && f->cost[part] != 0) layout_cost_read(f->cost[part]);
    return done;
}

/* The fill's collection and the measurement's finishing walk, which no float and no width reads: the content the
   line boxes are filled from. False ("not yet") as `lb_fill_lines_pull`. */
static bool lb_fill_measure_steps(LbFill *f)
{
    if (f->phase == LB_FILL_COLLECT) {
        while (!lb_collect_done(&f->col)) {
            size_t n;

            if (!lb_left()) return false;
            n = lb_collect_step(&f->col);
            if (n == 0) {
                DCHECK(!lb_left() || layout_job_deferred(),
                       "an atomic inline's operands answered \"not yet\" with the drive's allowance unspent and no "
                       "question deferred; their \"not yet\" is the allowance or a deferred question");
                return false;
            }
            layout_job_line_items_charge(n);
        }
        LB_FILL_COMMIT(f, {
            lb_collect_end(&f->col, f->style, f->run);
            f->phase = LB_FILL_WALK;
        });
    }
    if (f->phase == LB_FILL_WALK) {
        while (!text_run_measure_finish_done(&f->m)) {
            if (!lb_left()) return false;
            LB_FILL_COMMIT(f, text_run_measure_finish_step(&f->m));
            layout_job_line_items_charge(1);
        }
        if (!f->second) text_run_measure_cost_styles(&f->m);
    }
    return true;
}

/* The greedy lines go to the strategy the block's `text-wrap-style` names, where they are ones it chooses again.
   Named residual. Not covered: a run beside a float, where Blink's LineWidths gives the lines beside one simple float their own
   width. Next diff builds: the bands' widths in LineBreakWidths. Absence shows as: a `text-wrap: pretty` paragraph with a
   floated image in it ending in one short word where Chrome's does not. */
static void lb_fill_wrap_begin(LbFill *f)
{
    const CssKeyword style = css_computed_keyword(f->style, "text-wrap-style");
    size_t clamp = 0;
    char *align;

    if ((style != CSS_KEYWORD_BALANCE && style != CSS_KEYWORD_PRETTY) || f->bands || f->n < 2) return;
    if (line_clamp_is_container(f->style) && f->run.after == NULL) clamp = line_clamp_lines(f->style);
    align = css_computed_value(f->style, "text-align");
    f->wrap = lexbor_malloc(sizeof *f->wrap);
    CHECK(f->wrap != NULL, "out of memory choosing where one inline formatting context's lines end");
    line_break_strategy_begin(f->wrap, style == CSS_KEYWORD_BALANCE, strcmp(align, "justify") == 0,
                              css_font_size_px(f->style).px, clamp, f->dist.available, f->lines, f->n);
    f->lines = NULL;
    free(align);
}

/* Counts the places each line `justify` aligns may be expanded at, one item per step. False ("not yet") as below. */
static bool lb_fill_justify_pull(LbFill *f)
{
    while (f->justified < f->n) {
        TextRunLine *line = &f->lines[f->justified];

        if (!f->justifying) {
            char *kw = lb_line_alignment(f->style, line->forced || f->justified + 1 == f->n);
            const bool fills = strcmp(kw, "justify") == 0;

            free(kw);
            if (!fills) {
                f->justified++;
                continue;
            }
            text_run_justify_begin(&f->justify, &f->m, line);
            f->justifying = true;
        }
        if (!lb_left()) return false;
        LB_FILL_COMMIT(f, {
            CssPx room = css_px_sub(f->bands ? f->line_w[f->justified] : f->dist.available, line->size);

            if (text_run_justify_step(&f->justify, &f->m, line, room)) {
                f->justifying = false;
                f->justified++;
            }
        });
        layout_job_line_items_charge(1);
    }
    return true;
}

static bool lb_fill_measure_pull(LbFill *f)
{
    return lb_part_pull(f, LB_COST_MEASURE,
                        f->phase > LB_FILL_WALK || (f->phase == LB_FILL_WALK && text_run_measure_finish_done(&f->m)),
                        lb_fill_measure_steps);
}

static bool lb_fill_lines_pull(LbFill *f);
static bool lb_fill_extents_pull(LbFill *f);

static bool lb_fill_lines_steps(LbFill *f)
{
    if (!lb_fill_measure_pull(f)) return false;
    if (f->phase == LB_FILL_WALK) {
        if (!lb_fill_bands_ask(f)) return false;
        if (!lb_fill_distribute_begin_ask(&f->dist, &f->m, f->style, f->run, f->avail)) return false;
        if (f->bands) {
            (void)lb_fill_band(f, 0, css_px(0.0));
            f->banded = 1;
            f->inner = SIZE_MAX;
            if (!text_run_fill_done(&f->dist)) text_run_fill_set_available(&f->dist, f->line_w[0]);
        }
        f->phase = LB_FILL_DISTRIBUTE;
    }
    if (f->phase == LB_FILL_DISTRIBUTE) {
        for (;;) {
            if (f->bands && !lb_fill_band_pull(f)) return false;
            if (text_run_fill_done(&f->dist)) break;
            if (!lb_left()) return false;
            LB_FILL_COMMIT(f, text_run_fill_step(&f->dist, &f->m));
            layout_job_line_items_charge(1);
        }
        LB_FILL_COMMIT(f, {
            f->n = text_run_fill_end(&f->dist, &f->m, &f->lines);
            lb_fill_wrap_begin(f);
            f->phase = f->wrap != NULL ? LB_FILL_WRAP : LB_FILL_JUSTIFY;
        });
        if (f->bands) {
            DCHECK(f->extents == f->n, "a banded fill closed with a line box whose extent was not taken");
            f->facts = f->partial;
            f->partial = NULL;
#if APICLIENT_DEV
            if (f->escape_resolved) {
                size_t l;
                bool any = false;

                for (l = 0; l < f->n; l++) any = any || f->facts[l].exists;
                DCHECK(any, "a fill resolved the margins escaping to its run at an existing line box, and closed "
                       "with every line box one CSS 2.2 §9.4.2 treats as not existing");
            }
#endif
        }
        DCHECK(f->n == 0 || f->lines != NULL || f->wrap != NULL,
               "CSS 2.2 §9.4.2's fill reported line boxes and handed back none");
    }
    if (f->phase == LB_FILL_WRAP) {
        while (!line_break_strategy_done(f->wrap)) {
            if (!lb_left()) return false;
            LB_FILL_COMMIT(f, line_break_strategy_step(f->wrap, &f->m));
            layout_job_line_items_charge(1);
        }
        LB_FILL_COMMIT(f, {
            f->lines = line_break_strategy_end(f->wrap);
            line_break_strategy_release(f->wrap);
            free(f->wrap);
            f->wrap = NULL;
            f->phase = LB_FILL_JUSTIFY;
        });
    }
    if (f->phase == LB_FILL_JUSTIFY) {
        if (!lb_fill_justify_pull(f)) return false;
        f->phase = APICLIENT_DEV && f->checks ? LB_FILL_CHECK : LB_FILL_LINES;
    }
#if APICLIENT_DEV
    if (f->phase == LB_FILL_CHECK) {
        LayoutJobCommit commit;
        LayoutJobDrive d;
        bool done;

        DCHECK(f->check == NULL, "a fill reached its second derivation holding one");
        layout_job_commit_begin(&commit, lb_fill_restart, f);
        f->check = lexbor_malloc(sizeof *f->check);
        CHECK(f->check != NULL, "out of memory re-deriving one inline formatting context's line boxes");
        lb_fill_init(f->check, f->style, f->run, f->avail, false);
        /* Unpriced, and under a nested drive so it neither rests nor takes from the resting drive's allowance. */
        layout_job_drive_begin(&d);
        APICLIENT_UNPRICED_BLOCK { done = lb_fill_lines_pull(f->check); }
        layout_job_drive_end(&d);
        DCHECK(done, "a fill's second derivation deferred a question its first derivation, over the same key in "
                      "the same job, had answered; a rest here is one a release build does not take");
        lb_fill_compare_lines(f, f->check);
        f->phase = LB_FILL_LINES;
        layout_job_commit_end(&commit);
    }
#endif
    return true;
}

static bool lb_fill_lines_pull(LbFill *f)
{
    bool stands;

    /* The measurement first, since the lines are begun again with it. */
    return lb_part_told(f, LB_COST_MEASURE, &stands) &&
           lb_part_pull(f, LB_COST_LINES, f->phase == LB_FILL_LINES, lb_fill_lines_steps);
}

/* §10.8's extent of every line box and §9.4.2's stacking position of each ("line boxes are stacked with no
   vertical separation"; a zero-height line box advances by nothing), one item per step. Published only once
   complete, because every reduction that reads one line's reads all of them. A dev build's second derivation
   is walked to its own extents and compared, then released. */
static bool lb_fill_extents_steps(LbFill *f)
{
    DCHECK(f->phase == LB_FILL_LINES, "CSS 2.2 §10.8's line box extents were taken before the fill's lines");
    if (f->facts == NULL && f->n != 0) {
        if (f->partial == NULL) {
            LB_FILL_COMMIT(f, f->partial = lexbor_malloc(f->n * sizeof *f->partial));
            CHECK(f->partial != NULL,
                  "out of memory holding CSS 2.2 §10.8's line box extents for one inline formatting context");
        }
        while (f->extents < f->n) {
            LbLineFacts *v = &f->partial[f->extents];

            if (!f->walking) {
                if (!lb_left()) return false;
                LB_FILL_COMMIT(f, {
                    layout_job_line_metrics_charge(lb_line_walk_begin(&f->walk, f->style, f->lines[f->extents],
                                                                     &f->shifts));
                    f->walking = true;
                });
                layout_job_line_items_charge(1);
            }
            while (!lb_line_walk_done(&f->walk)) {
                if (!lb_left() || !lb_line_walk_item_ask(&f->m, f->walk.i)) return false;
                LB_FILL_COMMIT(f, layout_job_line_metrics_charge(lb_line_walk_item(&f->walk, &f->m, &f->shifts)));
                layout_job_line_items_charge(1);
            }
            LB_FILL_COMMIT(f, {
                lb_line_walk_end(&f->walk, &f->m, &f->shifts, v);
                v->top = f->top;
                if (v->exists) f->top = css_px_add(f->top, css_px_add(v->e.above, v->e.below));
                f->walking = false;
                f->extents++;
            });
        }
        f->facts = f->partial;
        f->partial = NULL;
    }
#if APICLIENT_DEV
    if (f->check != NULL) {
        LayoutJobCommit commit;
        LayoutJobDrive d;
        bool done;

        layout_job_commit_begin(&commit, lb_fill_restart, f);
        layout_job_drive_begin(&d);
        APICLIENT_UNPRICED_BLOCK { done = lb_fill_extents_pull(f->check); }
        layout_job_drive_end(&d);
        DCHECK(done, "a fill's second derivation of its extents deferred a question the first had answered; a "
                      "rest here is one a release build does not take");
        lb_fill_compare_facts(f, f->check);
        lb_fill_release(f->check);
        free(f->check);
        f->check = NULL;
        layout_job_commit_end(&commit);
    }
#endif
    return true;
}

static bool lb_fill_extents_pull(LbFill *f)
{
    return lb_part_pull(f, LB_COST_EXTENTS, (f->facts != NULL || f->n == 0) && f->check == NULL, lb_fill_extents_steps);
}

/* The atomic inlines among the fill's items, each asked for its walks. The scan holds its place in the fill, so each item is
   looked at once however often it rests; an atomic whose walk was deferred stays at the cursor and is asked again. */
static bool lb_fill_atomics_steps(LbFill *f)
{
    /* The item count is the partition's, which `text_run_fill_step` closes at the end of the collection. */
    const size_t upto = f->n == 0 ? 0 : f->lines[f->n - 1].to;

    while (f->atomics < upto) {
        size_t i = f->atomics;

        if (!lb_left()) {
            METRIC_ADD(fill_rests, 1);
            return false;
        }
        if (text_run_measure_item_is_atomic(&f->m, i) && !lb_atomic_ask(text_run_measure_item_style(&f->m, i)))
            return false;
        f->atomics++;
        layout_job_line_items_charge(1);
    }
    return true;
}

static bool lb_fill_atomics_pull(LbFill *f)
{
    return lb_part_pull(f, LB_COST_ATOMICS, f->n == 0 || f->atomics >= f->lines[f->n - 1].to, lb_fill_atomics_steps);
}

static bool lb_span_steps(LbFill *f);
static bool lb_span_pull(LbFill *f)
{
    return lb_part_pull(f, LB_COST_SPAN, f->span.state == LB_SPAN_DONE, lb_span_steps);
}

/* The paid fill of `e`, held again at its collection's start: its parts are made again as they are asked (lb_part_pull). The entry
   holds it before any of them is, since a nested ask can grow the table under `e`. */
static LbFill *lb_fill_rederive(LbEntry *e, lxb_dom_element_t *style, BlockFlowRun run, LineBoxAvailableWidth avail)
{
    LayoutJobCommit commit;
    LbFill *f;

    layout_job_commit_begin(&commit, NULL, NULL);
    f = lexbor_malloc(sizeof *f);
    CHECK(f != NULL, "out of memory re-deriving one inline formatting context's line boxes");
    lb_fill_init(f, style, run, avail, true);
    memcpy(f->cost, e->paid_cost, sizeof f->cost);
    f->reads = e->paid_reads;
    layout_job_commit_end(&commit);
    e->fill = f;
    METRIC_ADD(fills_rederived, 1);
    return f;
}

/* The fill of `style`'s run at `avail`, held by the current job's record and created on the first ask. NULL
   when it would be begun with the resting drive's allowance spent. */
static LbFill *lb_fill_of(lxb_dom_element_t *style, BlockFlowRun run, LineBoxAvailableWidth avail)
{
    LineBoxRecord *r = layout_job_line_boxes();
    double px = avail.stated ? avail.px.px : 0.0;
    LayoutJobCommit commit;
    unsigned v = 0;
    LbFill *f;
    size_t i;

    DCHECK(style != NULL, "CSS 2.2 §9.4.2's line boxes were asked for with no element");
    DCHECK(r != NULL,
           "CSS 2.2 §9.4.2's line boxes were asked with no layout job holding a record — no drive is open and no "
           "job is entered, and every ask and every reader is made under one (core/layout/layout_job.h)");
    r->asks++;
    /* A fill begun in another context goes on here where this one answers what it has asked alike. */
    for (; r->cap != 0; v++) {
        LbEntry *e = &r->tab[lb_key_probe(r->tab, r->cap, style, run, avail.stated, px, v)];

        if (e->style == NULL) break;
        if (!sizing_reads_hold(e->fill != NULL ? e->fill->reads : e->paid_reads)) continue;
        f = e->fill != NULL ? e->fill : lb_fill_rederive(e, style, run, avail);
        if (f->phase == LB_FILL_LINES) r->served++;
        else                           r->resumed++;
        sizing_reads_read(f->reads);
        return f;
    }
    if (!lb_left()) {
        r->deferred++;
        return NULL;
    }
    layout_job_commit_begin(&commit, NULL, NULL);
    f = lexbor_malloc(sizeof *f);
    CHECK(f != NULL, "out of memory holding one inline formatting context's line boxes");
    lb_fill_init(f, style, run, avail, true);
    /* Recorded before its collection is taken, so a later ask continues it. */
    if (r->used * 2 >= r->cap) lb_record_grow(r);
    i = lb_key_probe(r->tab, r->cap, style, run, avail.stated, px, v);
    DCHECK(r->tab[i].style == NULL, "a line box record found its own key empty and then occupied in one ask");
    r->tab[i].style = style;
    r->tab[i].v = v;
    r->tab[i].after = run.after;
    r->tab[i].end = run.end;
    r->tab[i].stated = avail.stated;
    r->tab[i].px = px;
    r->tab[i].fill = f;
    r->used++;
    r->built++;
    layout_job_commit_end(&commit);
    return f;
}

/* A reader's fill, whose lines `line_box_atomics_ask` took for the same key. */
static LbFill *lb_layout(lxb_dom_element_t *style, BlockFlowRun run, LineBoxAvailableWidth avail)
{
    LbFill *f = lb_fill_of(style, run, avail);

    DCHECK(f != NULL && f->phase == LB_FILL_LINES,
           "a fill was read before `line_box_atomics_ask` took its lines for the same key");
    layout_cost_read(f->cost[LB_COST_LINES]);
    return f;
}

/* A reader's extents, which `line_box_extents_ask` took. */
static const LbLineFacts *lb_fill_facts(LbFill *f, lxb_dom_element_t *style)
{
    DCHECK(f->style == style, "a fill's extents were read under an element that is not the fill's own");
    DCHECK(f->facts != NULL || f->n == 0, "a fill's extents were read before `line_box_extents_ask` took them");
    layout_cost_read(f->cost[LB_COST_EXTENTS]);
    return f->facts;
}

/* How far the baseline of inline-level box `el` rises above line `line`'s baseline: zero for the container, whose
   root inline box the line's baseline is, else its entry on that line. */
static CssPx lb_line_shift(LbFill *f, size_t line, lxb_dom_element_t *el)
{
    const LbLineFacts *facts = lb_fill_facts(f, f->style);
    size_t k, found = 0;
    CssPx abs = css_px(0.0);

    DCHECK(line < f->n, "a baseline shift was asked of a line box the fill does not have");
    /* A text wrapper is on its box parent's baseline, and one element's texts can be several wrappers on a
       line. */
    if (lb_is_text_wrapper(el)) el = lb_box_parent(el);
    if (el == f->style) return abs;
    for (k = facts[line].shift_from; k < facts[line].shift_to; k++)
        if (f->shifts.v[k].el == el) {
            abs = f->shifts.v[k].abs;
            found++;
        }
    DCHECK(found == 1,
           "an inline-level box's baseline shift was asked of a line box it has no entry on, or more than one: CSS "
           "2.2 §10.8's walk opens one for every inline box holding an item of the line and every atomic inline on "
           "it, once, since a box's items are contiguous");
    return abs;
}

/* ---- §9.4.2's line boxes, reduced once ---------------------------------------------------------------------
   The two distances CSS 2.2 measures down one inline formatting context, and whether it has a line box at
   all, on one pass over one fill. §10.6.3's first bullet wants the bottom edge of the last line box and
   §10.8.1's `inline-block` arm that line box's baseline, a position inside it, so both are one running
   position read at two points of one loop; a second pass could put the baseline on a line the height did not
   count.
   §9.4.2's zero-height line box is skipped by both readings: a line that "must be treated as zero-height line
   boxes for the purposes of determining the positions of any elements inside of them, and must be treated as
   not existing for any other purpose" advances the stack by nothing and is not "the last line box", so `any`
   is §10.8.1's "no in-flow line boxes" answer, the fact §8.3.1 asks from the other side ("does not contain a
   line box"). The baselines are distances only when `any` is true; they are written on every path, and both
   callers read `any` first. */
static LbLines lb_reduce(lxb_dom_element_t *style, BlockFlowRun run, LineBoxAvailableWidth avail)
{
    LbFill *f = lb_layout(style, run, avail);
    const LbLineFacts *facts = lb_fill_facts(f, style);
    LbLines out;
    size_t i;

    out.height = css_px(0.0);
    out.first_baseline = css_px(0.0);
    out.last_baseline = css_px(0.0);
    out.any = false;
    for (i = 0; i < f->n; i++) {
        LbExtent e = facts[i].e;
        CssPx lh;

        if (!facts[i].exists) continue;
        lh = css_px_add(e.above, e.below);
        DCHECK(lh.px >= 0.0,
               "CSS 2.2 §10.8's step 3 produced a NEGATIVE height for one line box. It is \"the distance "
               "between the uppermost box top and the lowermost box bottom\", and every box on the line "
               "contributes `A' + D'` = its own `line-height`, which css-inline-3 §5.1 makes "
               "`<number [0,∞]>` / `<length-percentage [0,∞]>` and says outright that \"negative values are "
               "illegal\" — so a negative maximum is a declaration that should have been dropped by "
               "css-values-4 §5.1's range restriction reaching the arithmetic");
        DCHECKF(facts[i].top.px >= out.height.px,
                "a line box's top (%g px) is above the bottom of the one before it (%g px); §9.4.2's line boxes "
                "\"never overlap\"", facts[i].top.px, out.height.px);
        /* §10.8's step 3 measures a line box "between the uppermost box top and the lowermost box bottom", and
           `e.above` is the maximum `A'` across it, so its baseline is that far below its top. Overwritten by each
           existing line, so the last one's survives: §10.8.1's words, and the coordinate
           `line_box_inline_fragments` uses. */
        out.last_baseline = css_px_add(facts[i].top, e.above);
        /* The same coordinate kept for the first existing line: css-inline-3 §4.2.1's `first` arm and CSS 2.1
           §17.5.3 Table height algorithms' "the baseline of a cell is the baseline of the first in-flow line box
           in the cell". The test is `out.any`, not an index, because zero-height lines are `continue`d above, so
           line 0 of the fill need not exist. */
        if (!out.any) out.first_baseline = out.last_baseline;
        out.any = true;
        /* §10.6.3's distance to "the bottom edge of the last line box". §9.4.2 stacks line boxes "with no vertical
           separation (except as specified elsewhere)", and §9.5's shift below a float is that elsewhere, so the
           bottom is the line's own top plus its height rather than a sum of heights. */
        out.height = css_px_add(facts[i].top, lh);
    }
    return out;
}

bool line_box_atomics_ask(lxb_dom_element_t *style, BlockFlowRun run, LineBoxAvailableWidth avail)
{
    LbFill *f;

    f = lb_fill_of(style, run, avail);
    if (f == NULL || !lb_fill_lines_pull(f)) {
        METRIC_ADD(fill_rests, 1);
        return false;
    }
    return lb_fill_atomics_pull(f);
}

bool line_box_nth_line_ask(lxb_dom_element_t *style, BlockFlowRun run, LineBoxAvailableWidth avail, size_t nth,
                           size_t *n, size_t *line, CssPx *bottom)
{
    const LbLineFacts *facts;
    LbFill *f;

    if (!line_box_atomics_ask(style, run, avail) || !line_box_extents_ask(style, run, avail)) return false;
    f = lb_layout(style, run, avail);
    facts = lb_fill_facts(f, style);
    *n = 0;
    for (size_t i = 0; i < f->n; i++) {
        if (!facts[i].exists) continue;
        if ((*n)++ != nth) continue;
        *line = i;
        *bottom = css_px_add(facts[i].top, css_px_add(facts[i].e.above, facts[i].e.below));
    }
    return true;
}

bool line_box_run_has_line_box_ask(lxb_dom_element_t *style, BlockFlowRun run, LineBoxAvailableWidth avail,
                                   bool *out)
{
    LbFill *f = lb_fill_of(style, run, avail);

    if (f == NULL || !lb_fill_measure_pull(f)) {
        METRIC_ADD(fill_rests, 1);
        return false;
    }
    *out = lb_run_has_line_box(&f->m);
    return true;
}

bool line_box_extents_ask(lxb_dom_element_t *style, BlockFlowRun run, LineBoxAvailableWidth avail)
{
    LbFill *f = lb_fill_of(style, run, avail);
    bool ready;

    DCHECK(f != NULL && f->phase == LB_FILL_LINES,
           "CSS 2.2 §10.8's line box extents were asked before `line_box_atomics_ask` answered for the same key");
    ready = lb_fill_extents_pull(f);
    if (!ready) METRIC_ADD(fill_rests, 1);
    return ready;
}

CssPx line_box_content_height(lxb_dom_element_t *style, BlockFlowRun run, LineBoxAvailableWidth avail,
                              bool *any_line_box, CssPx *first_baseline, CssPx *last_baseline)
{
    LbLines r;

    DCHECK(first_baseline != NULL,
           "CSS 2.2 §9.4.2's line boxes were asked for with nowhere to report the FIRST one's baseline. It is "
           "not an optional out-parameter either: css-inline-3 §4.2.1 \"Alignment Baseline Source: the "
           "baseline-source longhand\" and CSS 2.1 §17.5.3 \"Table height algorithms\" both ask for it by "
           "name, and the reduction below computes it out of the same running position the height ends at — so "
           "declining it buys nothing and a caller holding a nullable one would be a second walk waiting to be "
           "written");
    DCHECK(any_line_box != NULL,
           "CSS 2.2 §9.4.2's line boxes were asked for with nowhere to report whether any of them exists — "
           "that is not an optional out-parameter, it is §8.3.1's own question");
    DCHECK(last_baseline != NULL,
           "CSS 2.2 §9.4.2's line boxes were asked for with nowhere to report the LAST one's baseline — that "
           "is not an optional out-parameter either, it is CSS 2.2 §10.8.1 \"Leading and half-leading\"'s own "
           "question about the same lines. The reduction below computes it whether or not anyone reads it, "
           "because it is the same running position §10.6.3's height ends at, so declining it buys nothing and "
           "a caller holding a nullable one would be a second walk waiting to be written");
    r = lb_reduce(style, run, avail);
    *any_line_box = r.any;
    /* With no line box, §10.6.3 has no last line box and the height is the zero the reduction started at; the
       caller learns from `any_line_box` that it is an absent line box rather than a measured zero, the
       distinction §8.3.1 needs. Both baselines are the same zero for the same reason. */
    *first_baseline = r.first_baseline;
    *last_baseline = r.last_baseline;
    /* Asserted: the first existing line's baseline is not below the last's. Each is the running position at its
       line plus that line's maximum `A'`, and the position advances by the previous line's maximum `A'` plus
       maximum `D'`. A `D'` may be negative (a `line-height` under the font's extent), so the order rests on
       §10.8.1's strut, which every line carries: the next baseline exceeds this one by at least the strut's
       `A' + D'`, its non-negative `line-height`. */
    DCHECK(!r.any || r.first_baseline.px <= r.last_baseline.px + 1e-9 * (1.0 + (r.last_baseline.px < 0.0 ?
                                                                               -r.last_baseline.px :
                                                                               r.last_baseline.px)),
           "CSS 2.2 §9.4.2 stacks line boxes \"with no vertical separation\" and they \"never overlap\", so the "
           "FIRST existing line box's baseline cannot sit BELOW the last one's — the two were read off one "
           "running position that only advances. A first above the last means the loop recorded them out of "
           "order, which would put css-inline-3 §4.2.1's `first` arm and CSS 2.1 §17.5.3's cell baseline on a "
           "line the height had not counted");
    return r.height;
}

/* ---- where the boxes on those line boxes reach ------------------------------------------------------------
   §9.4.2's distribution again, reduced to a span (line_box.h says why each axis is exact without a per-item
   position, and what the numbers may be read as).
   The inline axis needs no `lb_line_walk_item`, so it asks no used value of any box on the line: a line box
   §9.4.2 treats as not existing contains "no text, no preserved white space, no inline elements with non-zero
   margins, padding, or borders, and no other in-flow content", so its content takes no room, and a line whose
   content does reaches as far as its size. Calling `lb_line_walk_item` would read used values this component
   crashes for.
   Named residual. Not covered: a scroll container's reach to a negative `text-indent`, which Chrome 159.0.8154.112 adds
   to its scrollable overflow (`text-indent: -20px` in a 200px `overflow: auto` box scrolls to -20 and has a
   scrollWidth of 220). Next diff builds: the lower edge of that span and a scroll range that starts there. Absence
   shows as: such a box with no scroll bar and a scrollWidth equal to its clientWidth. */
static CssPx lb_line_reach(const TextRunMeasure *m, TextRunLine line)
{
    return text_run_measure_line_content(m, line).px == 0.0 ? css_px(0.0) : line.size;
}

static CssPx lb_widest_line(const TextRunMeasure *m, const TextRunLine *lines, size_t n)
{
    CssPx widest = css_px(0.0);
    size_t i;

    for (i = 0; i < n; i++) widest = css_px_max(widest, lb_line_reach(m, lines[i]));
    return widest;
}

bool line_box_content_span_ask(lxb_dom_element_t *style, BlockFlowRun run, LineBoxAvailableWidth avail,
                               bool vertical, CssPx *lo, CssPx *hi)
{
    LbFill *f;
    bool ready;

    DCHECK(lo != NULL && hi != NULL,
           "CSS 2.2 §9.4.2's line boxes were asked where their boxes reach with nowhere to report one of the "
           "two edges. They are two answers and not one: css-writing-modes-4 §6.2 \"Flow-relative Directions\" "
           "puts the ENDING edge of an axis at the lower coordinate for a `rtl` inline axis and at the higher "
           "one otherwise, and a caller that received only the far edge would have the wrong one half the time");
    f = lb_layout(style, run, avail);
    if (!vertical) {
        /* §9.4.2's inline axis: "In general, the left edge of a line box touches the left edge of its
           containing block and the right edge touches the right edge of its containing block", and css-text-4
           §7.1 "Text Alignment: the text-align shorthand": "if (after justification, if any) the inline contents
           of a line box are too long to fit within it, then the contents are start-aligned: any content that
           doesn't fit overflows the line box's end edge." So the one operand is the content box's start edge
           (line_box.h states the theorem). The content box's beginning corner seeds both edges, so a context
           with no line box reports a degenerate span there. It is inside the padding box (CSS 2 §8.1), CSSOM View
           §2's other operand, so the seed cannot invent an overflow. */
        CssPx widest = lb_widest_line(&f->m, f->lines, f->n);
        size_t i;

        *lo = css_px(0.0);
        *hi = css_px(0.0);
        /* CSS 2.2 §9.5's shortened line boxes start at their band's start edge, so each line reaches from there. */
        if (f->bands) {
            bool rtl = css_computed_keyword_is(style, "direction", CSS_KEYWORD_RTL);

            for (i = 0; i < f->n; i++) {
                CssPx end = css_px_add(f->line_left[i], f->line_w[i]);

                if (rtl) {
                    *lo = css_px_min(*lo, css_px_sub(end, lb_line_reach(&f->m, f->lines[i])));
                    *hi = css_px_max(*hi, end);
                } else {
                    *hi = css_px_max(*hi, css_px_add(f->line_left[i], lb_line_reach(&f->m, f->lines[i])));
                }
            }
            return true;
        }
        if (css_computed_keyword_is(style, "direction", CSS_KEYWORD_RTL)) {
            /* The start edge is line-right, so content grows toward the lower coordinate and the line box's
               right edge is the far one. Only this arm needs the line box's width, so the used content width is
               read here rather than beside the fill, where it would run CSS 2.1 §10.3 for every unbreakable run. */
            CssPx width = avail.px;

            if (!avail.stated && !used_value_content_ask(style, false, &width)) return false;

            *lo = css_px_min(*lo, css_px_sub(width, widest));
            *hi = css_px_max(*hi, width);
        } else {
            DCHECK(css_computed_keyword_is(style, "direction", CSS_KEYWORD_LTR),
                   "a computed `direction` is neither `ltr` nor `rtl`. css-writing-modes-4 §2.1 \"Specifying "
                   "Directionality: the direction property\" gives the property the `Value:` line "
                   "`ltr | rtl` and nothing else, so a third spelling is a declaration the cascade should have "
                   "refused — asserted rather than read as \"not rtl\", which would quietly mean `ltr`");
            *hi = css_px_max(*hi, widest);
        }
        return true;
    }
    ready = lb_span_pull(f);
    if (ready) {
        *lo = f->span.text_lo;
        *hi = f->span.text_hi;
    } else {
        METRIC_ADD(fill_rests, 1);
    }
    return ready;
}

/* ---- the alignment of one line box's content ----------------------------------------------------------------
   CSS 2.2 §9.4.2 hands the question over: "when the total width of the inline-level boxes on a line is less
   than the width of the line box containing them, their horizontal distribution within the line box is
   determined by the 'text-align' property", which this engine models as Chrome's longhand (see its lexbor
   registry row), beside css-text-4 §7.4 "Last Line Alignment: the text-align-last property". Every alignment
   citation here names css-text-4 explicitly, since the file's other citations are CSS 2.2's.
   css-text-4 §7.4's `auto` is a redirection: "if auto is specified, content on the affected line is aligned
   per text-align-all unless text-align-all is set to justify, in which case it is start-aligned", where
   `text-align` stands in for text-align-all. */

/* The alignment keyword for one line, resolved through css-text-4 §7.4's redirection; the caller frees it. `last` is a
   line §7.4 aligns: "the last line of a block or a line right before a forced line break". */
static char *lb_line_alignment(lxb_dom_element_t *style, bool last)
{
    char *all = lb_computed(style, "text-align");

    if (!last) return all;
    {
        char *lastv = lb_computed(style, "text-align-last");

        if (strcmp(lastv, "auto") != 0) { free(all); return lastv; }
        free(lastv);
        /* css-text-4 §7.4's `auto`, second half: "unless text-align-all is set to justify, in which case it is
           start-aligned", so a justified block does not justify its last line (`justify-all` exists for that). */
        if (strcmp(all, "justify") == 0) { free(all); return lb_strdup("start"); }
        return all;
    }
}

/* css-text-4 §7.1's partition of line `index`: whether its content goes to the line-left edge or is centered, and whether
   the context is `rtl`. A justified line that had nothing to expand is start-aligned, as in Chrome 159.0.8154.112. */
static void lb_align_partition(lxb_dom_element_t *style, TextRunLine line, size_t index, size_t n, bool *to_left,
                               bool *centered, bool *rtl_out)
{
    char *kw = lb_line_alignment(style, line.forced || index + 1 == n);
    bool rtl = css_computed_keyword_is(style, "direction", CSS_KEYWORD_RTL);

    if (!rtl)
        DCHECK(css_computed_keyword_is(style, "direction", CSS_KEYWORD_LTR),
               "a computed `direction` is neither `ltr` nor `rtl`. css-writing-modes-4 §2.1 \"Specifying "
               "Directionality: the direction property\" gives the property the `Value:` line `ltr | rtl` and "
               "nothing else, so a third spelling is a declaration the cascade should have refused — asserted "
               "rather than read as \"not rtl\", which would quietly mean `ltr` and put this line's content at "
               "the wrong edge of its line box");
    /* css-text-4 §7.1 "Text Alignment: the text-align shorthand"'s distributing values. `left` and `right` are
       line-relative ("in vertical writing modes, this can be either the physical top or bottom, depending on
       writing-mode"), and both callers run `lb_require_horizontal_tb` before their fill: `line_box_text` on
       the establishing container, `line_box_inline_fragments` on that container and on the box asked about
       (css-writing-modes-4 §7.3 "Orthogonal Flows"' pair). */
    /* Chrome's `-webkit-left`, `-webkit-right` and `-webkit-center` align a line's content as `left`, `right`
       and `center` do; core/layout/flow_position.c places block-level children by them. */
    *centered = strcmp(kw, "center") == 0 || strcmp(kw, "-webkit-center") == 0;
    if (strcmp(kw, "left") == 0 || strcmp(kw, "-webkit-left") == 0) *to_left = true;
    else if (strcmp(kw, "right") == 0 || strcmp(kw, "-webkit-right") == 0) *to_left = false;
    /* css-writing-modes-4 §6.2 "Flow-relative Directions": the inline-start side of an `ltr` inline axis is its
       line-left one and of an `rtl` one its line-right, so `start` is the left edge exactly when the direction
       is `ltr` and `end` is its mirror. */
    else if (strcmp(kw, "start") == 0 || strcmp(kw, "justify") == 0) *to_left = !rtl;
    else if (strcmp(kw, "end") == 0) *to_left = rtl;
    else {
        DCHECK(*centered,
               "`text-align` answered a computed value this partition has no arm for. Its registry row's "
               "keywords are start, end, left, right, center, justify and five -webkit- ones, whose computed "
               "value resolves -webkit-auto and -webkit-match-parent away, and css-text-4 §7.4 adds only "
               "`auto`, which lb_line_alignment redirects; taking an unknown one as `center` would move every "
               "line of the document");
        *to_left = false;
    }
    free(kw);
    *rtl_out = rtl;
}

/* Whether line `index`'s offset reads the line box's width: not for content at the line-left edge of an `ltr`
   context, nor for a line its expansion fills. */
static bool lb_align_reads_width(lxb_dom_element_t *style, TextRunLine line, size_t index, size_t n)
{
    bool to_left, centered, rtl;

    if (line.opportunities > 0) return false;
    lb_align_partition(style, line, index, n, &to_left, &centered, &rtl);
    return !(to_left && !centered && !rtl);
}

/* Where `line`'s content begins inside its line box: the distance from the line box's left edge to the
   content's left edge, in CSS pixels. §9.4.2 gives the line box the containing block's width ("in general, the
   left edge of a line box touches the left edge of its containing block and the right edge touches the right
   edge of its containing block"), which is `style`'s content box, for §9.2.1.1's anonymous block box too (as
   `lb_fill` derives). The width is derived only where it is an operand: a `start`-aligned `ltr` line begins at
   the left edge whatever the width, and the layout that derivation runs may crash in `used_value.c`.
   §7.1's overflow sentence applies before the alignment: "if (after justification, if any) the inline contents
   of a line box are too long to fit within it, then the contents are start-aligned: any content that doesn't
   fit overflows the line box's end edge", which is also what makes the skip sound. */
static CssPx lb_align_offset(lxb_dom_element_t *style, TextRunLine line, size_t index, size_t n, const CssPx *band)
{
    bool to_left, centered, rtl;
    CssPx width, slack;

    if (line.opportunities > 0) return css_px(0.0);
    lb_align_partition(style, line, index, n, &to_left, &centered, &rtl);
    /* The line-left edge of an `ltr` context needs no width, so the initial `start` places without running
       §10.3 over the establishing box. An `rtl` context aligning line-left is not skipped: §7.1's overflow
       sentence start-aligns a too-long line, which under `rtl` is the line-right edge. */
    if (to_left && !centered && !rtl) return css_px(0.0);
    width = band != NULL ? *band : used_value_content_px(style, false);
    slack = css_px_sub(width, line.size);
    /* §7.1's overflow sentence. A negative slack is a line "too long to fit within it", and its contents are
       start-aligned whatever the property said. */
    if (slack.px < 0.0) return rtl ? slack : css_px(0.0);
    /* Blink halves a LayoutUnit, which drops the half of an odd 1/64 px. */
    if (centered)
        return css_px_atom_enclosed("Blink LayoutUnit / 2: floor(slack * 32) / 64", css_px_scale(slack, 0.5), -1.0 / 64.0, 0.0,
                                    floor(slack.px * 32.0) / 64.0);
    return to_left ? css_px(0.0) : slack;
}

/* Every line's offset, at once: a line beside a float or of a stated width reads that one, and any other the establishing box's
   content width where it is an operand. */
static bool lb_fill_align_steps(LbFill *f)
{
    CssPx width;
    size_t i;

    for (i = 0; i < f->n && !f->bands && !f->avail.stated; i++) {
        if (!lb_align_reads_width(f->style, f->lines[i], i, f->n)) continue;
        if (!used_value_content_ask(f->style, false, &width)) return false;
        break;
    }
    if (f->align == NULL && f->n != 0) {
        LB_FILL_COMMIT(f, f->align = lexbor_malloc(f->n * sizeof *f->align));
        CHECK(f->align != NULL, "out of memory holding css-text-4 §7.1's line offsets for one inline formatting context");
    }
    for (i = 0; i < f->n; i++)
        f->align[i] = f->bands ? css_px_add(f->line_left[i], lb_align_offset(f->style, f->lines[i], i, f->n, &f->line_w[i]))
                               : lb_align_offset(f->style, f->lines[i], i, f->n, f->avail.stated ? &f->avail.px : NULL);
    f->aligned = true;
    return true;
}

static bool lb_fill_align_pull(LbFill *f) { return lb_part_pull(f, LB_COST_ALIGN, f->aligned, lb_fill_align_steps); }

/* The offsets of the lines of the fill of `run`, whose extents are answered, asked. False ("not yet") when the width they read was
   deferred. */
static bool lb_aligns_ask(lxb_dom_element_t *style, BlockFlowRun run, LineBoxAvailableWidth avail)
{
    return lb_fill_align_pull(lb_layout(style, run, avail));
}

/* ---- CSS 2.1 §E.2's "the text" — the placed characters of one formatting context ---------------------------
   line_box.h gives the frame, why a baseline rather than a top edge, and why advances ride as positions. This
   is a third reduction over `lb_fill`'s one pass, written beside the other two rather than in the painter,
   since a second collection of one context could disagree about where the run breaks. */

/* The array grows by doubling and an allocation failure is a `CHECK` (the out-of-memory floor): a dropped
   character is a word rendered without it, indistinguishable downstream from collapsed white space. */
static LineBoxGlyph *lb_glyphs_room(LineBoxGlyph *v, size_t n, size_t *cap)
{
    LineBoxGlyph *grown;

    if (n < *cap) return v;
    *cap = *cap ? *cap * 2 : 16;
    grown = lexbor_realloc(v, *cap * sizeof *grown);
    CHECK(grown != NULL, "out of memory placing CSS 2.1 §E.2 \"Painting order\"'s step 7.2.1 text. There is "
                         "one entry per character css-text-3 §4.1.1's Phase I left on the line boxes of one "
                         "inline formatting context, so a failure here is the physical floor");
    return grown;
}

/* Line `i` of a complete fill in visual order, placed once for every reader, as Blink holds a line's fragment items: the
   hit test, the scrolling area, a box's fragments and the paint each read every line. Its walk is one over items the
   fill charged. */
static const TextRunVisualLine *lb_visual_line(LbFill *f, size_t i)
{
    LayoutJobCommit commit;

    DCHECK(f->phase == LB_FILL_LINES && i < f->n, "a line was read in visual order before its fill was whole: a line still "
                                                  "being justified has other advances");
    if (f->visual != NULL && f->visual[i].left != NULL) return &f->visual[i];
    layout_job_commit_begin(&commit, NULL, NULL);
    if (f->visual == NULL) {
        f->visual = calloc(f->n, sizeof *f->visual);
        CHECK(f->visual != NULL, "out of memory holding a fill's lines in visual order");
    }
    text_run_visual_line_begin(&f->visual[i], &f->m, f->lines[i]);
    layout_job_commit_end(&commit);
    return &f->visual[i];
}

/* The visual extent of items `[lo, hi)` of line `i` once it is reordered (text_run.h's TextRunVisualLine): the
   leftmost and rightmost edges of their extents, distances from the line box's start edge. An empty range is
   a position, the edge item `lo` begins at in its own direction: its left edge, or its right edge where it is
   laid right to left (the line's end where `lo` is `line.to`).
   Named residual. Not covered: CSSOM View §6's one rectangle per box fragment where reordering leaves a box's
   items apart on the line (Blink's InlineLayoutStateStack::UpdateBoxDataFragmentRange), and a culled inline's
   one rectangle per item. Next diff builds: the visual runs of a box's items as its fragments. Absence shows as:
   getClientRects() answering one rectangle where Chrome answers several. */
static void lb_visual_extent(LbFill *f, size_t i, size_t lo, size_t hi, CssPx *left, CssPx *right)
{
    const TextRunVisualLine *vis = lb_visual_line(f, i);
    const TextRunLine line = f->lines[i];
    size_t j;

    DCHECK(line.from <= lo && lo <= hi && hi <= line.to, "a visual extent was asked of items off its line");
    *left = lo == hi && lo < line.to && text_run_visual_line_rtl(vis, lo) ? text_run_visual_line_right(vis, lo)
                                                                         : text_run_visual_line_left(vis, lo);
    *right = lo == hi ? *left : text_run_visual_line_right(vis, hi - 1);
    for (j = lo; vis->reordered && j < hi; j++) {
        if (text_run_visual_line_left(vis, j).px < left->px) *left = text_run_visual_line_left(vis, j);
        if (text_run_visual_line_right(vis, j).px > right->px) *right = text_run_visual_line_right(vis, j);
    }
}

/* §9.4.2's block axis is a maximum over the boxes, not the stack's bottom: a line box's edges include the strut, and CSSOM View §2's
   extreme is over "the element's descendants' boxes", of which the strut ("we call that imaginary box a 'strut'") is not one. A
   container whose `line-height` exceeds its content's has line boxes taller than anything in them.
   The boxes are taken by the line, from its baseline, so that a page of alike lines orders a few lengths and not one a text run:
   the anonymous inline boxes around the text, which have no element to be reached through, and the border boxes of the inline
   boxes. An atomic inline has a place and an extent of its own (core/layout/scrolling_area.c). */
static bool lb_span_same(CssPx a, CssPx b) { return a.px == b.px && a.env == b.env && a.form == b.form; }

/* css_px_max. The order of two lengths over different facts is named by both, which costs more than all else here. */
static CssPx lb_span_max(LbSpan *s, CssPx a, CssPx b)
{
    const unsigned n = sizeof s->known / sizeof s->known[0];
    CssPx out;

    if (lb_span_same(a, b)) return a;
    for (unsigned i = 0; i < n; i++)
        if (s->known[i].a.form != NULL && lb_span_same(s->known[i].a, a) && lb_span_same(s->known[i].b, b)) return s->known[i].out;
    out = css_px_max(a, b);
    s->known[s->next_known].a = a;
    s->known[s->next_known].b = b;
    s->known[s->next_known].out = out;
    s->next_known = (s->next_known + 1) % n;
    return out;
}

static LbExtent lb_span_wider(LbSpan *s, LbExtent a, LbExtent b)
{
    a.above = lb_span_max(s, a.above, b.above);
    a.below = lb_span_max(s, a.below, b.below);
    return a;
}

static void lb_span_reach(LbSpan *a, int axis, CssPx lo, CssPx hi)
{
    a->lo[axis] = a->any[axis] ? css_px_min(a->lo[axis], lo) : lo;
    a->hi[axis] = a->any[axis] ? css_px_max(a->hi[axis], hi) : hi;
    a->any[axis] = true;
}

/* Takes inline box `b`, which ends at item `hi` of the open line, with its closing edge there where `closes`. A box with no area
   reaches nowhere. On the inline axis one is within its line's own reach but for a negative margin. */
static void lb_span_box(LbFill *f, const LbOpenBox *b, size_t hi, bool closes)
{
    LbSpan *a = &f->span;
    CssPx left, right, lead = css_px(0.0), trail = css_px(0.0), align;
    LbExtent e;
    bool out;

    if (b->moved) return;
    if (b->opens) lead = used_value_px(b->el, "margin-left");
    if (closes) trail = used_value_px(b->el, "margin-right");
    out = lead.px < 0.0 || trail.px < 0.0;
    if (out || a->some == b->some) {
        if (a->by_line == b->by_line && lead.px == 0.0 && trail.px == 0.0) return;
        lb_visual_extent(f, a->line, b->from, hi, &left, &right);
        if (!(right.px - left.px - lead.px - trail.px > 0.0)) return;
    }
    e.above = css_px_add(css_px_add(css_font_ascent_px(b->el), b->abs),
                         css_px_add(lb_border_px(b->el, "top"), used_value_px(b->el, "padding-top")));
    e.below = css_px_add(css_px_sub(css_font_descent_px(b->el), b->abs),
                         css_px_add(lb_border_px(b->el, "bottom"), used_value_px(b->el, "padding-bottom")));
    if (!(e.above.px + e.below.px > 0.0)) return;
    if (out) {
        align = lb_fill_align(f, a->line);
        lb_span_reach(a, 0, css_px_add(align, css_px_add(left, lead)), css_px_add(align, css_px_sub(right, trail)));
    }
    a->boxes = a->any_box ? lb_span_wider(a, a->boxes, e) : e;
    a->any_box = true;
}

/* The next baseline shift of the open line that is `el`'s: a line's are in the order its boxes open, as this walk meets them. */
static CssPx lb_span_shift(LbFill *f, const LbLineFacts *facts, lxb_dom_element_t *el)
{
    size_t k = f->span.shift;

    while (k < facts->shift_to && f->shifts.v[k].el != el) k++;
    DCHECK(k < facts->shift_to, "an inline box on a line has no baseline shift there after those of the boxes opened before it");
    if (k >= facts->shift_to) return css_px(0.0);
    f->span.shift = k + 1;
    return f->shifts.v[k].abs;
}

static void lb_span_open(LbFill *f, lxb_dom_element_t *el, size_t from, bool opens)
{
    LbSpan *a = &f->span;

    if (a->n == a->cap) {
        a->cap = a->cap != 0 ? a->cap * 2 : 8;
        a->open = lexbor_realloc(a->open, a->cap * sizeof *a->open);
        CHECK(a->open != NULL, "out of memory holding the inline boxes a line box walk is inside");
    }
    a->open[a->n] = (LbOpenBox){ .el = el, .from = from, .some = a->some, .by_line = a->by_line, .abs = css_px(0.0), .opens = opens,
                                 .moved = (a->n != 0 && a->open[a->n - 1].moved) || line_box_inline_is_moved(el) };
    a->n++;
}

bool line_box_inline_is_moved(lxb_dom_element_t *el)
{
    return css_computed_keyword_is(el, "position", CSS_KEYWORD_RELATIVE) || css_computed_keyword_is(el, "position", CSS_KEYWORD_STICKY);
}

/* The walk's start: inside the inline boxes the run begins in, which the block-level box before it breaks (§9.2.1.1). */
static void lb_span_begin(LbFill *f)
{
    LbSpan *a = &f->span;
    LbOpenBox t;

    a->state = LB_SPAN_PART;
    a->line = a->item = a->shift = a->n = 0;
    a->some = a->by_line = 0;
    a->any[0] = a->any[1] = false;
    a->first = a->last = SIZE_MAX;
    a->text_lo = a->text_hi = css_px(0.0);
    if (f->run.after == NULL) return;
    for (lxb_dom_element_t *p = box_tree_parent(box_tree_child_of_node(f->run.after)); p != NULL && p != f->style;
         p = box_tree_parent(box_tree_child_of_node(lxb_dom_interface_node(p))))
        lb_span_open(f, p, 0, false);
    for (size_t i = 0; i * 2 + 1 < a->n; i++) t = a->open[i], a->open[i] = a->open[a->n - 1 - i], a->open[a->n - 1 - i] = t;
    for (size_t i = 0; i < a->n; i++) a->open[i].moved = (i > 0 && a->open[i - 1].moved) || line_box_inline_is_moved(a->open[i].el);
}

static void lb_span_line_begin(LbFill *f, const LbLineFacts *facts)
{
    LbSpan *a = &f->span;

    a->item = f->lines[a->line].from;
    a->shift = facts->shift_from;
    a->text_of = NULL;
    a->any_text = a->any_box = a->whole = false;
    for (size_t k = 0; k < a->n; k++) {
        if (a->open[k].from < a->item)
            a->open[k].from = a->item, a->open[k].opens = false, a->open[k].some = a->some, a->open[k].by_line = a->by_line;
        if (facts->exists) a->open[k].abs = lb_span_shift(f, facts, a->open[k].el);
    }
}

/* The text of item `el`'s box: a run of items of one box on one line reaches one extent. A text wrapper is on its box parent's
   baseline, which is the innermost box the walk is inside. */
static void lb_span_text(LbFill *f, const LbLineFacts *facts, lxb_dom_element_t *el)
{
    LbSpan *a = &f->span;
    LbExtent e;

    if (a->whole || a->text_of == el) return;
    DCHECK((lb_is_text_wrapper(el) ? lb_box_parent(el) : el) == (a->n != 0 ? a->open[a->n - 1].el : f->style),
           "a text on a line is of another box than the innermost one the walk over the line is inside");
    e = lb_strut_extent(el);
    if (a->n != 0) e = lb_raised(e, a->open[a->n - 1].abs);
    layout_job_line_metrics_charge(1);
    a->text = a->any_text ? lb_span_wider(a, a->text, e) : e;
    a->text_of = el;
    a->any_text = true;
    a->whole = lb_span_same(a->text.above, facts->e.above) && lb_span_same(a->text.below, facts->e.below);
}

/* The open line is taken into the extremes. The inline boxes are on their own only where they pass the text's boxes. */
static void lb_span_line_end(LbFill *f, const LbLineFacts *facts)
{
    LbSpan *a = &f->span;
    const CssPx base = css_px_add(facts->top, facts->e.above);
    LbExtent all;

    if (a->any_box) {
        all = a->any_text ? lb_span_wider(a, a->text, a->boxes) : a->boxes;
        if (!a->any_text || !lb_span_same(all.above, a->text.above) || !lb_span_same(all.below, a->text.below))
            lb_span_reach(a, 1, css_px_sub(base, a->boxes.above), css_px_add(base, a->boxes.below));
    }
    if (a->whole) {
        if (a->first == SIZE_MAX) a->first = a->line;
        a->last = a->line;
    } else if (a->any_text) {
        a->text_lo = css_px_min(a->text_lo, css_px_sub(base, a->text.above));
        a->text_hi = css_px_max(a->text_hi, css_px_add(base, a->text.below));
    }
}

static void lb_span_count(LbFill *f, size_t j)
{
    const TextRunRoom room = text_run_measure_item_room(&f->m, j);

    if (room == TEXT_RUN_ROOM_SOME) f->span.some++;
    else if (room == TEXT_RUN_ROOM_BY_LINE) f->span.by_line++;
}

static bool lb_span_steps(LbFill *f)
{
    const LbLineFacts *facts = lb_fill_facts(f, f->style);
    LbSpan *a = &f->span;

    if (!lb_fill_align_pull(f)) return false;
    if (a->state == LB_SPAN_NONE) LB_FILL_COMMIT(f, lb_span_begin(f));
    for (; a->line < f->n; a->line++) {
        const TextRunLine line = f->lines[a->line];
        const bool exists = facts[a->line].exists;   /* a line that does not has no box with an area (CSS 2.2 §9.4.2) */

        if (a->item <= line.from) lb_span_line_begin(f, &facts[a->line]);
        for (; a->item < line.to; a->item++) {
            const size_t j = a->item;
            lxb_dom_element_t *el = text_run_measure_item_style(&f->m, j);

            if (!lb_left()) return false;
            layout_job_line_items_charge(1);
            if (text_run_measure_item_is_text(&f->m, j)) {
                if (exists) lb_span_text(f, &facts[a->line], el);
                lb_span_count(f, j);
            } else if (text_run_measure_item_is_forced_break(&f->m, j) || text_run_measure_item_is_break_opportunity(&f->m, j) ||
                       text_run_measure_item_is_atomic(&f->m, j) || text_run_measure_item_is_float(&f->m, j) ||
                       text_run_measure_item_is_placeholder(&f->m, j)) {
                lb_span_count(f, j);
            } else if (a->n == 0 || a->open[a->n - 1].el != el) {   /* an inline box's items are between its two edges */
                LB_FILL_COMMIT(f, lb_span_open(f, el, j, true));
                if (exists) a->open[a->n - 1].abs = lb_span_shift(f, &facts[a->line], el);
                lb_span_count(f, j);
            } else {
                lb_span_count(f, j);
                if (exists) lb_span_box(f, &a->open[a->n - 1], j + 1, true);
                a->n--;
            }
        }
        for (size_t k = 0; exists && k < a->n; k++) lb_span_box(f, &a->open[k], line.to, false);
        if (exists) lb_span_line_end(f, &facts[a->line]);
    }
    if (a->first != SIZE_MAX) {
        const LbLineFacts *top = &facts[a->first], *end = &facts[a->last];

        a->text_lo = css_px_min(a->text_lo, top->top);
        a->text_hi = css_px_max(a->text_hi, css_px_add(end->top, css_px_add(end->e.above, end->e.below)));
    }
    a->state = LB_SPAN_DONE;
    return true;
}

bool line_box_inline_areas_ask(lxb_dom_element_t *style, BlockFlowRun run, LineBoxAvailableWidth avail, bool vertical, bool *any,
                               CssPx *lo, CssPx *hi)
{
    LbFill *f = lb_layout(style, run, avail);

    if (!lb_span_pull(f)) {
        METRIC_ADD(fill_rests, 1);
        return false;
    }
    *any = f->span.any[vertical];
    if (*any) *lo = f->span.lo[vertical], *hi = f->span.hi[vertical];
    return true;
}

/* Whether a line of `style` that overflows is cut (line_box.h). Blink reads the property of a box that is no element from
   its parent, unless that is no block container, so the anonymous items of a flex or grid container and the anonymous
   cells of a table are never cut; and a text field that has the focus shows its text whole. */
static bool lb_cuts_overflow(lxb_dom_element_t *style, LineBoxAvailableWidth avail)
{
    char *v;
    bool clip;

    if (avail.stated) return false;
    v = lb_computed(style, "text-overflow");
    clip = strcmp(v, "clip") == 0;
    free(v);
    if (clip) return false;
    if (control_text_kind(style) != CONTROL_TEXT_NONE) return !control_text_has_focus(style);
    return !css_computed_keyword_is(style, "overflow-x", CSS_KEYWORD_VISIBLE);
}

bool line_box_text_ask(lxb_dom_element_t *style, BlockFlowRun run, LineBoxAvailableWidth avail)
{
    CssPx width;
    size_t line;
    bool cut = false;

    DCHECK(style != NULL, "CSS 2.1 §E.2's step 7.2.1 text was asked for with no establishing element");
    if (!line_box_atomics_ask(style, run, avail) || !line_box_extents_ask(style, run, avail)) return false;
    if (!avail.stated && !line_clamp_run_ask(style, run, &cut, &line, &width)) return false;
    return (!cut && !lb_cuts_overflow(style, avail)) || lb_layout(style, run, avail)->bands ||
           used_value_content_ask(style, false, &width);
}

/* Whether a caret counts item `j`: a character or a forced break. */
static bool lb_caret_counts(const TextRunMeasure *m, size_t j)
{
    return text_run_measure_item_is_forced_break(m, j) || text_run_measure_item_is_text(m, j);
}

bool line_box_sequence_caret(lxb_dom_element_t *style, BlockFlowRun run, LineBoxAvailableWidth avail, size_t at,
                             bool upstream, CssPx *x, CssPx *baseline)
{
    const LbLineFacts *facts;
    size_t i, j, item = 0, line = 0, seen = 0;
    bool any = false, opened = false, wraps = upstream && at > 0;
    CssPx right;
    LbFill *f;

    LAYOUT_READ(line_box_text_ask(style, run, avail));
    f = lb_layout(style, run, avail);
    facts = lb_fill_facts(f, style);
    for (i = 0; i < f->n && (wraps ? seen < at : seen <= at); i++) {
        for (j = f->lines[i].from; j < f->lines[i].to && (wraps ? seen < at : seen <= at); j++) {
            if (!lb_caret_counts(&f->m, j)) continue;
            any = true;
            line = i;
            item = seen++ < at ? j + 1 : j;
            /* After a forced break the caret is at the start of the line it opened, which has no box where nothing
               follows the break. */
            opened = item == j + 1 && text_run_measure_item_is_forced_break(&f->m, j);
            if (opened && i + 1 < f->n) {
                line = i + 1;
                item = f->lines[line].from;
                opened = false;
            }
        }
    }
    if (!any) return false;
    if (opened) item = f->lines[line].from;
    lb_visual_extent(f, line, item, item, x, &right);
    *x = css_px_add(lb_fill_align(f, line), *x);
    *baseline = css_px_add(facts[line].top, facts[line].e.above);
    if (opened) *baseline = css_px_add(*baseline, css_used_line_height_px(style));
    return true;
}

size_t line_box_sequence_lines(lxb_dom_element_t *style, BlockFlowRun run, LineBoxAvailableWidth avail,
                               LineBoxSequenceLine **out)
{
    const LbLineFacts *facts;
    LineBoxSequenceLine *v;
    size_t i, j, seen = 0;
    LbFill *f;

    LAYOUT_READ(line_box_text_ask(style, run, avail));
    f = lb_layout(style, run, avail);
    facts = lb_fill_facts(f, style);
    v = layout_job_scratch_calloc(f->n + 1, sizeof *v);
    for (i = 0; i < f->n; i++) {
        v[i].from = seen;
        for (j = f->lines[i].from; j < f->lines[i].to; j++) {
            if (!lb_caret_counts(&f->m, j)) continue;
            DCHECK(!v[i].broken, "a line box of a text sequence holds a character after its forced break");
            v[i].broken = text_run_measure_item_is_forced_break(&f->m, j);
            seen++;
        }
        v[i].to = seen - v[i].broken;
        v[i].top = facts[i].top;
        v[i].bottom = css_px_add(facts[i].top, css_px_add(facts[i].e.above, facts[i].e.below));
    }
    *out = v;
    if (f->n == 0 || !v[f->n - 1].broken) return f->n;
    /* The line a last forced break opened: a caret stands on it, and it has no box. */
    v[f->n] = (LineBoxSequenceLine){ seen, seen, false, v[f->n - 1].bottom,
                                     css_px_add(v[f->n - 1].bottom, css_used_line_height_px(style)) };
    return f->n + 1;
}

size_t line_box_sequence_at_x(lxb_dom_element_t *style, BlockFlowRun run, LineBoxAvailableWidth avail, size_t line,
                              CssPx x)
{
    const TextRunVisualLine *vis;
    double best = INFINITY, start, px;
    size_t i, j, seen = 0, at = 0;
    LbFill *f;

    LAYOUT_READ(line_box_text_ask(style, run, avail));
    f = lb_layout(style, run, avail);
    for (i = 0; i < f->n && i < line; i++)
        for (j = f->lines[i].from; j < f->lines[i].to; j++) seen += lb_caret_counts(&f->m, j);
    if (line >= f->n) return seen;
    at = seen;
    start = lb_fill_align(f, line).px;
    vis = lb_visual_line(f, line);
    for (j = f->lines[line].from; j < f->lines[line].to; j++) {
        bool rtl;

        if (!lb_caret_counts(&f->m, j)) continue;
        rtl = text_run_visual_line_rtl(vis, j);
        /* The place before the character, then the place after it where it is no forced break. */
        for (int after = 0; after <= !text_run_measure_item_is_forced_break(&f->m, j); after++) {
            px = start + (rtl == (after != 0) ? text_run_visual_line_left(vis, j) : text_run_visual_line_right(vis, j)).px;
            if (fabs(px - x.px) > best) continue;
            best = fabs(px - x.px);
            at = seen + (size_t)after;
        }
        seen++;
    }
    return at;
}

/* The property's ellipsis or string, shaped in `style`. */
static void lb_overflow_string(lxb_dom_element_t *style, ShapedString *out)
{
    char *v = lb_computed(style, "text-overflow");
    const lxb_css_rule_declaration_t *d;
    CssValueParse vp;

    css_value_parse_begin(&vp);
    d = css_value_parse(&vp, LXB_CSS_PROPERTY_TEXT_OVERFLOW, v, strlen(v));
    free(v);
    if (d != NULL && d->u.text_overflow->type == LXB_CSS_VALUE__STRING) {
        const lxb_char_t *p = d->u.text_overflow->string.data, *end = p + d->u.text_overflow->string.length;
        uint32_t *cps = layout_job_scratch_alloc(((size_t)(end - p) + 1) * sizeof *cps);
        size_t n = 0;

        CHECK(cps != NULL, "out of memory decoding a `text-overflow` string");
        while (p < end) cps[n++] = (uint32_t)lxb_encoding_decode_valid_utf_8_single(&p, end);
        shaped_string(style, cps, n, out);
        layout_job_scratch_free(cps);
    } else {
        shaped_string_ellipsis(style, out);
    }
    css_value_parse_end(&vp);
}

/* Where one line is cut: what shows ends within `end` of the line's start edge, in its box's inline direction. `at` is the
   ellipsis's left edge from the line's left edge. */
typedef struct {
    bool cut, rtl;
    double size, end;
    CssPx at;
} LbCut;

/* Item `j`'s far edge from the line's start. */
static double lb_cut_far(const LbCut *c, const TextRunVisualLine *vis, size_t j)
{
    return c->rtl ? c->size - text_run_visual_line_left(vis, j).px : text_run_visual_line_right(vis, j).px;
}

static bool lb_cut_hides(const LbCut *c, const TextRunVisualLine *vis, size_t j)
{
    return c->cut && lb_cut_far(c, vis, j) > c->end;
}

/* Blink's LineTruncator::TruncateLine over line `line`, `width` wide, for an ellipsis `mark` wide. */
static LbCut lb_cut_line(const TextRunMeasure *m, const TextRunVisualLine *vis, TextRunLine line, bool rtl, CssPx width,
                         CssPx mark)
{
    LbCut c = { .cut = true, .rtl = rtl, .size = text_run_line_extent(line).px, .end = 0.0 };
    double first = INFINITY, room = width.px - mark.px;
    bool any = false;
    size_t j;

    for (j = line.from; j < line.to; j++) {
        const HarfBuzzGlyph *g;
        double far;

        if (!text_run_measure_item_is_atomic(m, j) &&
            !(text_run_measure_item_is_text(m, j) && text_run_measure_item_glyphs(m, j, &g) > 0))
            continue;
        far = lb_cut_far(&c, vis, j);
        if (far < first) first = far;
        if (far > room) continue;
        any = true;
        if (far > c.end) c.end = far;
    }
    if (!any && first != INFINITY) c.end = first;
    c.at = css_px(rtl ? c.size - c.end - mark.px : c.end);
    return c;
}

static void lb_push_glyph(LineBoxGlyph **v, size_t *n, size_t *cap, LineBoxGlyph g)
{
    *v = lb_glyphs_room(*v, *n, cap);
    (*v)[(*n)++] = g;
}

/* The glyphs of `s`, a string `style` marks a line with, whose left end is at `x`. */
static void lb_push_string(LineBoxGlyph **v, size_t *n, size_t *cap, const ShapedString *s, lxb_dom_element_t *style,
                           size_t line, CssPx x, CssPx baseline)
{
    for (size_t k = 0; k < s->n; k++)
        lb_push_glyph(v, n, cap,
                      (LineBoxGlyph){ .glyph = s->v[k].glyph, .style = style, .face = s->v[k].face,
                                      .synthesis = s->v[k].synthesis, .font_size = css_font_size_px(style),
                                      .origin_x = css_px_add(x, css_px(s->v[k].x)),
                                      .baseline_y = css_px_sub(baseline, css_px(s->v[k].y)), .left = x,
                                      .right = css_px_add(x, s->width), .line = line, .line_skips_ink = true });
}

/* Whether an underline stops at a character's ink under `text-decoration-skip-ink: auto`: css-text-decor-4 §2.10.4 lets it
   run on under ideographs, as Blink's IsSkipInkException does for them, kana and hangul. */
static bool lb_line_skips_ink(uint32_t cp)
{
    UErrorCode err = U_ZERO_ERROR;
    UScriptCode sc = uscript_getScript((UChar32)cp, &err);

    CHECKF(U_SUCCESS(err), "ICU's uscript_getScript failed on U+%04X (%s)", (unsigned)cp, u_errorName(err));
    return sc != USCRIPT_HAN && sc != USCRIPT_HIRAGANA && sc != USCRIPT_KATAKANA && sc != USCRIPT_HANGUL &&
           sc != USCRIPT_BOPOMOFO && !u_hasBinaryProperty((UChar32)cp, UCHAR_IDEOGRAPHIC);
}

void line_box_text_free(LineBoxText *t)
{
    free(t->glyphs);
    free(t->ellipses);
    free(t->hidden);
    *t = (LineBoxText){ 0 };
}

CssPx line_box_text_baseline(lxb_dom_element_t *style, BlockFlowRun run, LineBoxAvailableWidth avail, size_t line,
                             lxb_dom_element_t *el)
{
    LbFill *f = lb_layout(style, run, avail);
    const LbLineFacts *facts = lb_fill_facts(f, style);
    CssPx baseline;

    DCHECKF(line < f->n, "a baseline was asked on line %zu of %zu", line, f->n);
    baseline = css_px_add(facts[line].top, facts[line].e.above);
    for (size_t k = facts[line].shift_from; k < facts[line].shift_to; k++)
        if (f->shifts.v[k].el == el) return css_px_sub(baseline, f->shifts.v[k].abs);
    return baseline;
}

void line_box_text(lxb_dom_element_t *style, BlockFlowRun run, LineBoxAvailableWidth avail, LineBoxText *out)
{
    LbFill *f;
    const LbLineFacts *facts;
    size_t i, j, cap = 0, ellipses_cap = 0;
    lxb_dom_element_t *shift_of = NULL;   /* the box `shift` was derived for, on line `shift_line` */
    size_t shift_line = 0;
    CssPx shift = css_px(0.0);
    const bool cuts = lb_cuts_overflow(style, avail);
    ShapedString mark = { 0 };
    size_t clamp_line = 0;
    bool clamped = false;
    CssPx unused;

    DCHECK(style != NULL && out != NULL,
           "CSS 2.1 §E.2 \"Painting order\"'s step 7.2.1 text was asked for with no element whose properties "
           "the establishing box has, or with nowhere to report the characters");
    /* §9.4.2's physical axes are asserted at this entry, not inside `lb_align_offset`, because both
       coordinates are physical and only `origin_x` goes through that helper; `baseline_y` comes from the
       `top`/`e.above` stack raised only by each box's shift on its line (`lb_line_shift`), and
       css-writing-modes-4 §3.2 "Block Flow Direction: the writing-mode property" makes the block axis the one
       that moves. One call, not
       `line_box_inline_fragments`' two: this entry is handed the establishing container itself, so
       css-writing-modes-4 §7.3 "Orthogonal Flows" has no second element to compare here. */
    lb_require_horizontal_tb(style);
    LAYOUT_READ(line_box_text_ask(style, run, avail));
    f = lb_layout(style, run, avail);
    facts = lb_fill_facts(f, style);
    *out = (LineBoxText){ 0 };
    if (!avail.stated) LAYOUT_READ(line_clamp_run_ask(style, run, &clamped, &clamp_line, &unused));
    for (i = 0; i < f->n; i++) {
        /* The line's baseline, `e.above` (its maximum `A'`) below its top edge: the coordinate
           `line_box_inline_fragments` and `lb_reduce` use, read at a third point of the same stack. */
        CssPx baseline = css_px_add(facts[i].top, facts[i].e.above);
        const TextRunVisualLine *vis;
        LbCut cut = { .cut = false };

        vis = lb_visual_line(f, i);
        if ((clamped && i == clamp_line) || (cuts && f->lines[i].size.px > lb_line_width(f, i).px)) {
            free(mark.v);
            if (clamped && i == clamp_line) shaped_string_ellipsis(style, &mark);
            else lb_overflow_string(style, &mark);
            cut = lb_cut_line(&f->m, vis, f->lines[i], css_computed_keyword_is(style, "direction", CSS_KEYWORD_RTL),
                              lb_line_width(f, i), mark.width);
            lb_push_string(&out->ellipses, &out->ellipses_n, &ellipses_cap, &mark, style, i,
                           css_px_add(lb_fill_align(f, i), cut.at), baseline);
        }
        for (j = f->lines[i].from; j < f->lines[i].to; j++) {
            CssPx align, at, ink, y, right;
            const HarfBuzzGlyph *hb;
            size_t k, nh;
            double pen = 0.0;
            bool rtl, cuts_line;

            /* The other three kinds are refused by `text_run_measure_item_cp`, whose message says what a forced
               break's U+000A and an atomic's U+FFFC are for; this is the test every line walk makes. */
            if (text_run_measure_item_is_atomic(&f->m, j) && lb_cut_hides(&cut, vis, j)) {
                out->hidden = lexbor_realloc(out->hidden, (out->hidden_n + 1) * sizeof *out->hidden);
                CHECK(out->hidden != NULL, "out of memory listing the boxes a cut line leaves out");
                out->hidden[out->hidden_n++] = text_run_measure_item_style(&f->m, j);
            }
            if (!text_run_measure_item_is_text(&f->m, j) || lb_cut_hides(&cut, vis, j)) continue;
            /* css-text-3 §4.1.2 renders a preserved tab "as a horizontal shift", not as a glyph. */
            if (text_run_measure_item_cp(&f->m, j) == 0x0009) continue;
            /* css-text-4 §7.3's distribution, read only where a character is placed, so a context whose lines
               all collapsed away never asks `lb_align_offset` for a computed `direction` and `text-align` (a
               crash surface, as core/layout/scrolling_area.c's origin read is). */
            nh = text_run_measure_item_glyphs(&f->m, j, &hb);
            if (nh == 0) continue;   /* a character inside a cluster: its cluster's first character draws it */
            align = lb_fill_align(f, i);
            /* The cluster's visual left edge on the reordered line (text_run.h's TextRunVisualLine), whose
               pieces are placed at the widths `TextRunLine.size` sums, so a cluster's position and its line's
               width describe one text. A right-to-left cluster's glyphs, held in logical order, are drawn from
               the last. */
            at = css_px_add(align, text_run_visual_line_left(vis, j));
            ink = css_px_add(at, text_run_visual_line_lead(vis, j));
            rtl = text_run_visual_line_rtl(vis, j);
            if (text_run_measure_item_style(&f->m, j) != shift_of || i != shift_line) {
                shift_of = text_run_measure_item_style(&f->m, j);
                shift_line = i;
                shift = lb_line_shift(f, i, shift_of);
            }
            y = css_px_sub(baseline, shift);
            /* The hyphen of a line that ends after U+00AD is that character's ink. */
            if (f->lines[i].hyphenated && j + 1 == f->lines[i].to) {
                lb_push_string(&out->glyphs, &out->n, &cap, text_run_measure_line_hyphen(&f->m, f->lines[i]), shift_of, i,
                               at, y);
                continue;
            }
            right = css_px_add(align, text_run_visual_line_right(vis, j));
            cuts_line = lb_line_skips_ink(text_run_measure_item_cp(&f->m, j));
            for (k = 0; k < nh; k++) {
                const HarfBuzzGlyph *g = &hb[rtl ? nh - 1 - k : k];

                lb_push_glyph(&out->glyphs, &out->n, &cap,
                              (LineBoxGlyph){ .glyph = g->glyph, .style = shift_of,
                                              .face = text_run_measure_item_face(&f->m, j),
                                              .synthesis = text_run_measure_item_synthesis(&f->m, j),
                                              .font_size = text_run_measure_item_font_size(&f->m, j),
                                              .origin_x = pen + g->x_offset == 0.0
                                                              ? ink
                                                              : css_px_add(ink, css_px((pen + g->x_offset) / 65536.0)),
                                              .baseline_y = g->y_offset == 0
                                                                ? y
                                                                : css_px_sub(y, css_px(g->y_offset / 65536.0)),
                                              .left = at, .right = right, .line = i, .line_skips_ink = cuts_line });
                pen += g->x_advance;
            }
        }
    }
    free(mark.v);
}

/* ---- CSSOM View §6's box fragments of one inline box -------------------------------------------------------
   line_box.h gives the frame, why the block axis is the box's own content area, and why this entry finds the
   formatting context itself where the two above are handed a run. */

/* §9.4.2's context `el` is on, expressed as line_box.h's other entries take one: the element whose
   properties the box has, the run of its children the box holds, and where the box's content box origin sits
   inside that element's content box. The offsets are fields, not a flag, so the composition adds them without
   asking which shape it got: a block container "that contains no block-level boxes" establishes the context
   over its whole child list with both offsets zero, while a mixed container's inline-level children sit in
   CSS 2.2 §9.2.1.1 "Anonymous block boxes"' boxes, one per maximal run, placed by CSS 2 §9.4.1 "Block
   formatting contexts"' stack among their block-level siblings. */
/* `style` is the container in both shapes, by §9.2.1.1: "the properties of anonymous boxes are inherited from
   the enclosing non-anonymous box …. Non-inherited properties have their initial value. For example, the font
   of the anonymous box is inherited from the DIV, but the margins will be 0." So it supplies every property
   the fill and §10.8 read, and it is the box line_box.h promises coordinates from; the origin offset keeps a
   mixed container's fragments in an unmixed one's frame.
   The inline-axis offset is zero (block_flow.h: `width: auto` and zero margins give the anonymous box its
   container's content edges under CSS 2.1 §10.3.3, which is also why `lb_align_offset` reads the container's
   width) and is still added, since the enumeration reports it. */
/* A collection, not one box, because of §9.2.1.1's split: "When an inline box contains an in-flow block-level
   box, the inline box (and its inline ancestors within the same line box) is broken around the block-level
   box …, splitting the inline box into two boxes (even if either side is empty), one on each side of the
   block-level box(es). The line boxes before the break and after the break are enclosed in anonymous block
   boxes." A broken box has fragments on several, which CSSOM View §6 "Extensions to the Element Interface"
   reports as `getClientRects()`'s "DOMRect objects in content order, one for each box fragment". */
typedef struct {
    BlockFlowRun run;        /* the content of one of §9.2.1.1's boxes — block_flow.h's own range */
    CssPx origin_x, origin_y;/* that box's content origin inside the container, block_flow.h's own offsets */
    CssPx height;            /* its extent on §9.4.1's stack; read between two of §9.2.1.1's boxes only */
    LineBoxAvailableWidth avail; /* its line box width: derived from `style` for §9.2.1.1's boxes, which fill
                                    its content box; stated for an anonymous cell, which does not */
} LbBox;

typedef struct {
    lxb_dom_element_t *style;
    LbBox *box;              /* owned, in tree order; the caller owes exactly one `free` */
    size_t n;                /* §9.4.2's unmixed shape is the single entry `{NULL, NULL}`; zero only for a Text
                                node css-flexbox-1 §4 wraps in no item, which is on no line */
} LbContext;

/* The subject of every crash below: an element, not a line. This walk is reached from every CSSOM View §6
   member asking for a position or extent, from §7's scroll algorithms, a Range's client rects,
   IntersectionObserver's update and the rendering step, so an abort names its box rather than a call site: a
   caller's `__FILE__`/`__LINE__` would arrive through forwarding functions (`sa_inline_box_edge`,
   `flow_inline_box_rects`) and still not say which box has no rule, while every remedy below names a
   `display` and a container, as core/layout/used_value.c's `DFAILF`s do.
   It writes into a caller-owned buffer because a local name is a length and pointer with no terminator. A
   NULL element and a nameless one are different answers. It is total, as core/layout/box_subject.h explains:
   an assert during message composition replaces the first defect instead of reporting a second, so `cap`
   under 2 is reported in the string rather than asserted. */
static const char *lb_el_name(lxb_dom_element_t *el, char *buf, size_t cap)
{
    size_t len = 0;
    const lxb_char_t *tag = el == NULL ? NULL : lxb_dom_element_local_name(el, &len);

    if (buf == NULL || cap < 2) return "(nowhere to write an element name)";
    if (el == NULL) return "(no element)";
    if (tag == NULL) return "(no local name)";
    if (len > cap - 1) len = cap - 1;
    memcpy(buf, tag, len);
    buf[len] = '\0';
    return buf;
}

/* The same, for a node that may not be an element: §9.2.1.1 delimits runs over a container's whole child
   list, so the child a lookup fails on may be a text node, and the node kind is what a reader needs. */
static const char *lb_node_name(lxb_dom_node_t *n, char *buf, size_t cap)
{
    if (n == NULL) return "(no node)";
    if (n->type == LXB_DOM_NODE_TYPE_ELEMENT) return lb_el_name(lxb_dom_interface_element(n), buf, cap);
    if (n->type == LXB_DOM_NODE_TYPE_TEXT) return "(text node)";
    if (n->type == LXB_DOM_NODE_TYPE_COMMENT) return "(comment node)";
    return "(non-element node)";
}

/* The computed `display` of the same subject, serialized, the second half of the address. It leaks on the
   aborting path, one `abort()` away; in release the call sits inside `DFAILF`'s `sizeof` and is never
   evaluated. */
static const char *lb_el_display(lxb_dom_element_t *el)
{
    return el == NULL ? "(no element)" : css_display_serialize(css_computed_display(el));
}

/* Which of `container`'s anonymous block boxes hold `child`, and where each is. `child` is `container`'s own
   child on the path to the inline box being measured, one of the nodes §9.2.1.1's forcing classified, so this
   is a lookup in core/layout/block_flow.h's enumeration, not a second delimitation: a run's boundaries and its
   box's position are one derivation over §9.4.1's stack (core/layout/scrolling_area.c gives the same reason).
   The four asserts are four defects with four fixes: a container the section does not apply to, a per-child
   classification answered two ways, an unbroken child on several boxes, and a broken child not on the two the
   split's parenthesis guarantees. It answers a collection because a broken child has a fragment on several
   boxes and CSSOM View §6's `getClientRects()` wants "one for each box fragment". */
/* The container's own child that `n` is inside, or `n` when it is one. A `BlockFlowRun`'s bounds are
   positions in the container's content, so either may be inside an inline box the run splits; this projects
   one onto the child list the lookup is stated over. */
static lxb_dom_node_t *lb_container_child_of(lxb_dom_element_t *container, lxb_dom_node_t *n)
{
    /* The member of `container`'s box-tree child sequence that `n` is inside, which differs from the DOM
       child where css-display-3 §2.5 "Box Generation: the none and contents keywords"' splice has run: a
       `contents` element is in no sequence, so projecting onto it would order it against members it is not
       among. */
    /* The ascent is box parent to box parent, never `->parent`: `box_tree_parent` refuses a node that
       generates no box, and stepping by boxes keeps the result a member of `container`'s sequence. */
    while (n != NULL) {
        lxb_dom_element_t *p = box_tree_parent(box_tree_child_of_node(n));

        if (p == container) break;
        n = p == NULL ? NULL : lxb_dom_interface_node(p);
    }
    DCHECK(n != NULL,
           "CSS 2.2 §9.2.1.1's run is bounded by a node that is not a descendant of the container whose box "
           "list it came from, so the two came from different trees");
    return n;
}

/* Whether `n` is strictly inside `el`'s content (`el` itself is false): §9.2.1.1's question about a run
   bound. A bound inside an inline box is a break the box was broken around, so the fragment on that side
   carries one of its two edges; a bound at the box itself is a sibling boundary with the box wholly on one
   side. */
static bool lb_inside(lxb_dom_element_t *el, lxb_dom_node_t *n)
{
    lxb_dom_node_t *box = lxb_dom_interface_node(el);

    while (n != NULL) {
        lxb_dom_element_t *p = box_tree_parent(box_tree_child_of_node(n));

        n = p != NULL ? lxb_dom_interface_node(p) : NULL;
        if (n == box) return true;
    }
    return false;
}

/* Whether `child`, one of `container`'s own children, is inside `run`. §9.2.1.1's runs partition the
   container's content, not its child list, so this is a range intersection. Each exclusive bound, projected
   onto the child list (`lb_container_child_of`), has three cases:
     - NULL: the run reaches the start or end of the content, so that side constrains nothing;
     - a different child: a sibling boundary, and `child` is inside only on the run's side of it;
     - `child` itself: the bound is inside `child`, so the run begins or ends part way through it, which a
       sibling scan cannot express (`[after->next, end)` would exclude `child` from every run).
   In the third case a run's `end` on `child` is §9.2.1.1's "C1 (open at the end of the line)", its `after`
   on `child` is "C2 (open at the start of the line)", and both is a fragment between two block-level boxes
   that owns text and neither edge. For a child no run splits, this is the sibling scan. */
static bool lb_run_holds_child(lxb_dom_element_t *container, BlockFlowRun run, lxb_dom_node_t *child)
{
    BoxTreeChild c;
    lxb_dom_node_t *a, *e;

    if (run.after != NULL) {
        a = lb_container_child_of(container, run.after);
        if (a != child) {
            /* `child` must be strictly after the projected bound (`after` is exclusive). The scan is over the
               container's box-tree sequence, which both are members of; a `->next` scan could step onto a
               `contents` element and out of the list. */
            for (c = box_tree_next_sibling(container, box_tree_member_at(a));
                 box_tree_child_exists(c) && !box_tree_child_is_node(c, child);
                 c = box_tree_next_sibling(container, c))
                ;
            if (!box_tree_child_exists(c)) return false;
        }
    }
    if (run.end != NULL) {
        e = lb_container_child_of(container, run.end);
        if (e != child) {
            /* … and strictly before the other (`end` is exclusive). */
            for (c = box_tree_child_of_node(child); box_tree_child_exists(c) && !box_tree_child_is_at(c, e);
                 c = box_tree_next_sibling(container, c))
                ;
            if (!box_tree_child_exists(c)) return false;
        }
    }
    return true;
}

/* CSS 2.2 §9.6 "Absolute positioning": `position` absolute or fixed. */
static bool lb_is_absolutely_positioned(lxb_dom_node_t *n)
{
    lxb_dom_element_t *el;

    if (n->type != LXB_DOM_NODE_TYPE_ELEMENT) return false;
    el = lxb_dom_interface_element(n);
    return css_computed_keyword_is(el, "position", CSS_KEYWORD_ABSOLUTE) ||
           css_computed_keyword_is(el, "position", CSS_KEYWORD_FIXED);
}

static bool lb_anon_run(lxb_dom_element_t *container, lxb_dom_node_t *child, LbContext *ctx)
{
    BlockFlowAnonBox *v = NULL;
    size_t n = 0, i, found = 0;
    BoxTreeChild cc = box_tree_child_of_node(child);
    bool inline_box = block_flow_child_kind(container, cc) == BLOCK_FLOW_CHILD_INLINE;
    /* §9.2.1.1's own predicate, read only to assert with: the collection below does not branch on it, so it
       is a second derivation of one fact the closing asserts compare. The one child here with no in-flow
       inline box is line_box_static_position_ask's own subject, an absolutely positioned box (CSS 2.2 §9.6
       "Absolute positioning" removes it from the normal flow) whose placeholder lies in one run, so nothing
       breaks it. It reads the children of the inline boxes below `container`, whose styles are asked first. */
    bool breaks;
    char cbuf[64], nbuf[64];

    DCHECKF(inline_box || lb_is_absolutely_positioned(child),
            "<%s> (display `%s`), child <%s>: CSS 2.2 §9.2.1.1's runs were asked for a child that generates no "
            "in-flow inline-level box and is not the absolutely positioned subject of a static position",
            lb_el_name(container, cbuf, sizeof cbuf), lb_el_display(container),
            lb_node_name(child, nbuf, sizeof nbuf));
    ctx->box = NULL;
    ctx->n = 0;
    if (!block_flow_content_styles_ask(container) || !block_flow_anonymous_boxes_ask(container, &v, &n))
        return false;
    breaks = inline_box && block_flow_child_breaks_inline_box(container, cc);
    DCHECKF(n > 0,
           "<%s> (display `%s`), child <%s>: "
           "CSS 2.2 §9.2.1.1 \"Anonymous block boxes\" generated NO box inside a block container that answered "
           "FALSE to CSS 2.2 §9.4.2 \"Inline formatting contexts\"' establishing condition, while an "
           "inline-level box inside that container is being measured. Those two answers cannot both be right. "
           "§9.4.2's condition is that \"an inline formatting context is established by a block container box "
           "that contains no block-level boxes\", so a FALSE says this container holds one — and §9.2.1.1 then "
           "wraps every maximal run of inline-level children, of which the run holding this box is one. A zero "
           "is core/layout/block_flow.h's positive statement that this container has NO inline-level content "
           "at all, which the box being measured contradicts, so the two are its one per-child predicate asked "
           "twice over one child list and answered differently",
           lb_el_name(container, cbuf, sizeof cbuf), lb_el_display(container),
           lb_node_name(child, nbuf, sizeof nbuf));
    /* Every one of §9.2.1.1's boxes this child has a fragment on. The predicate is a range intersection over
       the content, so a child the section breaks answers true for every run its break separates ("splitting
       the inline box into two boxes (even if either side is empty), one on each side of the block-level
       box(es)") and an unbroken child for exactly one. The array is sized at `n`, the container's box count,
       rather than by a second pass over block_flow.h's enumeration. */
    if (n > 0) {
        ctx->box = layout_job_scratch_alloc(n * sizeof *ctx->box);
        CHECK(ctx->box != NULL,
              "out of memory naming CSS 2.2 §9.2.1.1's anonymous block boxes an inline box has a fragment on. "
              "There is at most one entry per box of one block container, so a failure here is the physical "
              "floor");
        for (i = 0; i < n; i++) {
            if (!lb_run_holds_child(container, v[i].run, child)) continue;
            ctx->box[found].run = v[i].run;
            ctx->box[found].origin_x = v[i].content_x;
            ctx->box[found].origin_y = v[i].content_y;
            ctx->box[found].height = v[i].height;
            ctx->box[found].avail = line_box_available_width_derived();
            found++;
        }
    }
    layout_job_scratch_free(v);
    ctx->n = found;
    DCHECKF(found != 0,
           "<%s> (display `%s`), child <%s>: "
           "the block container's child holding this inline box is in NONE of CSS 2.2 §9.2.1.1 \"Anonymous "
           "block boxes\"' runs. Every child that generates an inline-level box is inside at least one of them, "
           "because the section forces the container \"to have only block-level boxes inside it\" — so a child "
           "is either a block-level box, or generates no box, or has a fragment on the box wrapping each run "
           "its content meets — and the caller has already established that an inline box hangs below this "
           "child. So core/layout/block_flow.c classified it as block-level or as generating no box at all "
           "while this walk reached a box on a line through it, and filling the container's whole child list "
           "instead would partition a run this box is not in",
           lb_el_name(container, cbuf, sizeof cbuf), lb_el_display(container),
           lb_node_name(child, nbuf, sizeof nbuf));
    /* The count and §9.2.1.1's predicate answer one question and are asserted against each other: a child
       `block_flow_child_breaks_inline_box` answers false for lies wholly inside one run, and one it answers
       true for is broken around at least one in-flow block-level box and so has a fragment on the box before
       that break and the box after it. The runs partition the content, not the child list. */
    DCHECKF(breaks || found == 1,
           "<%s> (display `%s`), child <%s>: "
           "one child of a block container is inside SEVERAL of CSS 2.2 §9.2.1.1 \"Anonymous block boxes\"' "
           "runs while the section's own breaking predicate says it is not split. A child that holds no "
           "in-flow block-level box has no break for the section to wrap around — \"when an inline box "
           "contains an in-flow block-level box, the inline box … is broken around the block-level box\" is "
           "the only sentence that puts one child on two boxes — so it lies wholly inside one run. Two hits "
           "are core/layout/block_flow.c's stack and its breaking predicate disagreeing about which of this "
           "container's children hold a block-level box",
           lb_el_name(container, cbuf, sizeof cbuf), lb_el_display(container),
           lb_node_name(child, nbuf, sizeof nbuf));
    DCHECKF(!breaks || found >= 2,
           "<%s> (display `%s`), child <%s>: "
           "CSS 2.2 §9.2.1.1 \"Anonymous block boxes\" BREAKS this child and yet it has a fragment on FEWER "
           "than two of the container's boxes. The section splits a broken inline box \"into two boxes (even "
           "if either side is empty), one on each side of the block-level box(es)\" and encloses "
           "\"the line boxes before the break and after the break\" in anonymous block boxes, so a broken "
           "child is on at least the one before its first break and the one after it. A lower count is "
           "core/layout/block_flow.c's enumeration not having emitted a box at a break its own predicate "
           "reports, or `block_flow_run_generates_box` having dropped one of the two EMPTY sides the "
           "parenthesis above says the section generates anyway",
           lb_el_name(container, cbuf, sizeof cbuf), lb_el_display(container),
           lb_node_name(child, nbuf, sizeof nbuf));
    return true;
}

/* Whether `text` is in the child text sequence of `container` that `first` begins. */
static bool lb_text_sequence_holds(lxb_dom_element_t *container, lxb_dom_node_t *first, const lxb_dom_node_t *text)
{
    lxb_dom_node_t *end = flex_item_text_sequence_end(container, first);
    lxb_dom_node_t *c;

    for (c = first; c != end; c = flex_container_next_child(container, c))
        if (c == text) return true;
    return false;
}

/* Fills `ctx` with the one context of the anonymous item `first` names, at (`x`, `y`) and `w` wide. */
static void lb_anonymous_item_box(lxb_dom_element_t *container, lxb_dom_node_t *first, CssPx x, CssPx y, CssPx w,
                                  LbContext *ctx)
{
    ctx->box = layout_job_scratch_alloc(sizeof *ctx->box);
    CHECK(ctx->box != NULL, "out of memory naming one anonymous item's inline formatting context");
    ctx->box[0].run = flex_item_text_sequence_run(container, first);
    ctx->box[0].origin_x = x;
    ctx->box[0].origin_y = y;
    ctx->box[0].height = css_px(0.0);
    ctx->box[0].avail = line_box_available_width_stated(w);
    ctx->n = 1;
}

static bool lb_anonymous_grid_item_context(lxb_dom_element_t *container, lxb_dom_node_t *text, LbContext *ctx)
{
    lxb_dom_node_t *c, *item;
    CssPx x, y, w, h;

    if (!box_tree_children_style_ask(container)) return false;
    ctx->style = container;
    ctx->box = NULL;
    ctx->n = 0;
    c = flex_container_first_child(container);
    while ((item = grid_item_next(container, &c)) != NULL) {
        if (grid_item_element(container, item) != NULL || !lb_text_sequence_holds(container, item, text)) continue;
        if (!grid_anonymous_item_box_ask(container, item, &x, &y, &w, &h)) return false;
        lb_anonymous_item_box(container, item, x, y, w, ctx);
        break;
    }
    return true;
}

/* The context of css-flexbox-1 §4's anonymous flex item of `container` whose child text sequence holds `text`: "each
   child text sequence is wrapped in an anonymous block container flex item", placed and as wide as core/layout/
   flex_position.h answers and styled by the container. A sequence of white space alone "is instead not rendered", so
   its nodes are on no line. False ("not yet") with `ctx` unwritten. */
static bool lb_anonymous_item_context(lxb_dom_element_t *container, lxb_dom_node_t *text, LbContext *ctx)
{
    FlexLineMember *m = NULL;
    size_t n = 0, i;
    CssPx x, y, w, h;
    bool in = false;

    /* css-grid-1 §6 "Grid Items" wraps one the same way, at grid_anonymous_item.h's place. */
    if (!flex_item_display_is_flex_container(css_computed_display(container)))
        return lb_anonymous_grid_item_context(container, text, ctx);
    if (!flex_position_operands_ask(container) || !flex_line_members_ask(container, &m, &n)) return false;
    ctx->style = container;
    ctx->box = NULL;
    ctx->n = 0;
    for (i = 0; i < n && !in; i++) {
        if (!m[i].anonymous || !lb_text_sequence_holds(container, m[i].first, text)) continue;
        in = true;
        flex_position_anonymous_box(container, m[i].first, &x, &y, &w, &h);
        lb_anonymous_item_box(container, m[i].first, x, y, w, ctx);
    }
    layout_job_scratch_free(m);
    return true;
}

/* The inline formatting context `subject` (a box on a line, or a Text node) is on: the nearest ancestor that
   generates a block container box, reached by walking past the inline boxes between, then which of §9.4.2's
   two shapes holds this box. §9.4.2's
   condition is asked over the container's whole child list, the one shape with an element to name it
   (core/layout/block_flow.h); a mixed container's runs are §9.2.1.1's anonymous block boxes, and the one
   holding this box supplies the run and origin `lb_anon_run` looks up. False ("not yet") when §9.4.2's scan
   or that lookup's §9.4.1 walk stopped; `*out` is then unwritten. */
static bool lb_establishing_context(lxb_dom_node_t *subject, LbContext *out)
{
    lxb_dom_node_t *a, *child = subject;
    /* The element the messages name: the subject, or a Text subject's parent, whose properties it has. */
    lxb_dom_element_t *el = lxb_dom_interface_element(subject->type == LXB_DOM_NODE_TYPE_ELEMENT ? subject
                                                                                                : subject->parent);
    char ebuf[64], abuf[64];
    LbContext ctx;

    ctx.style = NULL;
    ctx.box = NULL;
    ctx.n = 0;
    /* The two kinds of ancestor this walk steps over are stepped over differently, which decides the node
       named as the container's child. An `inline` ancestor generates a box, so it is a member of the
       container's box list and becomes the lookup's key. A `contents` ancestor generates none (css-display-3
       §2.5 "Box Generation: the none and contents keywords"), so the member is whatever is already in
       `child`, and advancing past it would key the lookup on a node in no sequence. So the advance is
       conditional, not in the increment clause. */
    for (a = flat_tree_parent(child); a != NULL && a->type == LXB_DOM_NODE_TYPE_ELEMENT; a = flat_tree_parent(a)) {
        lxb_dom_element_t *anc = lxb_dom_interface_element(a);
        CssDisplay d = css_computed_display(anc);
        bool container = block_flow_display_is_block_container(d);
        bool inline_box = css_display_spells(d, CSS_KEYWORD_INLINE);
        bool step_over = inline_box || css_display_spells(d, CSS_KEYWORD_CONTENTS);

        /* A table, row group or row puts a box it does not wrap in CSS 2.1 §17.2.1's anonymous cell, the
           nearest block container. */
        if (!container && !step_over && table_box_kind_is_tabular_container(table_box_kind(d))) {
            if (!box_tree_parent_ask(box_tree_child_of_node(child))) return false;
            anc = box_tree_parent(box_tree_child_of_node(child));
            container = true;
            DCHECK(pseudo_element_anonymous_cell(anc) != NULL,
                   "a box on a line is in a table part's sequence and in no anonymous cell of it");
        }
        if (subject->type == LXB_DOM_NODE_TYPE_TEXT &&
            (flex_item_display_is_flex_container(d) || css_display_spells(d, CSS_KEYWORD_GRID) ||
             css_display_spells(d, CSS_KEYWORD_INLINE_GRID))) {
            if (!lb_anonymous_item_context(anc, child, &ctx)) return false;
            *out = ctx;
            return true;
        }
        /* The `container` arm below returns, so this test is reached only with `container` false. */
        if (!container && !step_over)
            DFAILF("<%s> (display `%s`), ancestor <%s> (display `%s`): "
                  "CSS 2.2 §9.4.2's inline formatting context was asked for an inline box whose nearest "
                  "box-generating ancestor is neither a BLOCK CONTAINER, a table part holding it in an "
                  "anonymous cell, nor an inline box it can be reached through. Its computed `display` makes it "
                  "a column or column group (whose children CSS 2.1 §17.2.1 gives no box), a flex or grid "
                  "container, or a box that generates none at all — css-flexbox-1 §4 \"Flex Items\" and "
                  "css-grid-1 §6.1 \"Grid Item Display\" "
                  "BLOCKIFY their children so an `inline` child of one is not an inline box at all. Fix the "
                  "blockification where the child's `display` is computed (css-display §2.7's "
                  "blockification), or BUILD the module that owns the container",
                  lb_el_name(el, ebuf, sizeof ebuf), lb_el_display(el),
                  lb_el_name(anc, abuf, sizeof abuf), lb_el_display(anc));
        if (container) {
            bool ifc;

            ctx.style = anc;
            /* §9.4.2's condition over the whole child list picks the shape, asked once through the component that
               owns it, so this branch and `lb_anon_run`'s enumeration are one classification. A container that
               establishes the context itself is the run with no bound on either side, spelled as the one-entry
               collection so the fill below has one loop over both shapes. */
            if (!block_flow_establishes_inline_context_ask(anc, &ifc)) return false;
            if (ifc) {
                ctx.box = layout_job_scratch_alloc(sizeof *ctx.box);
                CHECK(ctx.box != NULL,
                      "out of memory naming CSS 2.2 §9.4.2's inline formatting context. It is ONE entry for a "
                      "container that establishes the context itself, so a failure here is the physical floor");
                ctx.box[0].run.after = NULL;
                ctx.box[0].run.end = NULL;
                ctx.box[0].origin_x = css_px(0.0);
                ctx.box[0].origin_y = css_px(0.0);
                ctx.box[0].height = css_px(0.0);
                ctx.box[0].avail = line_box_available_width_derived();
                ctx.n = 1;
                *out = ctx;
                return true;
            }
            if (!lb_anon_run(anc, child, &ctx)) return false;
            *out = ctx;
            return true;
        }
        /* `lb_child` collects a replaced element as one atomic item and does not descend, because its content
           is "outside the scope of the CSS formatting model" (CSS 2.2 §3.1 "Definitions"): nothing inside it
           is on a line. */
        if (inline_box && replaced_element_is(anc))
            DFAILF("<%s> (display `%s`), replaced ancestor <%s>: "
                  "CSS 2.2 §9.4.2's line fragments were asked for an element inside a REPLACED element. "
                  "core/dom/element_view.c's box predicate gives a box there only to an SVG element's SVG layout "
                  "box, which no line holds, and to a `foreignObject`'s content (SVG 2 §12.4), which CSS formats "
                  "in a context the `foreignObject` establishes. BUILD that context, or ask the predicate first",
                  lb_el_name(el, ebuf, sizeof ebuf), lb_el_display(el),
                  lb_el_name(anc, abuf, sizeof abuf));
        if (inline_box) child = a;
    }
    /* The one abort on this walk whose fix is the caller's, not the box's, so it names connectedness rather
       than a `display`: some entry asked for a position without the has-a-box predicate, and the highest
       ancestor reached says whether the tree is detached or rootless. */
    DFAILF("<%s> (display `%s`), highest ancestor reached <%s>: "
          "the inline formatting context walk ran out of ancestors without finding a block container box. "
          "CSS Display §2.8 makes the ROOT ELEMENT a block container whatever it declares (\"a display of "
          "contents computes to block on the root element\"), so every element inside a document has one above "
          "it — an element that reached this line is in a tree with no root element, which is a caller that "
          "asked where a DETACHED box is. core/dom/element_view.h's has-a-box predicate answers that before "
          "any position is asked for, so the two have come apart",
          lb_el_name(el, ebuf, sizeof ebuf), lb_el_display(el),
          lb_node_name(child, abuf, sizeof abuf));
    *out = ctx;
    return true;
}

/* This inline box's items in one of §9.2.1.1's boxes: the half-open range `[*lo, *hi)` of the fill just
   collected, or false when the box has no fragment here. `lb_child` emits the opening edge, descends, and
   emits the closing edge (css-text-3 §5.5 puts them at the box's boundaries), so a box's items are contiguous
   and "which lines is this box on" is a range intersection.
   §9.2.1.1's split means the range is not always two edges: "The line boxes before the break and after the
   break are enclosed in anonymous block boxes", so the fragment before the first break has the opening edge
   alone ("C1 (open at the end of the line)"), the one after the last break the closing edge alone ("C2 (open
   at the start of the line)"), and one between two block-level boxes neither. Which edges to expect is read
   off the run's bounds (`lb_inside`): `run.after` inside the box means the opening edge is on an earlier box,
   `run.end` inside it that the closing edge is on a later one, and the count must be 2 less one for each; a
   mismatch is `lb_fill`'s step-out and block_flow.h's enumeration describing two splits of one box. */
/* False is a positive answer for a descendant: the collection is keyed on the container's child, and `el` may
   sit on one side of that child's break (`<a>t<b>x</b><div/>u</a>` puts `<b>` in the first run only), so the
   other run's fill holds none of its items. It is told from a defect because a box open on either side is
   present by construction, so only a box open on neither can be absent. */
static bool lb_box_items(const TextRunMeasure *m, lxb_dom_element_t *el, size_t count, BlockFlowRun run,
                         size_t *lo, size_t *hi, bool *has_open, bool *has_close)
{
    size_t i, found = 0, first = 0, last = 0, want;
    bool open_at_start = lb_inside(el, run.after);
    bool open_at_end = lb_inside(el, run.end);

    for (i = 0; i < count; i++) {
        if (text_run_measure_item_style(m, i) != el) continue;
        /* The non-edge kinds are excluded by name: a character or a phrasing break carries an element that is
           not this box's boundary, and an atomic inline is "a single opaque box" with one item. None can belong
           to `el` here (it is a non-replaced inline box and the walk does not descend into atomics); the test
           makes that a statement, so no such kind delimits a fragment. */
        if (text_run_measure_item_is_text(m, i) || text_run_measure_item_is_forced_break(m, i) ||
            text_run_measure_item_is_break_opportunity(m, i) || text_run_measure_item_is_atomic(m, i) ||
            text_run_measure_item_is_float(m, i) || text_run_measure_item_is_placeholder(m, i))
            continue;
        if (found == 0) first = i;
        last = i;
        found++;
    }
    if (!open_at_start && !open_at_end && found == 0) return false;
    want = (size_t) 2 - (open_at_start ? 1 : 0) - (open_at_end ? 1 : 0);
    DCHECK(found == want,
           "an inline box does not carry the box-edge items CSS 2.2 §9.2.1.1's split leaves it in the run its "
           "formatting context collected. core/layout/line_box.c emits one edge before descending into the box "
           "and one after (`text_run_measure_add_box_edge`, which css-text-3 §5.5 \"Line Breaking Details\" "
           "places at the box's two boundaries), and it emits them even when both are ZERO because an edge "
           "occupies a POSITION — so a fragment the section leaves open at the start carries the closing edge "
           "alone, one open at the end carries the opening edge alone, and one between two block-level boxes "
           "carries neither. Which of those this run is was read from the run's OWN bounds, so a count other "
           "than the one they imply is core/layout/block_flow.c's enumeration and `lb_fill`'s step-out "
           "disagreeing about where this box was broken, and every fragment below would be delimited by "
           "another box's boundary");
    DCHECK(found < 2 || first < last,
           "an inline box's CLOSING edge item is not after its opening one, so the range that is supposed to "
           "hold its content holds none of it");
    /* A fragment open at the start begins at the fill's first item and one open at the end runs to its last:
       the run begins (or ends) at the break inside this box, so everything from index 0 (or to the end) is
       inside it. */
    *lo = open_at_start ? 0 : first;
    *hi = open_at_end ? count : last + 1;
    *has_open = !open_at_start;
    *has_close = !open_at_end;
    return true;
}

/* The one run item of an atomic inline-level box. CSS 2.2 §9.2.2 "Inline-level elements and inline boxes": it
   "participate[s] in [its] inline formatting context as a single opaque box", so `lb_child` emits one item
   and does not descend; the range is that item's index. Other kinds carrying this element are asserted
   against, not skipped, because this box owns nothing but its item (unlike `lb_box_items`, whose box owns its
   descendants' characters). False is "not in this run", as for `lb_box_items`: an atomic inside a child
   §9.2.1.1 breaks sits on one side of the break, and since it is never split it is on exactly one box, which
   the caller's closing count asserts. */
static bool lb_atomic_item(const TextRunMeasure *m, lxb_dom_element_t *el, size_t count, size_t *at)
{
    size_t i, found = 0;

    for (i = 0; i < count; i++) {
        if (text_run_measure_item_style(m, i) != el) continue;
        DCHECK(text_run_measure_item_is_atomic(m, i),
               "an ATOMIC INLINE-LEVEL box owns a run item that is not the atomic one — a character, a forced "
               "break, or one of the two box EDGES core/layout/line_box.c brackets an inline box's content "
               "with. CSS 2.2 §9.2.2 makes this box \"a single opaque box\" and CSS 2.1 §3.1 puts a replaced "
               "element's content \"outside the scope of the CSS formatting model\", so `lb_child` emits its "
               "one item and does not descend — an item of any other kind carrying this element is that walk "
               "having collected an inside this box does not have");
        *at = i;
        found++;
    }
    DCHECK(found <= 1,
           "an ATOMIC INLINE-LEVEL box has MORE THAN ONE run item in the formatting context that collected "
           "it. `lb_child` emits one (`text_run_measure_add_atomic`, css-text-3 §5.5 \"Line Breaking "
           "Details\"' \"each replaced element or other atomic inline\") and returns without descending, so a "
           "count above one is two walks through one accumulator. A count of ZERO is not a defect here and is "
           "not asserted against: it is this box being on another of CSS 2.2 §9.2.1.1's boxes, which the "
           "caller's own count over all of them settles");
    return found == 1;
}

/* The one run item of a `br` or `wbr`, by the same rule; false is "not in this run". */
static bool lb_break_item(const TextRunMeasure *m, lxb_dom_element_t *el, size_t count, size_t *at)
{
    size_t i;

    for (i = 0; i < count; i++)
        if (text_run_measure_item_is_break_of(m, i, el)) {
            *at = i;
            return true;
        }
    return false;
}

/* One block-axis edge of the block-level boxes between `above` and `below`, two of §9.2.1.1's boxes that follow one
   another in an inline box's fragments: the border edge of the box at `at`, its first or (`far`) its last. An anonymous
   table's box reaches the neighbouring anonymous box. False ("not yet") when its place or extent was deferred. */
static bool lb_breaking_edge_ask(lxb_dom_node_t *at, const LbBox *above, const LbBox *below, bool far, CssPx *out)
{
    lxb_dom_element_t *box;
    CssPx top, height;

    if (at->type != LXB_DOM_NODE_TYPE_ELEMENT || box_tree_child_is_generated(box_tree_member_at(at))) {
        *out = far ? below->origin_y : css_px_add(above->origin_y, above->height);
        return true;
    }
    box = lxb_dom_interface_element(at);
    if (!block_flow_child_top_ask(box, &top)) return false;
    *out = top;
    if (!far) return true;
    if (!(table_wrapper_generates(css_computed_display(box)) ? block_flow_table_wrapper_height_ask(box, &height)
                                                             : used_value_border_edge_ask(box, true, &height)))
        return false;
    *out = css_px_add(top, height);
    return true;
}

/* The fragments of `line_box_inline_fragments_ask`, with those of the anonymous block boxes `line_box_inline_boxes_ask`
   adds when `boxes`. */
static bool lb_inline_fragments_ask(lxb_dom_element_t *el, bool boxes, lxb_dom_element_t **establishing,
                                    LineBoxFragment **out, size_t *count)
{
    LbFill *f;
    const LbLineFacts *facts;
    const TextRunLine *lines;
    /* NULL so the first growth is the same call as every later one (`realloc(NULL, n)` is `malloc(n)`). */
    LineBoxFragment *frags = NULL;
    LbContext ctx;
    lxb_dom_element_t *style;
    CssPx lead, trail;
    CssPx before = css_px(0.0), after = css_px(0.0), drop = css_px(0.0), extent = css_px(0.0), across;
    /* §10.8.1's split of this box's margin box at its own baseline, zero for a box the section gives no
       baseline, so the atomic composition below is one arithmetic over both shapes. */
    CssPx below = css_px(0.0);
    size_t n, i, b, nf = 0, prev = 0;
    bool atomic, brk, any = false;
    /* The element whose font and baseline the fragment has: a phrasing break is text of its parent. */
    lxb_dom_element_t *content = el;

    DCHECK(el != NULL && establishing != NULL && out != NULL && count != NULL,
           "CSSOM VIEW §6's box fragments were asked for with no element or nowhere to report them");
    DCHECK(css_computed_display_is(el, CSS_KEYWORD_INLINE) || css_computed_display_is(el, CSS_KEYWORD_INLINE_BLOCK) ||
               css_computed_display_is(el, CSS_KEYWORD_INLINE_GRID) ||
               lb_is_inline_flex(css_computed_display(el)),
           "CSSOM VIEW §6's box fragments were asked for a box that `lb_child` does not put on a line: neither "
           "`inline`, `inline-block`, `inline-grid` nor `inline-flex`. The caller's own step (core/dom/"
           "element_view.h's fragment kind, core/layout/flow_position.c's placement) classifies first, so the "
           "two lists have come apart");
    /* Which delimitation this box's fragments take; `display` decides only half. CSS 2.2 §9.2.2:
       "Inline-level boxes that are not inline boxes (such as replaced inline-level elements, inline-block
       elements, and inline-table elements) are called atomic inline-level boxes because they participate in
       their inline formatting context as a single opaque box". HTML §15.4 "Replaced elements" makes an `img`,
       `iframe`, `video` or `input` replaced while its `display` stays `inline`; an `inline-block` is atomic by
       `display` alone, replaced or not (§10.3.10: "Exactly as inline replaced elements."). css-text-3 §5.5
       "Line Breaking Details" treats the class alike ("a soft wrap opportunity before and after each replaced
       element or other atomic inline"), so `lb_child` collects one item and the fragment is delimited by its
       index. A single opaque box is never the box §9.4.2 "split[s] into several boxes", so it is exactly one
       fragment, which the closing assert checks. */
    atomic = replaced_element_of(el).replaced || css_computed_display_is(el, CSS_KEYWORD_INLINE_BLOCK) ||
             css_computed_display_is(el, CSS_KEYWORD_INLINE_GRID) ||
             lb_is_inline_flex(css_computed_display(el));
    /* HTML §15.3.4's `br` and `wbr` are one item each with no edges (core/layout/phrasing_break.h). Chrome
       159.0.8154.112 reports a `br` as a zero-width rectangle at its line's end, as tall as its parent's font's
       ascent and descent, whatever its own box properties say. A `wbr` gets the same rectangle here, for a caller
       that places it; getClientRects() reports none (core/dom/element_view.c). */
    brk = !atomic && phrasing_break_of(el) != PHRASING_BREAK_NONE;
    if (brk) content = lb_box_parent(el);
    lb_require_horizontal_tb(el);
    if (!lb_establishing_context(lxb_dom_interface_node(el), &ctx)) return false;
    style = ctx.style;
    lb_require_horizontal_tb(style);
    *establishing = style;
    /* §6's step 3 asks for the border area and the run carries the margin one (an edge item is css-sizing-3
       §2.2's outer size, "based on the outer size of the box"), so the two margins come off, and which fragment
       each comes off is CSS 2.2 §9.4.2's sentence: "when an inline box is split, margins, borders, and padding
       have no visual effect where the split occurs (or at any split, when there are several)". The leading
       margin is on the fragment with the opening edge and the trailing one on the fragment with the closing
       edge; middle fragments run edge to edge. §9.2.1.1's split is read the same way, through `lb_box_items`'
       report of which fragments carry which edge. An atomic inline's one item is its margin box
       (`used_value_margin_edge_px`; §9.4.2: "horizontal margins, borders, and padding are respected between
       these boxes"), and it is unsplit, so both margins come off its one fragment. */
    lead = brk ? css_px(0.0) : used_value_px(el, "margin-left");
    trail = brk ? css_px(0.0) : used_value_px(el, "margin-right");
    if (atomic) {
        /* CSS 2.2 §10.8.1's `vertical-align` definition decides an atomic inline's block axis, not §10.6.1: "For
           all other elements, the box used for alignment is the margin box", and `baseline`: "Align the
           baseline of the box with the baseline of the parent box. If the box does not have a baseline, align
           the bottom margin edge with the parent's baseline." `lb_atomic_aligned_extent` returns the margin box
           split at the box's own baseline, which the line walk aligned. A replaced element has none, so `below`
           is zero and its bottom margin edge is on its own baseline; a non-replaced `inline-block` has the one
           §10.8.1 puts inside it ("The baseline of an 'inline-block' is the baseline of its last line box in the normal flow, unless it has
           either no in-flow line boxes or if its 'overflow' property has a computed value other than 'visible',
           in which case the baseline is the bottom margin edge"), so its margin box hangs `below` further down.
           CSS 2.2 writes the `line-height` and `vertical-align` definitions under the §10.8.1 heading, the last
           in the chapter, so all three sentences lie inside §10.8.1. */
        /* The read is outside the loop because the split is a fact about the box, and a single opaque box has
           one line. It is the call `lb_line_walk_item` makes for this box, so the line and the fragment come from
           one reading of §10.8's step 1. §8.1's nesting is the rest: the border area's far edge is the bottom
           margin edge less `margin-bottom`, and its near edge one used border-edge extent further up (§10.6.2
           "Inline replaced elements, block-level replaced elements in normal flow, 'inline-block' replaced
           elements in normal flow and floating replaced elements" for a replaced box, §10.6.6 "Complicated
           cases"' redirection to §10.6.7 for a non-replaced `inline-block`, through core/layout/used_value.h). */
        if (!lb_atomic_ask(el) || !used_value_border_edge_ask(el, false, &across)) {
            layout_job_scratch_free(ctx.box);
            return false;
        }
        below = lb_atomic_aligned_extent(el).below;
        drop = used_value_px(el, "margin-bottom");
        extent = used_value_border_edge_px(el, true);
    } else if (!brk) {
        /* CSS 2 §8.1 "Box dimensions"' two nestings between this box's content area and its border area on the
           block axis, stated over the content area by §10.6.1 ("the vertical padding, border and margin of an
           inline, non-replaced box start at the top and bottom of the content area"). Read once: §9.4.2's split
           ("no visual effect where the split occurs") cuts the inline axis and leaves both block-axis edges on
           every fragment. */
        before = css_px_add(lb_border_px(el, "top"), used_value_px(el, "padding-top"));
        after = css_px_add(lb_border_px(el, "bottom"), used_value_px(el, "padding-bottom"));
    }
    /* One pass per §9.2.1.1 box this element has a fragment on; the concatenation is content order because
       block_flow.h enumerates its boxes in tree order and each fill partitions its box's content into lines in
       order, which is CSSOM View §6's "DOMRect objects in content order, one for each box fragment". For an
       element the section does not break the loop runs once.
       The run is filled, not the child list: in a mixed container a fill over the whole child list would flow
       this box's items with every other run's, on line boxes that do not exist, and two boxes separated by a
       block-level box are filled separately for the same reason. The stack is seeded at each box's own top
       content edge, keeping coordinates in line_box.h's frame (offsets from the container's content box) while
       lines are measured inside their box; the seed is zero for the unmixed shape. */
    for (b = 0; b < ctx.n; b++) {
        if (!line_box_atomics_ask(style, ctx.box[b].run, ctx.box[b].avail) ||
            !line_box_extents_ask(style, ctx.box[b].run, ctx.box[b].avail) ||
            !lb_aligns_ask(style, ctx.box[b].run, ctx.box[b].avail)) {
            layout_job_scratch_free(ctx.box);
            return false;
        }
    }
    for (b = 0; b < ctx.n; b++) {
        size_t lo_item, hi_item;
        bool has_open, has_close, present;

        f = lb_layout(style, ctx.box[b].run, ctx.box[b].avail);
        n = f->n;
        lines = f->lines;
        CHECK(n >= 1,
              "CSS 2.2 §9.4.2's fill produced NO line box for one of CSS 2.2 §9.2.1.1 \"Anonymous block boxes\"' "
              "boxes. \"Line boxes are created as needed to hold inline-level content\" and the section generates "
              "one of these boxes only to wrap such content — `block_flow_run_generates_box` is the predicate that "
              "says so, and an empty answer is that predicate and this fill disagreeing about whether this run "
              "holds any");
        /* The item count is `lines[n - 1].to`, the partition's, because `text_run_fill_step` asserts its
           last line closes at the end of the collection. Both delimitations produce one half-open item range and
           the loop reads nothing else: an inline box's range is the boundaries §9.2.1.1's split left in this box
           plus its descendants' items between, an atomic's the one item of §9.2.2's "single opaque box". Either
           may answer "not on this box", a positive statement for an element on one side of a broken child. */
        lo_item = hi_item = 0;
        if (atomic || brk) {
            /* The lookup leaves `lo_item` untouched when there is no item here, so the `+ 1` is inside the arm that
               established it. */
            present = brk ? lb_break_item(&f->m, el, lines[n - 1].to, &lo_item)
                          : lb_atomic_item(&f->m, el, lines[n - 1].to, &lo_item);
            if (present) hi_item = lo_item + 1;
            has_open = has_close = true;
        } else {
            present = lb_box_items(&f->m, el, lines[n - 1].to, ctx.box[b].run,
                                   &lo_item, &hi_item, &has_open, &has_close);
        }
        if (!present) continue;
        /* One entry per line of this box, appended to the earlier boxes' fragments; `nf + n` is an upper
           bound, so the array is grown to it rather than counted twice. */
        frags = layout_job_scratch_realloc(frags, (nf + n + 1) * sizeof *frags);
        CHECK(frags != NULL, "out of memory reporting CSSOM VIEW §6's box fragments. There is one entry per line "
                             "box of one formatting context and the fragments are a subset of them, so a failure "
                             "here is the physical floor");
        if (boxes && any) {
            LineBoxFragment *between = &frags[nf++];

            between->inline_start = css_px(0.0);
            if (!used_value_content_ask(style, false, &between->inline_end) ||
                !lb_breaking_edge_ask(ctx.box[prev].run.end, &ctx.box[prev], &ctx.box[b], false, &between->block_start) ||
                !lb_breaking_edge_ask(ctx.box[b].run.after, &ctx.box[prev], &ctx.box[b], true, &between->block_end)) {
                layout_job_scratch_free(frags);
                layout_job_scratch_free(ctx.box);
                return false;
            }
        }
        any = true;
        prev = b;
        f = lb_layout(style, ctx.box[b].run, ctx.box[b].avail);
        lines = f->lines;
        facts = lb_fill_facts(f, style);
        for (i = 0; i < n; i++) {
            LbExtent e = facts[i].e;
            /* §9.4.2's stacking position, seeded at this box's own top content edge. */
            CssPx top = css_px_add(ctx.box[b].origin_y, facts[i].top);

            if (lines[i].from < hi_item && lines[i].to > lo_item) {
                size_t lo = lines[i].from > lo_item ? lines[i].from : lo_item;
                size_t hi = lines[i].to < hi_item ? lines[i].to : hi_item;
                CssPx align = lb_fill_align(f, i);
                /* The offset along the line is inside the box holding it, and `ctx.box[b].origin_x` is that box's
                   inline-start content edge inside the container: zero by §9.2.1.1's initial values under
                   §10.3.3, added for the reason `LbContext` gives, and read per box because a split element's
                   fragments are on several boxes. */
                CssPx left, right;
                CssPx start, end;

                lb_visual_extent(f, i, lo, hi, &left, &right);
                start = css_px_add(ctx.box[b].origin_x, css_px_add(align, left));
                end = css_px_add(ctx.box[b].origin_x, css_px_add(align, right));
                /* The line's baseline, its maximum `A'` (`e.above`) below its top, from which every box on it
                   hangs its content area. */
                CssPx baseline = css_px_add(top, e.above);

                if (has_open && lo == lo_item) start = css_px_add(start, lead);
                if (has_close && hi == hi_item) end = css_px_sub(end, trail);
                frags[nf].inline_start = start;
                frags[nf].inline_end = end;
                DCHECK(frags[nf].inline_end.px >= frags[nf].inline_start.px,
                       "a box fragment's END is before its START along the line. Both are "
                       "`text_run_measure_line_offset` over the SAME line at two bounds and that walk is a sum of "
                       "non-negative advances and non-negative box edges, so a decreasing prefix is an advance "
                       "measure or an edge that lost its sign");
                if (atomic) {
                    /* §10.8's step 2 over this box: its bottom margin edge is `below` beneath its own baseline,
                       which is `lb_line_shift` above the line's, and CSS 2 §8.1 nests the border area inside it,
                       ending one `margin-bottom` above that edge and beginning one used border-edge extent further
                       up. */
                    CssPx margin_bottom_edge = css_px_sub(css_px_add(baseline, below), lb_line_shift(f, i, el));

                    frags[nf].block_end = css_px_sub(margin_bottom_edge, drop);
                    frags[nf].block_start = css_px_sub(frags[nf].block_end, extent);
                    /* The one place this rectangle and core/layout/used_value.h can disagree, asserted. The block
                       axis is that component's extent by construction; the inline axis is
                       `text_run_measure_line_offset` at two adjacent item bounds less the two horizontal margins,
                       and must equal the used border-edge extent CSSOM View §6's step 3 reports for this element
                       through core/dom/element_view.c's one-fragment arm. It catches the item sized off another
                       element, an index naming the wrong item, or css-text-3 §4.1.2's trimming reaching between
                       adjacent bounds; the tolerance is IEEE-754's, as in `lb_strut_extent`. Which section sized
                       the box (§10.3.2 "Inline, replaced elements", §10.3.9 "'Inline-block', non-replaced
                       elements in normal flow", or §10.3.10's delegation to §10.3.2) is not its question: both
                       sides read used_value.h, so it tests that the item and the margins describe one element. */
                    DCHECK(lb_close(css_px_sub(frags[nf].inline_end, frags[nf].inline_start).px,
                                    across.px),
                           "an ATOMIC INLINE-LEVEL box's fragment is a different width along the line than CSS 2.1 "
                           "§10.3's used BORDER EDGE for it — §10.3.2 \"Inline, replaced elements\" for a replaced "
                           "box, §10.3.9 \"'Inline-block', non-replaced elements in normal flow\" for a "
                           "non-replaced `inline-block`, and §10.3.10 \"'Inline-block', replaced elements in "
                           "normal flow\" (\"Exactly as inline replaced elements.\") for the third. The run item "
                           "carries "
                           "`used_value_margin_edge_px` — CSS 2.2 §9.4.2's \"horizontal margins, borders, and "
                           "padding are respected between these boxes\" — so its span at two ADJACENT item bounds "
                           "less the box's own two horizontal margins is that same nesting read back through CSS 2 "
                           "§8.1, and a disagreement is the item having been sized for a different element than "
                           "the margins were read for");
                } else {
                    /* §10.6.1's content area from the first available font's `A` and `D`, with CSS 2 §8.1's
                       padding and border outside it: "the vertical padding, border and margin of an inline,
                       non-replaced box start at the top and bottom of the content area, and has nothing to do with
                       the 'line-height'." The line's height is not read for this rectangle. */
                    CssPx own = css_px_sub(baseline, lb_line_shift(f, i, content));

                    frags[nf].block_start = css_px_sub(css_px_sub(own, css_font_ascent_px(content)), before);
                    frags[nf].block_end = css_px_add(css_px_add(own, css_font_descent_px(content)), after);
                    /* On a line box §9.4.2 treats as not existing Chrome 159.0.8154.112 gives it no height either. */
                    if (!facts[i].exists) frags[nf].block_start = frags[nf].block_end = top;
                }
                nf++;
            }
        }
    }
    layout_job_scratch_free(ctx.box);
    DCHECK(nf >= 1,
           "an inline-level box landed on NO line box of ANY of the boxes its formatting context was collected "
           "into. Its items are inside `[0, count)` of one of those fills and CSS 2.2 §9.4.2's fill PARTITIONS "
           "those items across its lines, so every item is on exactly one line — and `lb_anon_run` has already "
           "asserted that at least one of CSS 2.2 §9.2.1.1 \"Anonymous block boxes\"' boxes holds the child "
           "this box hangs below. An empty total is therefore either that partition having lost an item, which "
           "`text_run_fill_step` asserts it does not, or every one of those boxes having answered NOT "
           "PRESENT — which cannot be, since the child is in each of their runs and this box is inside the "
           "child");
    /* §9.2.2's "single opaque box" is the count, asserted: an atomic's item range is one index and the fill's
       lines partition the items, so it meets one line; and `lb_atomic_item` answers not present on every
       §9.2.1.1 box but its own, since the section breaks only inline boxes. A count above one is the fill
       putting one item on two lines, or this element collected into two anonymous block boxes. */
    DCHECK(!(atomic || brk) || nf == 1,
           "an ATOMIC INLINE-LEVEL box was reported as MORE THAN ONE box fragment. CSS 2.2 §9.2.2 "
           "\"Inline-level elements and inline boxes\" makes it \"a single opaque box\", so it is never the "
           "box §9.4.2 \"SPLIT[s] into several boxes … distributed across several line boxes\", and it is not "
           "one CSS 2.2 §9.2.1.1 \"Anonymous block boxes\" splits either — that section breaks an INLINE box "
           "around an in-flow block-level box, and an atomic participates \"as a single opaque box\". So a "
           "second fragment is §9.4.2's fill having put one item on two lines, or this element having been "
           "collected into two of the container's anonymous block boxes");
    *out = frags;
    *count = nf;
    return true;
}

/* One text fragment over items `[lo, hi)` of line `i` of box `b`, characters of one Text node whose box is
   `box` (`lo == hi` for a caret): the inline extent is their advance along the line, and the block extent the
   font's ascent and descent about the baseline their box's contents align to, as an inline box's content area
   is measured. */
static LineBoxFragment lb_text_fragment(LbFill *f, lxb_dom_element_t *style, const LbContext *ctx, size_t b,
                                        const LbLineFacts *facts, size_t i, size_t lo, size_t hi,
                                        lxb_dom_element_t *box)
{
    CssPx align = lb_fill_align(f, i);
    CssPx baseline = css_px_sub(css_px_add(css_px_add(ctx->box[b].origin_y, facts[i].top), facts[i].e.above),
                                lb_line_shift(f, i, box));
    LineBoxFragment out;

    CssPx left, right;

    lb_visual_extent(f, i, lo, hi, &left, &right);
    if (lo < hi) {
        /* A part of a text spans whole 1/64 px, rounded outwards, as Blink's FragmentItem::LocalRect has it
           (LayoutUnit::FromFloatEncompassRound over its caret positions). */
        bool empty = left.px == right.px;

        left = css_px_atom_enclosed("Blink LayoutUnit::FromFloatFloor: floor(px * 64) / 64", left, -1.0 / 64.0, 0.0,
                                    floor(left.px * 64.0) / 64.0);
        right = empty ? left
                      : css_px_atom_enclosed("Blink LayoutUnit::FromFloatCeil: ceil(px * 64) / 64", right, 0.0,
                                             1.0 / 64.0, ceil(right.px * 64.0) / 64.0);
    }
    out.inline_start = css_px_add(ctx->box[b].origin_x, css_px_add(align, left));
    out.inline_end = css_px_add(ctx->box[b].origin_x, css_px_add(align, right));
    out.block_start = css_px_sub(baseline, css_font_ascent_px(box));
    out.block_end = css_px_add(baseline, css_font_descent_px(box));
    return out;
}

/* Whether item `j` is a character of `text`, with its code unit range. */
static bool lb_item_of_text(const TextRunMeasure *m, size_t j, const lxb_dom_node_t *text, uint32_t *off,
                            uint32_t *len)
{
    const lxb_dom_node_t *src;

    if (!text_run_measure_item_is_text(m, j)) return false;
    return text_run_measure_item_source(m, j, &src, off, len) && src == text;
}

/* Named residual. Not covered: css-text-3's typographic character units beyond a surrogate pair (a grapheme
   cluster), which CSSOM View §9 also rounds a partial coverage out to. Next diff: grapheme cluster boundaries
   in core/layout/text_run.c's collection, as a per-item cluster start. Absence shows as a range over part of a
   combining sequence answering a rectangle narrower than the cluster it cuts. */
bool line_box_static_position_ask(lxb_dom_element_t *el, lxb_dom_element_t **establishing, CssPx *x, CssPx *y)
{
    LbContext ctx;
    lxb_dom_element_t *style;
    size_t b, i, k, found = 0;
    char ebuf[64];

    DCHECK(el != NULL && establishing != NULL && x != NULL && y != NULL,
           "css-position-3 §3.5.3's static position was asked with no element or nowhere to report it");
    DCHECKF(block_flow_static_box_on_line(el),
            "<%s> (display `%s`): a static position on a line was asked of a box whose hypothetical box is "
            "block-level or in a run with no line box, which CSS 2 §9.4.1's stack answers",
            lb_el_name(el, ebuf, sizeof ebuf), lb_el_display(el));
    lb_require_horizontal_tb(el);
    if (!lb_establishing_context(lxb_dom_interface_node(el), &ctx)) return false;
    style = ctx.style;
    lb_require_horizontal_tb(style);
    *establishing = style;
    for (b = 0; b < ctx.n; b++) {
        if (!line_box_atomics_ask(style, ctx.box[b].run, ctx.box[b].avail) ||
            !line_box_extents_ask(style, ctx.box[b].run, ctx.box[b].avail) ||
            !lb_aligns_ask(style, ctx.box[b].run, ctx.box[b].avail)) {
            layout_job_scratch_free(ctx.box);
            return false;
        }
    }
    for (b = 0; b < ctx.n; b++) {
        LbFill *f = lb_layout(style, ctx.box[b].run, ctx.box[b].avail);
        const LbLineFacts *facts = lb_fill_facts(f, style);
        size_t count = f->n > 0 ? f->lines[f->n - 1].to : 0;

        for (k = 0; k < count; k++)
            if (text_run_measure_item_is_placeholder(&f->m, k) && text_run_measure_item_style(&f->m, k) == el) break;
        if (k == count) continue;
        /* The line holding the placeholder, whose line-over side and the inline position it reached there are
           §3.5.3's rectangle: "spanning between the line-over/line-under sides of the line box that would have
           contained its 'hypothetical box' … and positioned at its inline-start static position". */
        for (i = 0; i < f->n && !(f->lines[i].from <= k && k < f->lines[i].to); i++)
            ;
        DCHECK(i < f->n, "a placeholder item lies on none of the fill's lines, which partition every item");
        *y = css_px_add(ctx.box[b].origin_y, facts[i].top);
        {
            CssPx left, right;

            lb_visual_extent(f, i, k, k, &left, &right);
            *x = css_px_add(ctx.box[b].origin_x, css_px_add(lb_fill_align(f, i), left));
        }
        found++;
    }
    layout_job_scratch_free(ctx.box);
    DCHECKF(found == 1,
            "<%s> (display `%s`): an absolutely positioned box with an inline-level hypothetical box left %zu "
            "placeholders in the runs of its formatting context; `lb_child` collects exactly one where its "
            "content order reaches it",
            lb_el_name(el, ebuf, sizeof ebuf), lb_el_display(el), found);
    return true;
}

bool line_box_text_fragments_ask(const lxb_dom_node_t *text, uint32_t start, uint32_t end,
                                 lxb_dom_element_t **establishing, LineBoxFragment **out, size_t *count)
{
    LbContext ctx;
    lxb_dom_element_t *style;
    LineBoxFragment *frags = NULL;
    size_t nf = 0, b, i, j;
    /* A collapsed range's caret: the first character of `text` at or after `start`, else the end of the last
       one before it, by (box, line, item). */
    bool has_caret = false, caret_after = false;
    size_t cb = 0, cl = 0, ci = 0;

    DCHECK(text != NULL && text->type == LXB_DOM_NODE_TYPE_TEXT && start <= end && establishing != NULL &&
               out != NULL && count != NULL,
           "CSSOM View §9's text rectangles were asked of no Text node, a reversed range, or nowhere to report");
    if (!lb_establishing_context((lxb_dom_node_t *)text, &ctx)) return false;
    style = ctx.style;
    lb_require_horizontal_tb(style);
    for (b = 0; b < ctx.n; b++) {
        if (!line_box_atomics_ask(style, ctx.box[b].run, ctx.box[b].avail) ||
            !line_box_extents_ask(style, ctx.box[b].run, ctx.box[b].avail) ||
            !lb_aligns_ask(style, ctx.box[b].run, ctx.box[b].avail)) {
            layout_job_scratch_free(ctx.box);
            return false;
        }
    }
    for (b = 0; b < ctx.n; b++) {
        LbFill *f = lb_layout(style, ctx.box[b].run, ctx.box[b].avail);
        const LbLineFacts *facts = lb_fill_facts(f, style);

        for (i = 0; i < f->n; i++) {
            size_t lo = SIZE_MAX, hi = 0;
            uint32_t off, len;

            for (j = f->lines[i].from; j < f->lines[i].to; j++) {
                if (!lb_item_of_text(&f->m, j, text, &off, &len)) continue;
                if (start == end) {
                    if (caret_after) continue;
                    has_caret = true;
                    cb = b;
                    cl = i;
                    ci = j;
                    if (off + len > start) caret_after = true;
                    else ci = j + 1;
                    continue;
                }
                /* A partly covered code unit pair is covered whole, as a grapheme cluster is below: CSSOM View §9's "the
                   full typographic character unit must be included". */
                if (off >= end || off + len <= start) continue;
                if (lo == SIZE_MAX) lo = j;
                hi = j + 1;
            }
            if (lo == SIZE_MAX) continue;
            text_run_measure_item_unit(&f->m, &lo, &hi);
            frags = layout_job_scratch_realloc(frags, (nf + 1) * sizeof *frags);
            CHECK(frags != NULL, "out of memory reporting CSSOM View §9's text rectangles");
            frags[nf++] = lb_text_fragment(f, style, &ctx, b, facts, i, lo, hi,
                                           text_run_measure_item_style(&f->m, lo));
        }
    }
    if (has_caret) {
        LbFill *f = lb_layout(style, ctx.box[cb].run, ctx.box[cb].avail);
        const LbLineFacts *facts = lb_fill_facts(f, style);

        DCHECK(nf == 0, "a collapsed range's caret was placed beside a selection's rectangles");
        frags = layout_job_scratch_alloc(sizeof *frags);
        CHECK(frags != NULL, "out of memory reporting CSSOM View §9's caret rectangle");
        frags[nf++] = lb_text_fragment(f, style, &ctx, cb, facts, cl, ci, ci,
                                       box_tree_text_style(text));
    }
    layout_job_scratch_free(ctx.box);
    *establishing = style;
    *out = frags;
    *count = nf;
    return true;
}

/* The characters of the context of `run`, whose content starts at (`ox`, `oy`), after the `*n` of `v`: the grown array. */
static LineBoxCharacter *lb_characters(lxb_dom_element_t *style, BlockFlowRun run, LineBoxAvailableWidth avail, CssPx ox,
                                       CssPx oy, size_t *lines, LineBoxCharacter *v, size_t *n, size_t *cap)
{
    LbFill *f = lb_layout(style, run, avail);
    const LbLineFacts *facts = lb_fill_facts(f, style);
    const TextRunVisualLine *vis;
    size_t i, j;

    for (i = 0; i < f->n; i++, ++*lines) {
        CssPx start = css_px_add(ox, lb_fill_align(f, i));

        vis = lb_visual_line(f, i);
        for (j = f->lines[i].from; j < f->lines[i].to; j++) {
            bool breaks = text_run_measure_item_is_forced_break(&f->m, j);
            LineBoxCharacter c = { .length = 1, .cp = '\n', .line = *lines, .forced_break = breaks };

            if (breaks) c.node = text_run_measure_item_break_source(&f->m, j, &c.offset);
            else if (!text_run_measure_item_is_text(&f->m, j) ||
                     !text_run_measure_item_source(&f->m, j, &c.node, &c.offset, &c.length))
                continue;
            if (c.node == NULL) continue;
            if (!breaks) c.cp = text_run_measure_item_cp(&f->m, j);
            c.left = css_px_add(start, text_run_visual_line_left(vis, j));
            c.right = breaks ? c.left : css_px_add(start, text_run_visual_line_right(vis, j));
            c.top = css_px_add(oy, facts[i].top);
            c.bottom = css_px_add(c.top, css_px_add(facts[i].e.above, facts[i].e.below));
            c.baseline = css_px_add(c.top, facts[i].e.above);
            c.rtl = text_run_visual_line_rtl(vis, j);
            if (*n == *cap) {
                *cap = *cap ? 2 * *cap : 64;
                v = layout_job_scratch_realloc(v, *cap * sizeof *v);
                CHECK(v != NULL, "out of memory reporting an inline formatting context's characters");
            }
            v[(*n)++] = c;
        }
    }
    return v;
}

size_t line_box_run_characters(lxb_dom_element_t *style, BlockFlowRun run, LineBoxAvailableWidth avail,
                               LineBoxCharacter **out)
{
    size_t n = 0, cap = 0, lines = 0;

    LAYOUT_READ(line_box_text_ask(style, run, avail));
    *out = lb_characters(style, run, avail, css_px(0), css_px(0), &lines, NULL, &n, &cap);
    return n;
}

/* Whether `n` is on a line at all: not a text of white space between a block container's blocks, `*container` then (CSS 2.2
   §9.2.2.1 "Anonymous inline boxes"). */
static bool lb_text_has_box_ask(const lxb_dom_node_t *n, lxb_dom_element_t **container, bool *has)
{
    lxb_dom_element_t *p;
    BoxTreeChild c;
    bool context;

    *has = true;
    if (n->type != LXB_DOM_NODE_TYPE_TEXT) return true;
    c = box_tree_child_of_node((lxb_dom_node_t *)n);
    p = box_tree_parent(c);
    if (p == NULL || !cssom_style_ask(p)) return p == NULL;
    if (!block_flow_display_is_block_container(css_computed_display(p))) return true;
    if (!block_flow_establishes_inline_context_ask(p, &context)) return false;
    if (context || block_flow_child_kind(p, c) == BLOCK_FLOW_CHILD_INLINE) return true;
    *container = p;
    *has = false;
    return true;
}

bool line_box_characters_ask(const lxb_dom_node_t *subject, lxb_dom_element_t **establishing, LineBoxCharacter **out,
                             size_t *count)
{
    size_t cap = 0, lines = 0, b;
    bool on_a_line;
    LbContext ctx;

    DCHECK(subject != NULL && establishing != NULL && out != NULL && count != NULL,
           "an inline formatting context's characters were asked of no node or nowhere to report them");
    *out = NULL;
    *count = 0;
    if (!lb_text_has_box_ask(subject, establishing, &on_a_line)) return false;
    if (!on_a_line) return true;
    if (!lb_establishing_context((lxb_dom_node_t *)subject, &ctx)) return false;
    lb_require_horizontal_tb(ctx.style);
    for (b = 0; b < ctx.n; b++) {
        if (!line_box_text_ask(ctx.style, ctx.box[b].run, ctx.box[b].avail) ||
            !lb_aligns_ask(ctx.style, ctx.box[b].run, ctx.box[b].avail)) {
            layout_job_scratch_free(ctx.box);
            return false;
        }
    }
    for (b = 0; b < ctx.n; b++)
        *out = lb_characters(ctx.style, ctx.box[b].run, ctx.box[b].avail, ctx.box[b].origin_x, ctx.box[b].origin_y, &lines,
                             *out, count, &cap);
    layout_job_scratch_free(ctx.box);
    *establishing = ctx.style;
    return true;
}

bool line_box_inline_fragments_ask(lxb_dom_element_t *el, lxb_dom_element_t **establishing,
                                   LineBoxFragment **out, size_t *count)
{
    return lb_inline_fragments_ask(el, false, establishing, out, count);
}

bool line_box_inline_boxes_ask(lxb_dom_element_t *el, lxb_dom_element_t **establishing, LineBoxFragment **out,
                               size_t *count)
{
    return lb_inline_fragments_ask(el, true, establishing, out, count);
}

size_t line_box_inline_fragments(lxb_dom_element_t *el, lxb_dom_element_t **establishing,
                                 LineBoxFragment **out)
{
    size_t n = 0;

    LAYOUT_READ(line_box_inline_fragments_ask(el, establishing, out, &n));
    return n;
}

bool line_box_inline_margin_span_ask(lxb_dom_element_t *el, lxb_dom_element_t **establishing,
                                     bool vertical, CssPx *lo, CssPx *hi)
{
    LineBoxFragment *frags = NULL;
    size_t n, i;

    DCHECK(el != NULL && establishing != NULL && lo != NULL && hi != NULL,
           "CSS 2.2 §9.4.2's margin span of an inline box was asked for with no element, nowhere to report the "
           "formatting context it is in, or nowhere to report one of the two edges");
    /* The replacedness half of "non-replaced inline box", asked here because this entry's block axis is what
       divides them and `line_box_inline_fragments` admits replaced elements (one opaque item). The vertical
       arm reports the border area as the margin edge on CSS 2.2 §8.3 "Margin properties"' exception
       ("vertical margins will not have any effect on non-replaced inline elements"); a replaced element's
       vertical margins do take effect, and its caller composes an origin plus an extent
       (core/layout/scrolling_area.c; §10.3.2 and §10.6.2), so this is an assert, not an arm. */
    DCHECK(!replaced_element_of(el).replaced,
           "CSS 2.2 §9.4.2's margin span was asked for a REPLACED inline element. §8.3 \"Margin properties\"' "
           "exception — \"these properties apply to all elements, but VERTICAL MARGINS WILL NOT HAVE ANY "
           "EFFECT ON NON-REPLACED INLINE ELEMENTS\" — is what lets the block arm below report a border area "
           "as a margin edge, and it does not cover this box: HTML §15.4 \"Replaced elements\" makes it "
           "replaced, so `margin-top` and `margin-bottom` are used values its margin edge is outside of. It "
           "also does not need this entry at all — CSS 2.1 §10.3.2 and §10.6.2 give it both extents and "
           "core/layout/flow_position.h gives it one origin, which is the composition "
           "core/layout/scrolling_area.c's own non-replaced-inline predicate routes it to");
    /* And the `display` half, which `line_box_inline_fragments`' own precondition (`inline` or
       `inline-block`) does not supply. An `inline-block` is §9.2.2's atomic box with a used `width` (§10.3.9
       "'Inline-block', non-replaced elements in normal flow") and `height` (§10.6.6 "Complicated cases": "for
       'inline-block' elements, the margin box is used when calculating the height of the line box"), so the
       block arm would drop both vertical margins. It is a routing invariant: core/layout/scrolling_area.c's
       `sa_is_non_replaced_inline` sends every other box to the origin-plus-extent composition first. */
    DCHECK(css_computed_display_is(el, CSS_KEYWORD_INLINE),
           "CSS 2.2 §9.4.2's margin span was asked for a box whose computed `display` is not `inline`. §8.3 "
           "\"Margin properties\"' exception — \"these properties apply to all elements, but VERTICAL MARGINS "
           "WILL NOT HAVE ANY EFFECT ON NON-REPLACED INLINE ELEMENTS\" — is what lets the block arm below "
           "report §10.6.1 \"Inline, non-replaced elements\"' border area AS a margin edge, and an "
           "`inline-block` is not that box: §9.2.2 \"Inline-level elements and inline boxes\" makes it an "
           "ATOMIC inline-level box, §10.3.9 \"'Inline-block', non-replaced elements in normal flow\" gives it "
           "a used `width` and §10.6.6 \"Complicated cases\" a used `height` — which states the effect this "
           "arm would drop in its own words, \"for 'inline-block' elements, the margin box is used when "
           "calculating the height of the line box\". It needs ONE ORIGIN PLUS ONE EXTENT instead, which is "
           "what core/layout/scrolling_area.c routes every box its `sa_is_non_replaced_inline` refuses to — so "
           "reaching here is that classification and this entry's precondition having come apart");
    if (!line_box_inline_fragments_ask(el, establishing, &frags, &n)) return false;
    CHECK(n >= 1 && frags != NULL,
          "CSS 2.2 §9.4.2's fragments were reported as NONE for an inline box that generates one. That entry's "
          "own closing assert makes a zero count impossible — the box's two edge items are content the fill "
          "partitions and every item is on exactly one line — so this is that contract having been broken "
          "between two functions of one file");
    if (vertical) {
        /* CSS 2.2 §8.3: "vertical margins will not have any effect on non-replaced inline elements", so the
           margin edge on this axis is §10.6.1's border area and every fragment carries its own. */
        *lo = frags[0].block_start;
        *hi = frags[0].block_end;
        for (i = 1; i < n; i++) {
            *lo = css_px_min(*lo, frags[i].block_start);
            *hi = css_px_max(*hi, frags[i].block_end);
        }
    } else if (phrasing_break_of(el) != PHRASING_BREAK_NONE) {
        *lo = frags[0].inline_start;
        *hi = frags[0].inline_end;
    } else {
        /* §9.4.2's split sentence decides which coordinate each fragment contributes: the first fragment's
           start and the last's end are the box's boundaries, every other edge a split where "margins, borders,
           and padding have no visual effect". The two ends are the seed, not loop operands, because of negative
           margins: with `margin-left: -20px` the first fragment's margin edge is inside its border edge, and
           that border edge is a coordinate no margin edge of this box occupies. */
        *lo = css_px_sub(frags[0].inline_start, used_value_px(el, "margin-left"));
        *hi = css_px_add(frags[n - 1].inline_end, used_value_px(el, "margin-right"));
        for (i = 1; i < n; i++) *lo = css_px_min(*lo, frags[i].inline_start);
        for (i = 0; i + 1 < n; i++) *hi = css_px_max(*hi, frags[i].inline_end);
        /* A negative margin wider than the box leaves its margin box no width. */
        *hi = css_px_max(*hi, *lo);
    }
    layout_job_scratch_free(frags);
    DCHECKF(hi->px >= lo->px, "an inline box's margin span ends at %g, before its beginning at %g", hi->px, lo->px);
    return true;
}
