/* css-sizing-3 §5.1's intrinsic inline sizes over a box's own content. See intrinsic_size.h. */
#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/dom/dom.h>
#include <lexbor/html/html.h>

#include "check.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_length.h"
#include "core/html/html_form.h"
#include "core/layout/aspect_ratio.h"
#include "core/layout/box_subject.h"
#include "core/layout/containment.h"
#include "core/layout/block_flow.h"
#include "core/layout/box_tree.h"
#include "core/layout/flex_intrinsic_size.h"
#include "core/layout/grid_track.h"
#include "core/layout/flex_item.h"
#include "core/layout/inline_run_walk.h"
#include "core/layout/item_edges.h"
#include "core/layout/intrinsic_size.h"
#include "core/layout/layout_text_control.h"
#include "core/layout/layout_job.h"   /* the intrinsic size record of the job holding the thread */
#include "core/layout/layout_theme.h"
#include "core/layout/phrasing_break.h"
#include "core/layout/replaced_element.h"
#include "core/layout/scroll_bars.h"
#include "core/layout/scroll_container.h"
#include "core/layout/table_border_collapse.h"
#include "core/layout/table_box.h"
#include "core/layout/table_grid.h"
#include "core/layout/table_width.h"
#include "core/layout/text_run.h"
#include "core/layout/used_value.h"
#include <lexbor/core/base.h>   /* lexbor_malloc: the allocator the engine gives its refusal edge */
#include "core/timing/thread_work.h"   /* the residency span a paid answer is re-derived in */
#include "solver/metrics.h"   /* `_layoutRunMeasures`, `_layoutRunMeasuredAgain`, `_layoutAnswersShed` */

/* ---- One side of an inline box: one property table, two questions ----------------------------------------
   The three properties of one side are written once (CSS 2 §8.1 "Box dimensions": padding, border, margin),
   for both css-sizing-3 §2.2 "Intrinsic Size Contributions"' outer size ("auto margins are treated as zero")
   and CSS 2.2 §9.4.2 "Inline formatting contexts"' line ("horizontal margins, borders, and padding are
   respected between these boxes").
   The questions differ on a percentage, which css-sizing-3 §5.2.1 "Intrinsic Contributions of Percentage-Sized
   Boxes" answers both ways: in an intrinsic contribution the containing block's width is the output ("a cyclic
   percentage is resolved against zero for determining intrinsic size contributions"); for a line box, filled
   at a determined width, "Otherwise, the percentage is resolved against the containing block's size". Its note
   says these rules "specify the previously-undefined behavior of this cyclic case" CSS 2.1 §8.4 leaves
   undefined.
   Neither entry asks whether the percentage is cyclic: every box this walk reaches has the measured box as its
   containing block (`is_child` returns before an out-of-flow child), and §5.2.1's other "otherwise" bullet
   ("introduced due to a block-axis size other than a minimum size on the containing block") cannot apply to
   these width-relative properties. */
/* The four sides, indexed by physical axis (`IntrinsicAxis`, the caller's answer; see intrinsic_size.h) and
   then by `trailing` (bottom on the vertical axis). Consumers sum each pair, so which flow-relative start maps
   to which side does not matter here. The vertical row reuses the same arithmetic: every rule below (§8.3's
   `auto` margin, §5.2.1's zero basis, §8.4's padding clamp, §3.3's `border-box` subtraction) is stated of the
   property, not the axis. */
static const char *const IS_EDGE[2][2][3] = {
    { { "margin-left",  "padding-left",  "border-left-width"   },
      { "margin-right", "padding-right", "border-right-width"  } },
    { { "margin-top",    "padding-top",    "border-top-width"    },
      { "margin-bottom", "padding-bottom", "border-bottom-width" } },
};
enum { IS_EDGE_MARGIN, IS_EDGE_PADDING, IS_EDGE_BORDER };

/* The border width is the same on both sides of the split: css-backgrounds-3 §3.3 "Line Thickness: the
   border-width properties"' computed value is "absolute length, snapped as a border width", with no percentage
   or `auto`. */
static CssPx is_edge_border_px(lxb_dom_element_t *el, const char *name)
{
    CssLength len = css_computed_length(el, name);

    DCHECKF(len.kind == CSS_LENGTH_ABSOLUTE,
            "`%s` computed to something that is not an absolute length. css-backgrounds-3 §3.3 \"Line "
            "Thickness: the border-width properties\" gives every arm of that derivation an absolute result — "
            "0 for a `none`/`hidden` style, one of the three keywords' thicknesses, the absolutized length "
            "otherwise — so a percentage or a keyword here is a rule that did not run. core/layout/"
            "used_value.c's own surround asserts the same thing about the same six properties",
            name);
    return len.px;
}

/* css-sizing-3 §3.3 "Box Edges for Sizing: the box-sizing property"'s surround at one side: padding and border
   width at §5.2.1's zero basis, without the margin. Shared by §2.2's outer size (which adds the margin) and
   §3.3's `border-box` conversion (which subtracts this: "the padding and border of the box, but not its
   margins"). The subtraction is cited, not quoted, as in core/layout/table_column_width.c: the editions word
   the floor differently. */
static CssPx is_intrinsic_pad_border_px(lxb_dom_element_t *el, IntrinsicAxis axis, bool trailing)
{
    const char *const *side = IS_EDGE[axis][trailing ? 1 : 0];
    CssLength padding = css_computed_length(el, side[IS_EDGE_PADDING]);
    CssPx pad;

    /* §8.4's <padding-width> has no keyword, so the split is two-way. */
    if (padding.kind == CSS_LENGTH_ABSOLUTE) {
        pad = padding.px;
    } else {
        DCHECKF(padding.kind == CSS_LENGTH_PERCENTAGE || padding.kind == CSS_LENGTH_CALCULATED,
                "`%s` computed to a keyword. CSS 2.1 §8.4 \"Padding properties\"' <padding-width> grammar is a "
                "length or a percentage and nothing else",
                side[IS_EDGE_PADDING]);
        pad = css_length_resolve_pct(padding, css_px(0.0));
    }
    /* The floor is the property's range ("values for padding values cannot be negative"), reachable only
       through a math function: css-values-4 §9.1 "Numeric Functions" says "numeric functions returning
       out-of-range values never cause a declaration to become invalid" and clamps "at used value time
       otherwise". §5.2.1's zero basis is what makes `calc(50% - 10px)` negative here, and `calc(10px - 20px)`
       arrives absolute, so the clamp covers both arms. `css_px_max` keeps the environment facts, as in
       core/layout/used_value.c's padding arm. Margins are not clamped ("negative values for margin properties
       are allowed"). */
    return css_px_add(css_px_max(pad, css_px(0.0)), is_edge_border_px(el, side[IS_EDGE_BORDER]));
}

CssPx intrinsic_border_padding(lxb_dom_element_t *el, IntrinsicAxis axis)
{
    DCHECK(el != NULL, "an intrinsic pass's border and padding were asked for with no element");
    return css_px_add(is_intrinsic_pad_border_px(el, axis, false), is_intrinsic_pad_border_px(el, axis, true));
}

/* Question one: css-sizing-3 §5.2.1's intrinsic contribution at one side, where a percentage is cyclic and
   resolves against zero. `static`, so no used-value site can reach its zero. */
static CssPx is_intrinsic_edge_px(lxb_dom_element_t *el, IntrinsicAxis axis, bool trailing)
{
    const char *const *side = IS_EDGE[axis][trailing ? 1 : 0];
    CssLength margin = css_computed_length(el, side[IS_EDGE_MARGIN]);
    CssPx sum;

    /* §2.2's `auto` margin as zero, as CSS 2.1 §10.3.1 "Inline, non-replaced elements" does for the used value
       ("A computed value of 'auto' for 'margin-left' or 'margin-right' becomes a used value of '0'"); the only
       keyword §8.3's <margin-width> admits. */
    if (margin.kind == CSS_LENGTH_KEYWORD) {
        DCHECKF(margin.keyword == CSS_KEYWORD_AUTO,
                "`%s` computed to the keyword `%s`. CSS 2.1 §8.3 \"Margin properties\"' <margin-width> grammar "
                "admits a length, a percentage and `auto` and nothing else, so a fourth form is a declaration "
                "lexbor's own validation should have dropped",
                side[IS_EDGE_MARGIN], css_keyword_name(margin.keyword));
        sum = css_px(0.0);
    } else if (margin.kind == CSS_LENGTH_ABSOLUTE) {
        /* An absolute length carries no percentage, so it is the contribution as is. It does not go through
           `css_length_resolve_pct`, css-values-4 §10.11 "Computed Value"'s used-time simplification for the
           two percentage-carrying kinds, which refuses an absolute length (used_value.c and table_width.c
           split the same way). */
        sum = margin.px;
    } else {
        DCHECKF(margin.kind == CSS_LENGTH_PERCENTAGE || margin.kind == CSS_LENGTH_CALCULATED,
                "`%s` computed to none of the three shapes CSS 2.1 §8.3 \"Margin properties\" admits",
                side[IS_EDGE_MARGIN]);
        /* §5.2.1 resolves the percentage against zero, not the whole value (a cyclic preferred size is instead
           "treated … as that property's initial value"), so `margin-left: calc(10px + 50%)` contributes 10px.
           One basis serves both percentage-carrying kinds (css-values-4 §10.11; §5.6 "Mixing Percentages and
           Dimensions"). */
        sum = css_length_resolve_pct(margin, css_px(0.0));
    }
    return css_px_add(sum, is_intrinsic_pad_border_px(el, axis, trailing));
}

/* Question two: §5.2.1's "Otherwise, the percentage is resolved against the containing block's size", which
   is CSS 2.1 §8.3's and §8.4's ordinary basis and so core/layout/used_value.h's `used_value_px` (§10.3's
   per-box margin rules, §8.4's basis and clamp, §10.1's chain). The basis exists at the call: used values are
   derived per read from the flow's own tree. */
CssPx used_inline_box_edge_px(lxb_dom_element_t *el, bool trailing)
{
    /* The horizontal row, named: this is a line box's question, and a line runs along the inline axis, horizontal
       in the one writing mode laid out here. */
    const char *const *side = IS_EDGE[INTRINSIC_AXIS_HORIZONTAL][trailing ? 1 : 0];
    CssPx sum;

    DCHECK(el != NULL, "CSS 2.2 §9.4.2's line-box edge was asked for with no element");
    sum = used_value_px(el, side[IS_EDGE_MARGIN]);
    sum = css_px_add(sum, used_value_px(el, side[IS_EDGE_PADDING]));
    return css_px_add(sum, is_edge_border_px(el, side[IS_EDGE_BORDER]));
}

/* css-sizing-3 §5.2.1's floor on a replaced box's min-content contribution: "If the box also has a preferred
   aspect ratio, then this min-content contribution is floored by any <length-percentage> minimum size from the
   opposite axis—resolving any such percentage against zero—transferred through the preferred aspect ratio".
   A `min-height` that resolves to zero floors nothing; any other is refused. */
static void is_require_no_ratio_floor(lxb_dom_element_t *el)
{
    CssLength mh = css_computed_length(el, "min-height");
    ReplacedElement rep;
    char nbuf[160];

    if (mh.kind == CSS_LENGTH_KEYWORD) return;
    if (css_length_resolve_pct(mh, css_px(0.0)).px <= 0.0) return;
    rep = replaced_element_of(el);
    if (!rep.has_ratio) return;
    DFAILF("%s: css-sizing-3 §5.2.1 floors a replaced box's min-content contribution under a cyclic `width` "
           "by its `min-height` transferred through its preferred aspect ratio, and this box has both. BUILD "
           "the transfer (css-sizing-3 §3.3's box-sizing on each side of the ratio) beside "
           "used_value_replaced_contribution_px",
           box_subject(el, nbuf, sizeof nbuf));
}

/* Whether `name` on `el` is a percentage or a calculation carrying one: in the inline axis of an intrinsic pass,
   css-sizing-3 §5.2.1's cyclic percentage. */
static bool is_cyclic(lxb_dom_element_t *el, const char *name)
{
    CssLength len = css_computed_length(el, name);

    return len.kind == CSS_LENGTH_PERCENTAGE || len.kind == CSS_LENGTH_CALCULATED;
}

/* css-sizing-3 §5.2.1 "Intrinsic Contributions of Percentage-Sized Boxes"' cyclic percentage on a property of a
   replaced child that no pass below substitutes, refused: CSS 2.1 §8.4 and §10.4 resolve it against the
   containing block's width, which is this walk's output. The name is passed in so the message names it. */
static void is_require_acyclic(lxb_dom_element_t *el, const char *name)
{
    if (!is_cyclic(el, name)) return;
    DFAILF("css-sizing-3 §5.2.1 \"Intrinsic Contributions of Percentage-Sized Boxes\": this REPLACED child's "
           "`%s` is a percentage or a calculation carrying one, and it resolves against the containing block's "
           "width, which is the number this walk is computing; §5.2.1 resolves a cyclic min size or padding "
           "against zero for both contributions. BUILD that substitution: a vertical padding in "
           "used_value_replaced_contribution_px's pass, where the ratio arm reads the vertical surround, and a "
           "`min-width` as the floor of §5.1's ratio-only sizes. Not `used_value_content_px`: "
           "core/layout/line_box.c, core/html/html_image.c and core/frame/viewport.c read it outside any "
           "intrinsic pass, where the same percentage is not cyclic",
           name);
}

/* css-sizing-3 §5.2's declared-size step, defined with §9.4.1's stack: §9.4.2's walk applies the same steps
   to an atomic inline-level box, and one definition keeps them agreeing. */
static IntrinsicInlineSizes is_declared_inline_sizes(lxb_dom_element_t *ch, IntrinsicInlineSizes measured);

/* Whether `el` is css-sizing-3 §5.1's "undefined case of a replaced element whose height and width both behave
   as auto" with a preferred aspect ratio and no natural size, which §5.1's first replaced arm sizes. */
bool intrinsic_is_ratio_only(lxb_dom_element_t *el)
{
    ReplacedElement rep = replaced_element_of(el);

    return rep.has_ratio && !rep.has_width && !rep.has_height &&
           css_computed_length_is(el, "width", CSS_KEYWORD_AUTO) &&
           css_computed_length_is(el, "height", CSS_KEYWORD_AUTO);
}

/* CSS 2.2 §9.2.2 "Inline-level elements and inline boxes"' atomic inline-level box, as one item of this run:
   such boxes "participate in their inline formatting context as a single opaque box", with "a soft wrap
   opportunity before and after each replaced element or other atomic inline" (css-text-3 §5.5 "Line Breaking
   Details").
   The size is the margin box, composed here rather than read whole: core/layout/line_box.c's walk uses
   `used_value_margin_edge_px`, whose percentage basis is cyclic here. So it is `is_intrinsic_edge_px` for the
   horizontal edges (§2.2 outer size at §5.2.1's zero basis) plus `used_value_content_px` for CSS 2.1 §10.3.2
   "Inline, replaced elements"' content width, guarded by the refusals below. The edges are computed first:
   `used_value_content_px` reads `padding-left`/`padding-right` itself, and the edge calls have already
   checked they are absolute. Each size it reads is asked first, so it answers false ("not yet") with nothing
   added when one was deferred, and a resting drive stops there rather than driving it nested. */
static bool is_atomic_replaced(TextRunMeasure *m, lxb_dom_element_t *el)
{
    /* The other two properties §10.3.2's derivation reads that resolve against the containing block's width.
       The horizontal edges are the edge entry's; `margin-top`/`margin-bottom` are width-relative too but read
       by no arm of §10.3.2 or §10.4. `width`, `min-width` and `max-width` are §5.2.1's substitution below. */
    static const char *const CYCLIC[] = { "padding-top", "padding-bottom" };
    bool compressed = is_cyclic(el, "width") || is_cyclic(el, "max-width");
    CssPx lead, trail, min, max;
    size_t i;

    for (i = 0; i < sizeof CYCLIC / sizeof CYCLIC[0]; i++) is_require_acyclic(el, CYCLIC[i]);
    lead = is_intrinsic_edge_px(el, INTRINSIC_AXIS_HORIZONTAL, false);
    trail = is_intrinsic_edge_px(el, INTRINSIC_AXIS_HORIZONTAL, true);
    if (intrinsic_is_ratio_only(el)) {
        /* css-sizing-3 §5.1's first replaced arm is the one whose two sizes differ, and §5.2's contribution of
           a box with an `auto` preferred size is its pair under the box's own limits. is_declared_pair takes a
           cyclic `max-width` as its initial value, which is §5.2.1's max-content answer, and §5.1's min-content
           size is already zero; a cyclic `min-width` is refused. */
        IntrinsicInlineSizes in;

        is_require_acyclic(el, "min-width");
        if (!intrinsic_inline_sizes_ask(el)) return false;
        in = is_declared_inline_sizes(el, intrinsic_contribution_inline_sizes(el));

        min = in.min_content;
        max = in.max_content;
    } else if (compressed || is_cyclic(el, "min-width")) {
        /* css-sizing-3 §5.2.1 for a replaced box's cyclic inline sizes, each contribution CSS 2.1 §10.3.2 and
           §10.4 run with the substitution used_value_replaced_contribution_px states. */
        if (compressed) is_require_no_ratio_floor(el);
        min = used_value_replaced_contribution_px(el, true);
        max = used_value_replaced_contribution_px(el, false);
    } else {
        /* One number as both of css-sizing-3 §2.1's contributions: §5.1 separates them only by a zero or
           infinite containing block in that axis, and no arm of CSS 2.2 §10.3.2 "Inline, replaced elements"
           reads the containing block's inline size (see `is_replaced_sizes`). */
        if (!used_value_content_ask(el, false, &min)) return false;
        max = min;
    }
    /* The edges resolve cyclic percentages to zero, one answer for both ("For the min size properties, as well
       as for margins and paddings (and gutters), a cyclic percentage is resolved against zero for determining
       intrinsic size contributions"). */
    text_run_measure_add_atomic(m, el, css_px_add(css_px_add(lead, min), trail),
                                css_px_add(css_px_add(lead, max), trail));
    return true;
}

/* What `is_child` left for its caller, as core/layout/line_box.c's `lb_child` answers it: nothing more, a text
   node whose characters are the next items, an inline box whose opening edge it emitted and whose box-tree
   children are next, or "not yet" for an atomic inline whose own sizes are not ready, with nothing added. Both
   classify the same inline formatting context and must agree on which children are in it; a block-level child
   is unreachable from either, because core/layout/block_flow.h's run ends before one at any depth. */
typedef enum { IS_CHILD_PLACED = 0, IS_CHILD_TEXT, IS_CHILD_SEQUENCE, IS_CHILD_INLINE_BOX, IS_CHILD_NOT_YET } IsChildNext;

/* CSS 2.2 §9.5's floats of one run as its intrinsic sizes see them. Between two forced breaks, the floats at the
   top of the line sit beside its content and add to its max-content size, left and right; a float that clears a
   side already holding one of them goes below the line's top, as does every float after it, and those form rows
   of their own (`rows`, the widest). Min-content takes each float's own (`min`), since no break opportunity is
   around one. */
typedef struct {
    bool  left, right, below;
    CssPx row, rows, min;
} IsFloats;

static IsChildNext is_child(TextRunMeasure *m, IsFloats *fl, lxb_dom_element_t *parent, BoxTreeChild c,
                            lxb_dom_node_t **node)
{
    lxb_dom_node_t *n;
    lxb_dom_element_t *el;
    CssDisplay d;
    bool inline_box;

    /* css-lists-3 §3.5's outside marker box "is placed outside the principal block box", so it contributes
       nothing to the content's css-sizing-3 §5.1 "Intrinsic Sizes", as core/layout/line_box.c's fill skips
       it. */
    if (box_tree_child_is_marker(c)) {
        DCHECK(block_flow_child_kind(parent, c) == BLOCK_FLOW_CHILD_OUTSIDE_MARKER,
               "a pseudo-element member of a list item's inline formatting context was classified as something "
               "other than css-lists-3 §3.5's outside marker, which is the one arm core/layout/block_flow.h "
               "answers for it");
        return IS_CHILD_PLACED;
    }
    /* A text sequence, as core/layout/line_box.c's fill collects it; its element is its style. */
    if (box_tree_child_is_text(c)) {
        *node = c.node;
        return block_flow_text_sequence_generates_box(lxb_dom_interface_element(c.node)) ? IS_CHILD_SEQUENCE
                                                                                         : IS_CHILD_PLACED;
    }
    n = c.node;
    switch (n->type) {
    case LXB_DOM_NODE_TYPE_TEXT:
        /* Every text node, as core/layout/line_box.c's `lb_child` collects it: inside a formatting context,
           CSS 2.2 §9.2.2.1's collapsed-away white space is css-text-3 §4.1.1's and §4.1.2's to decide. */
        *node = n;
        return IS_CHILD_TEXT;
    case LXB_DOM_NODE_TYPE_COMMENT:
    case LXB_DOM_NODE_TYPE_PROCESSING_INSTRUCTION:
    case LXB_DOM_NODE_TYPE_DOCUMENT_TYPE:
        /* CSS 2.2 §9.2 generates boxes for elements and text only. */
        return IS_CHILD_PLACED;
    case LXB_DOM_NODE_TYPE_ELEMENT:
        break;
    default:
        DFAIL("a node type CSS 2.2 §9.2's box generation does not describe is inside a block container being "
              "measured — the tree this walk iterates holds elements, text, comments, processing instructions "
              "and a doctype, and a CDATA section, a document or a fragment is not a child any parser this "
              "engine runs produces there. Find the writer that inserted it");
        return IS_CHILD_PLACED;
    }
    el = lxb_dom_interface_element(n);
    /* css-display-3 §2.5 "Box Generation: the none and contents keywords": with `display: none`, "The element
       and its descendants generate no boxes or text sequences." */
    if (css_computed_display_is(el, CSS_KEYWORD_NONE)) return IS_CHILD_PLACED;
    /* Out of flow contributes nothing and introduces no break ("out-of-flow boxes and inline box boundaries do
       not introduce a forced line break or soft wrap opportunity in the flow"): CSS 2.2 §9.3.1 takes it out of
       normal flow, as core/layout/line_box.c also skips it. */
    if (css_computed_keyword_is(el, "position", CSS_KEYWORD_ABSOLUTE) ||
        css_computed_keyword_is(el, "position", CSS_KEYWORD_FIXED))
        return IS_CHILD_PLACED;
    if (block_flow_is_floated(el)) {
        IntrinsicInlineSizes w;
        bool cl, cr, clears;

        if (!intrinsic_inline_sizes_ask(el)) return IS_CHILD_NOT_YET;
        w = intrinsic_inline_contributions(el);
        clears = block_flow_clear_sides(el, &cl, &cr) && ((cl && fl->left) || (cr && fl->right));
        fl->min = css_px_max(fl->min, w.min_content);
        if (!fl->below && !clears) {
            if (block_flow_float_is_right(el)) fl->right = true;
            else fl->left = true;
            text_run_measure_add_float(m, el, w.max_content);
            return IS_CHILD_PLACED;
        }
        fl->row = fl->below && !clears ? css_px_add(fl->row, w.max_content) : w.max_content;
        fl->rows = css_px_max(fl->rows, fl->row);
        fl->below = true;
        text_run_measure_add_float(m, el, css_px(0.0));
        return IS_CHILD_PLACED;
    }
    /* CSS 2.2 §9.2.2 "Inline-level elements and inline boxes" makes a replaced element an atomic inline-level box
       whatever its `display` ("a non-replaced element with a `display` value of `inline` generates an inline
       box"), so a replaced `inline-block` is answered here too, once. CSS 2.1 §10.3.10 "'Inline-block', replaced
       elements in normal flow" is "Exactly as inline replaced elements.", so one derivation serves both.
       It is asked after the out-of-flow and float tests, CSS 2.2 §9.7 "Relationships between 'display',
       'position', and 'float'"' order as in core/layout/block_flow.c, so a floated `img` is not put in the
       run. */
    if (replaced_element_of(el).replaced) return is_atomic_replaced(m, el) ? IS_CHILD_PLACED : IS_CHILD_NOT_YET;
    d = css_computed_display(el);
    inline_box = css_display_spells(d, CSS_KEYWORD_INLINE);
    /* Freed before either crash: a `DFAIL` compiles out in release and control falls through, so a `free` on
       each side would double free (see `tr_wraps`). */
    if (inline_box) {
        /* HTML §15.3.4 "Phrasing content" first: a `br` changes the partition, not a term. The max-content size
           formats content "without breaking lines other than where explicit line breaks occur" (CSS 2.2
           §10.3.5 "Floating, non-replaced elements"), so a missed `br` reports a paragraph's width as its
           longest line. core/layout/line_box.c asks the same component. */
        switch (phrasing_break_of(el)) {
        case PHRASING_BREAK_FORCED:
            text_run_measure_add_forced_break(m, el);
            fl->left = fl->right = fl->below = false;
            return IS_CHILD_PLACED;
        case PHRASING_BREAK_OPPORTUNITY:
            text_run_measure_add_break_opportunity(m, el);
            return IS_CHILD_PLACED;
        case PHRASING_BREAK_NONE:
            break;
        }
        /* Replaced elements left above, so this is CSS 2.2 §9.2.2's "non-replaced element with a `display` value of
           `inline`", an inline box whose content is the descent below (an atomic inline has no text of this run
           inside it, so that is settled before the edges). */
        /* §5.5: "inline box boundaries do not introduce a forced line break or soft wrap opportunity in the
           flow", and css-text-3 §4.1.1's collapsing crosses them ("even one outside the boundary of the inline
           containing that space, provided both spaces are within the same inline formatting context"). So the
           inline box's text is this run, added in document order, each character styled by its own element. */
        /* The two edges bracket the descent in call order, and the run's break mapping puts each on its
           fragment's line. They are emitted even when zero: an edge's position says which line an empty
           inline box is on. */
        text_run_measure_add_box_edge(m, el, is_intrinsic_edge_px(el, INTRINSIC_AXIS_HORIZONTAL, false));
        *node = n;
        return IS_CHILD_INLINE_BOX;
    }
    /* Every child reaching here is inline-level. For a direct child, CSS 2.2 §9.2.1 "Block-level elements and
       block boxes"' dispatch ("A block container box either contains only block-level boxes or establishes an
       inline formatting context and thus contains only inline-level boxes") plus §9.2.1.1's run delimitation
       guarantee it. For a child inside a `display: inline` box, §9.2.1.1's second paragraph makes an in-flow
       block-level box "a sibling of those anonymous boxes" on the container's stack, enumerated by
       `block_flow_next_block_box`, so the run ends before it. Non-generating nodes, out-of-flow boxes and
       floats returned or crashed above; the assert keeps those tests honest. */
    DCHECK(block_flow_child_kind(parent, c) == BLOCK_FLOW_CHILD_INLINE,
           "a child of a box whose inline formatting context is being measured is not INLINE-LEVEL after this "
           "walk's own tests for a non-generating node, for §9.3.1's out-of-flow box and for §9.5's float have "
           "all let it through — so this run holds a box core/layout/block_flow.h says is not in it, and the "
           "two classifications have come apart. A BLOCK-LEVEL answer here is the sharpest form of that: "
           "CSS 2.2 §9.2.1.1 \"Anonymous block boxes\" puts a block-level box on the CONTAINER's stack, as a "
           "sibling of the anonymous boxes, whether it is a direct child or is reached through an inline box "
           "it breaks — so no run this walk is ever handed may contain one, and whichever of "
           "`block_flow_establishes_inline_context_ask` and `block_flow_next_block_box` stopped agreeing with "
           "the other is the fix");
    /* CSS 2.2 §9.2.2 "Inline-level elements and inline boxes"' atomic inline-level box that is not replaced, one
       item of this run ("as a single opaque box"; css-text-3 §5.5 "Line Breaking Details": "a soft wrap
       opportunity before and after each replaced element or other atomic inline").
       What reaches here is inline-level, non-replaced and not `display: inline`, which leaves css-display-3
       §2.6 "Precomposed Inline-level Display Values" (`inline-block`, `inline-table`, `inline-flex`,
       `inline-grid`; core/layout/block_flow.c's `bf_element_child` tests those plus `inline`). Each is sized by
       its own module through `intrinsic_inline_sizes` (§9.4, CSS 2.1 §17.5.2.2 Automatic table layout,
       css-flexbox-1 §9.9 "Intrinsic Sizes", or a crash naming css-grid-2 §5.2 "Sizing Grid Containers").
       The steps are css-sizing-3 §5.2 "Intrinsic Contributions"', as §9.4.1's stack applies them: §5.1's
       measurement, the box's `width`/`min-width`/`max-width` (`is_declared_inline_sizes`), then §2.2's outer
       size, regardless of outer display type. The item carries both sizes: the box's own wrap opportunities are
       its answer, not this run's.
       No re-entry: `intrinsic_inline_sizes` reads no real containing block and descends a cycle-free tree, and
       an inline-block table reaches `table_intrinsic_inline_sizes`, never `table_widths` (table_width.h).
       Cyclic percentages are already substituted, so `is_require_acyclic` is not owed. */
    if (!intrinsic_inline_sizes_ask(el)) return IS_CHILD_NOT_YET;
    {
        IntrinsicInlineSizes outer = intrinsic_inline_contributions(el);

        text_run_measure_add_atomic(m, el, outer.min_content, outer.max_content);
    }
    return IS_CHILD_PLACED;
}

/* ---- the record: CSS 2.2 §9.4.2's measurements and §9.4.1's stack walks, held by the layout job ----------- */

/* One run's measurement held between steps: core/layout/inline_run_walk.h's walk over the run and, inside a
   text node, its character position, then text_run.h's steps over the closed collection. */
typedef struct {
    TextRunMeasure m;
    InlineRunWalk walk;
    bool in_text;
    TextRunText text;
    bool walked;      /* the content is a run's, collected by `walk`; false for a label's characters */
    bool collected;   /* the walk ended and the collection is closed */
    IsFloats floats;
} IsMeasure;

/* What an entry is about: one run's measurement, or the place of a walk over a container's members that
   asks each one's sizes ahead of the read (§9.4.1's stack, a flex container's items, a table's cells and
   captions). */
typedef enum { IS_ENTRY_RUN = 0, IS_ENTRY_STACK, IS_ENTRY_FLEX, IS_ENTRY_TABLE, IS_ENTRY_LABEL, IS_ENTRY_MENU_LIST }
    IsKind;

/* A drop-down box's walk over its list of options, held while its labels are measured one at a time: the node
   the walk stands at, the option whose text is being collected, the label being measured (owned, borrowed by
   the measurement), the widest label so far and the options counted. */
typedef struct {
    lxb_dom_node_t *at;
    bool collecting;
    HtmlOptionText text;
    char *label;
    unsigned options;
    bool counted;       /* the walk ended; `options` is the list's length */
    bool summary;       /* the "N selected" label of a multiple-selection box was measured */
    double widest;
} IsMenuList;

/* A table's grid and captions, held while its members are asked. */
typedef struct {
    TableGrid grid;
    lxb_dom_element_t **captions;
    size_t ncaptions, at;        /* the next member: a cell index, then `ncells` plus a caption index */
} IsTable;

/* What an entry holds, allocated apart so a pointer to it survives the table's growth under a nested ask. A
   run's or a label's measurement and a table's grid are allocated apart again, from their begin until they are
   released, so an answered entry holds its answer and not the state that computed it: the record keeps an
   entry per container and run for the job's life. */
typedef struct {
    bool answered;
    bool rederive;               /* a paid key's answer, not yet re-derived (intrinsic_size_record_shed) */
    LayoutCostNode cost;         /* its node (core/layout/layout_cost.h); a flex container's walk has its own two */
    bool again;                  /* it had an answer a write moved, `was` its digest */
    uint64_t was;
    SizingReads reads;           /* what its own activations asked of the sizing context (core/layout/sizing_context.h) */
    IsMeasure *meas;             /* a run's or a label's measurement while begun and not released; owned */
    IntrinsicInlineSizes sizes;  /* a run's answer, once `answered` */
    lxb_dom_node_t *prev;        /* a stack's last break whose run and child are answered */
    IntrinsicSizeWalk walk;      /* a flex container's place */
    IsTable *table;              /* a table's, while built and not released; owned */
    IsMenuList *menu;            /* a drop-down box's, while walked and not released; owned */
} IsHeld;

/* `held` NULL is a paid key: a run's or a label's answer the job had and a shed released, with what its activations asked
   of the sizing context, which serving it re-states. A key has an entry, numbered `v` from 0, for each way that was found. */
typedef struct IsEntry {
    lxb_dom_element_t *el;          /* the container; NULL is empty, and nothing is removed */
    IsKind kind;
    unsigned v;
    lxb_dom_node_t *after, *end;    /* the run, for a run entry; NULL for a walk */
    IsHeld *held;                   /* owned */
    LayoutCostNode paid_cost;
    SizingReads paid_reads;
    uint64_t paid_was;
} IsEntry;

static size_t is_key_slot(lxb_dom_element_t *el, IsKind kind, BlockFlowRun run, unsigned v, size_t cap)
{
    uint64_t h = (uint64_t)(uintptr_t)el * 0x9E3779B97F4A7C15ull;

    h ^= (uint64_t)(uintptr_t)run.after * 0xC2B2AE3D27D4EB4Full;
    h ^= (uint64_t)(uintptr_t)run.end * 0x165667B19E3779F9ull;
    h ^= ((uint64_t)kind + 1u + ((uint64_t)v << 8)) * 0x27D4EB2F165667C5ull;
    h ^= h >> 31;
    h *= 0xbf58476d1ce4e5b9ull;
    h ^= h >> 29;
    return (size_t)h & (cap - 1);
}

/* The slot the key occupies, or the empty slot it would be inserted at. */
static size_t is_key_probe(const IsEntry *tab, size_t cap, lxb_dom_element_t *el, IsKind kind, BlockFlowRun run, unsigned v)
{
    size_t i = is_key_slot(el, kind, run, v, cap);

    while (tab[i].el != NULL &&
           (tab[i].el != el || tab[i].kind != kind || tab[i].v != v || tab[i].after != run.after || tab[i].end != run.end))
        i = (i + 1) & (cap - 1);
    return i;
}

static void is_record_grow(IntrinsicSizeRecord *r)
{
    size_t cap = r->cap != 0 ? r->cap * 2 : 64, i;
    IsEntry *tab = lexbor_calloc(cap, sizeof *tab);

    CHECK(tab != NULL, "the layout job's intrinsic size record could not grow");
    for (i = 0; i < r->cap; i++) {
        BlockFlowRun run;

        if (r->tab[i].el == NULL) continue;
        run.after = r->tab[i].after;
        run.end = r->tab[i].end;
        tab[is_key_probe(tab, cap, r->tab[i].el, r->tab[i].kind, run, r->tab[i].v)] = r->tab[i];
    }
    free(r->tab);
    r->tab = tab;
    r->cap = cap;
}

static void is_measure_release(IsMeasure *k)
{
    if (!k->collected) {
        /* An abandoned collection is closed so the measurement can be released. */
        if (k->walked) inline_run_walk_release(&k->walk);
        text_run_measure_finish_begin(&k->m);
    }
    text_run_measure_release(&k->m);
}

/* Ends `h`'s measurement. */
static void is_measure_end(IsHeld *h)
{
    is_measure_release(h->meas);
    free(h->meas);
    h->meas = NULL;
}

static IsMeasure *is_measure_new(void)
{
    IsMeasure *k = lexbor_calloc(1, sizeof *k);

    CHECK(k != NULL, "out of memory beginning one intrinsic inline size measurement");
    return k;
}

static void is_menu_list_release(IsHeld *h)
{
    if (h->menu->collecting) html_option_text_release(&h->menu->text);
    free(h->menu->label);
    free(h->menu);
    h->menu = NULL;
}

static void is_table_release(IsHeld *h)
{
    table_grid_release(&h->table->grid);
    layout_job_scratch_free(h->table->captions);
    free(h->table);
    h->table = NULL;
}

/* A measurement or walk abandoned inside a commit, back at its start. */
static void is_held_restart(void *held)
{
    IsHeld *h = held;

    if (h->meas != NULL) is_measure_end(h);
    if (h->table != NULL) is_table_release(h);
    if (h->menu != NULL) is_menu_list_release(h);
    h->prev = NULL;
}

/* One step's writes to entry `h`, after the step's last read (core/layout/layout_job.h's commit). */
#define IS_COMMIT(h, ...) do {                                \
    LayoutJobCommit commit_;                                  \
                                                              \
    layout_job_commit_begin(&commit_, is_held_restart, (h));  \
    __VA_ARGS__;                                              \
    layout_job_commit_end(&commit_);                          \
} while (0)

void intrinsic_size_record_release(IntrinsicSizeRecord *r)
{
    size_t i;

    DCHECKF(r->asks == r->served + r->built + r->resumed,
            "a layout job's intrinsic size record does not close: %lld asks against %lld served, %lld begun and "
            "%lld continued; every ask has exactly one of the three outcomes, so a gap is a return between the "
            "ask and its outcome", r->asks, r->served, r->built, r->resumed);
    DCHECKF(r->built >= 0 && (size_t)r->built == r->used,
            "a layout job's intrinsic size record holds %zu entries after %lld were begun; each records exactly "
            "one new key", r->used, r->built);
    for (i = 0; i < r->cap; i++) {
        if (r->tab[i].el == NULL || r->tab[i].held == NULL) continue;
        if (r->tab[i].held->meas != NULL) is_measure_end(r->tab[i].held);
        if (r->tab[i].held->table != NULL) is_table_release(r->tab[i].held);
        if (r->tab[i].held->menu != NULL) is_menu_list_release(r->tab[i].held);
        free(r->tab[i].held);
    }
    free(r->tab);
    memset(r, 0, sizeof *r);
}

void intrinsic_size_record_shed(IntrinsicSizeRecord *r)
{
    size_t i;

    for (i = 0; i < r->cap; i++) {
        IsEntry *e = &r->tab[i];

        if (e->el == NULL || e->held == NULL || (e->kind != IS_ENTRY_RUN && e->kind != IS_ENTRY_LABEL) ||
            !e->held->answered || e->held->rederive)
            continue;
        DCHECK(e->held->meas == NULL && e->held->table == NULL,
               "an answered run or label entry still holds the state that computed it — its answer is two numbers");
        e->paid_reads = e->held->reads;
        e->paid_cost = e->held->cost;
        e->paid_was = intrinsic_sizes_digest(e->held->sizes);
        free(e->held);
        e->held = NULL;
        METRIC_ADD(answers_shed, 1);
    }
}

/* The held answer of a paid key in `r`'s slot `i`: re-made unanswered, with its reads, for its ask to re-derive
   (is_rederive), and counted served as the job's no-pressure twin's ask was. */
static IsHeld *is_paid_held(IntrinsicSizeRecord *r, size_t i)
{
    LayoutJobCommit commit;
    IsHeld *h;

    layout_job_commit_begin(&commit, NULL, NULL);
    h = lexbor_calloc(1, sizeof *h);
    layout_job_commit_end(&commit);
    CHECK(h != NULL, "out of memory re-deriving one intrinsic inline size answer");
    h->rederive = true;
    h->reads = r->tab[i].paid_reads;
    h->cost = r->tab[i].paid_cost;
    r->tab[i].held = h;
    return h;
}

/* Runs one activation of `h`'s ask, `steps`, and answers the entry when it is done. Only the activation's own context
   reads are the entry's: another question's between two activations decide nothing about it. */
#define IS_ACTIVATION(h, done, steps) do {                    \
    const uint32_t since_ = layout_cost_changed((h)->cost);   \
    SizingFrame frame_;                                       \
                                                              \
    layout_cost_open((h)->cost);                              \
    sizing_frame_begin(&frame_, &(h)->reads, false);          \
    (done) = (steps);                                         \
    sizing_frame_end(&frame_);                                \
    layout_cost_close((h)->cost, (done));                     \
    if (done) {                                               \
        (h)->answered = true;                                 \
        if ((h)->again && intrinsic_sizes_digest((h)->sizes) == (h)->was) layout_cost_same((h)->cost, since_); \
        (h)->again = false;                                   \
        layout_cost_read((h)->cost);                          \
    }                                                         \
} while (0)

/* What `h` or, where a shed released it, the paid entry `e` holds, after a write that moved it: nothing but its nodes, begun
   again, and what a run's or a label's answer was. A walk's own answer is nothing: what it asked is read by its asker. */
static IsHeld *is_held_begin_again(IntrinsicSizeRecord *r, size_t i)
{
    IsHeld *h = r->tab[i].held;
    LayoutCostNode cost, ask, sized;
    LayoutJobCommit commit;
    bool again;
    uint64_t was;

    if (h == NULL) {
        h = is_paid_held(r, i);
        h->was = r->tab[i].paid_was;
        h->again = true;
    } else if (h->answered) {
        h->was = intrinsic_sizes_digest(h->sizes);
        h->again = true;
    }
    if (h->walk.sized) {
        h->was = intrinsic_sizes_digest(h->walk.sizes);
        h->again = true;
    }
    layout_job_commit_begin(&commit, NULL, NULL);
    is_held_restart(h);
    layout_job_commit_end(&commit);
    cost = h->cost;
    ask = h->walk.ask_cost;
    sized = h->walk.sized_cost;
    again = h->again;
    was = h->was;
    *h = (IsHeld){ .cost = cost, .again = again, .was = was };
    h->walk = (IntrinsicSizeWalk){ .ask_cost = ask, .sized_cost = sized, .again = again, .was = was };
    if (cost != 0) layout_cost_restart(cost);
    if (ask != 0) layout_cost_restart(ask);
    if (sized != 0) layout_cost_restart(sized);
    return h;
}

/* Whether what `h` holds, or a paid key's `cost` where it is NULL, stands after the writes since it was read last. */
static LayoutCostStanding is_held_stands(const IsHeld *h, LayoutCostNode cost)
{
    const LayoutCostNode node[3] = { h != NULL ? h->cost : cost, h != NULL ? h->walk.ask_cost : 0, h != NULL ? h->walk.sized_cost : 0 };

    for (unsigned i = 0; i < 3; i++) {
        const LayoutCostStanding is = node[i] != 0 ? layout_cost_stands(node[i], true) : LAYOUT_COST_STANDS;

        if (is != LAYOUT_COST_STANDS) return is;
    }
    return LAYOUT_COST_STANDS;
}

/* The entry for the key as the current sizing context finds it, created on its first ask. A measurement begun in another
   context goes on here where this one answers what it has asked alike. NULL ("not yet") when a question that decides whether it
   stands after a write was deferred. */
static IsHeld *is_held_of(lxb_dom_element_t *el, IsKind kind, BlockFlowRun run)
{
    IntrinsicSizeRecord *r = layout_job_intrinsic_sizes();
    LayoutJobCommit commit;
    LayoutCostStanding is;
    unsigned v = 0;
    IsHeld *h;
    size_t i;

    DCHECK(el != NULL, "css-sizing-3 §5.1's intrinsic inline sizes were asked for with no element");
    DCHECK(r != NULL,
           "css-sizing-3 §5.1's intrinsic inline sizes were asked with no layout job holding a record — no drive "
           "is open and no job is entered, and every ask and every reader is made under one "
           "(core/layout/layout_job.h)");
    r->asks++;
    for (; r->cap != 0; v++) {
        i = is_key_probe(r->tab, r->cap, el, kind, run, v);
        if (r->tab[i].el == NULL) break;
        h = r->tab[i].held;
        if (!sizing_reads_hold(h == NULL ? r->tab[i].paid_reads : kind == IS_ENTRY_FLEX ? h->walk.reads : h->reads)) continue;
        is = is_held_stands(h, r->tab[i].paid_cost);
        if (is == LAYOUT_COST_NOT_YET) {
            r->resumed++;
            return NULL;
        }
        i = is_key_probe(r->tab, r->cap, el, kind, run, v);   /* what was asked to tell may have grown the table */
        if (is == LAYOUT_COST_STALE) h = is_held_begin_again(r, i);
        else if (h == NULL) h = is_paid_held(r, i);
        if (h->answered || h->rederive) {
            r->served++;
            sizing_reads_read(h->reads);
            layout_cost_read(h->cost);
        } else {
            r->resumed++;
        }
        return h;
    }
    layout_job_commit_begin(&commit, NULL, NULL);
    h = lexbor_calloc(1, sizeof *h);
    CHECK(h != NULL, "out of memory holding one intrinsic inline size measurement");
    if (r->used * 2 >= r->cap) is_record_grow(r);
    layout_job_commit_end(&commit);
    if (kind != IS_ENTRY_FLEX) h->cost = layout_cost_new(el);
    i = is_key_probe(r->tab, r->cap, el, kind, run, v);
    r->tab[i].el = el;
    r->tab[i].kind = kind;
    r->tab[i].v = v;
    r->tab[i].after = run.after;
    r->tab[i].end = run.end;
    r->tab[i].held = h;
    r->used++;
    r->built++;
    return h;
}

/* A paid answer re-derived in a residency span: answered as it was, its reads the ones its first activations
   made (a residency span counts no context read). */
static void is_rederived(IsHeld *h)
{
    DCHECK(h->rederive && !h->answered && h->meas == NULL,
           "a paid intrinsic size answer was closed without its measurement having run to its answer");
    h->rederive = false;
    h->answered = true;
    METRIC_ADD(answers_rederived, 1);
}

/* Measures `text`, supplied characters in `el`'s style, into `h->meas` from where it stands. Each character
   collected and each step after the collection is one of a resting drive's line items, so a page-sized text rests
   between activations. False when the allowance ran out first. */
static bool is_text_steps(lxb_dom_element_t *el, const lxb_char_t *text, size_t len, IsHeld *h)
{
    size_t before;

    if (h->meas == NULL)
        IS_COMMIT(h, {
            h->meas = is_measure_new();
            text_run_measure_init(&h->meas->m);
            text_run_measure_chars_begin(&h->meas->m, el, text, len, &h->meas->text);
        });
    while (!h->meas->collected) {
        if (text_run_measure_text_done(&h->meas->text)) {
            IS_COMMIT(h, {
                text_run_measure_finish_begin(&h->meas->m);
                h->meas->collected = true;
            });
            break;
        }
        if (layout_job_allowance_spent()) return false;
        before = h->meas->m.count;
        IS_COMMIT(h, text_run_measure_text_step(&h->meas->m, &h->meas->text));
        layout_job_line_items_charge(h->meas->m.count > before ? h->meas->m.count - before : 1);
    }
    while (!text_run_measure_finish_done(&h->meas->m)) {
        if (layout_job_allowance_spent()) return false;
        IS_COMMIT(h, text_run_measure_finish_step(&h->meas->m));
        layout_job_line_items_charge(1);
    }
    return true;
}

static bool is_label_steps(lxb_dom_element_t *el, const lxb_char_t *text, size_t len, IsHeld *h)
{
    if (!is_text_steps(el, text, len, h)) return false;
    IS_COMMIT(h, {
        h->sizes.min_content = text_run_measure_min_content(&h->meas->m);
        h->sizes.max_content = text_run_measure_max_content(&h->meas->m);
        is_measure_end(h);
    });
    return true;
}

bool intrinsic_label_width_ask(lxb_dom_element_t *el, const lxb_char_t *text, size_t len, CssPx *out)
{
    BlockFlowRun none;
    IsHeld *h;
    bool done = true;

    DCHECK(out != NULL, "a label's width was asked for with nowhere to put it");
    none.after = NULL;
    none.end = NULL;
    h = is_held_of(el, IS_ENTRY_LABEL, none);
    if (h == NULL) return false;
    if (h->rederive) {
        LayoutJobDrive d;

        /* Under a drive nested at the ask, which takes no allowance. */
        thread_work_residency_begin();
        layout_job_drive_begin(&d);
        done = is_label_steps(el, text, len, h);
        layout_job_drive_end(&d);
        thread_work_residency_end();
        DCHECK(done, "a paid label's measurement stopped on a drive that takes no allowance");
        is_rederived(h);
    }
    if (!h->answered) IS_ACTIVATION(h, done, is_label_steps(el, text, len, h));
    if (done) *out = h->sizes.max_content;
    return done;
}

CssPx intrinsic_label_width(lxb_dom_element_t *el, const lxb_char_t *text, size_t len)
{
    CssPx w;

    LAYOUT_READ(intrinsic_label_width_ask(el, text, len, &w));
    return w;
}

/* One drop-down box label in `select`'s style, measured from the menu's `label`; the label is released once
   measured. */
static bool is_menu_label_steps(lxb_dom_element_t *select, IsHeld *h)
{
    IsMenuList *k = h->menu;

    if (!is_text_steps(select, (const lxb_char_t *)k->label, strlen(k->label), h)) return false;
    IS_COMMIT(h, {
        if (text_run_measure_max_content(&h->meas->m).px > k->widest)
            k->widest = text_run_measure_max_content(&h->meas->m).px;
        is_measure_end(h);
        free(k->label);
        k->label = NULL;
    });
    return true;
}

/* `text` (`len` bytes), indented by four spaces where `indent`, as the label to measure next (owned). */
static void is_menu_label_set(IsMenuList *k, const char *text, size_t len, bool indent)
{
    size_t pre = indent ? 4 : 0;

    k->label = malloc(pre + len + 1);
    CHECK(k->label != NULL, "out of memory holding a drop-down box's option label");
    memcpy(k->label, "    ", pre);
    memcpy(k->label + pre, text, len);
    k->label[pre + len] = '\0';
}

/* Whether option `opt` of `select` has an `optgroup` ancestor below the select (Blink's nearest ancestor
   optgroup, which TextIndentedToRespectGroupLabel indents behind). */
static bool is_option_in_group(lxb_dom_node_t *opt, lxb_dom_node_t *select)
{
    for (lxb_dom_node_t *a = opt->parent; a != NULL && a != select; a = a->parent)
        if (a->ns == LXB_NS_HTML && lxb_html_tree_node_is(a, LXB_TAG_OPTGROUP)) return true;
    return false;
}

/* MenuListIntrinsicInlineSize's widest label: each option's TextIndentedToRespectGroupLabel (its DisplayLabel,
   the `label` attribute where it is not empty and else §4.10.10's collected text, behind four spaces in an
   optgroup) measured in the select's own style, and for a multiple-selection box the "N selected" text over
   the list's length; size containment measures no option. Each node of the walk, each node of an option's
   subtree and each label character is one of a resting drive's line items. */
static bool is_menu_list_steps(lxb_dom_element_t *select, IsHeld *h)
{
    lxb_dom_node_t *sel = lxb_dom_interface_node(select);
    bool measures = !containment_size(select);
    IsMenuList *k;

    if (h->menu == NULL) {
        IS_COMMIT(h, {
            h->menu = lexbor_calloc(1, sizeof *h->menu);
            CHECK(h->menu != NULL, "out of memory walking a drop-down box's options");
            h->menu->at = html_form_option_list_walk_next(sel, NULL);
        });
    }
    k = h->menu;
    for (;;) {
        if (k->label != NULL) {
            if (!is_menu_label_steps(select, h)) return false;
            continue;
        }
        if (layout_job_allowance_spent()) return false;
        if (k->collecting) {
            const char *t;
            size_t n;

            if (!html_option_text_done(&k->text)) {
                IS_COMMIT(h, html_option_text_step(&k->text));
                layout_job_line_items_charge(1);
                continue;
            }
            IS_COMMIT(h, {
                t = html_option_text_result(&k->text, &n);
                is_menu_label_set(k, t, n, is_option_in_group(k->at, sel));
                html_option_text_release(&k->text);
                k->collecting = false;
                k->at = html_form_option_list_walk_next(sel, k->at);
            });
            continue;
        }
        if (k->at == NULL) {
            char count[32];

            if (k->summary || !lxb_dom_element_has_attribute(select, (const lxb_char_t *)"multiple", 8)) break;
            /* HTMLSelectElement::MultipleOptionsSelectedText(length()): IDS_FORM_SELECT_MENU_LIST_TEXT in the
               en-US locale. */
            snprintf(count, sizeof count, "%u selected", k->options);
            IS_COMMIT(h, {
                is_menu_label_set(k, count, strlen(count), false);
                k->summary = true;
            });
            continue;
        }
        layout_job_line_items_charge(1);
        if (k->at->type == LXB_DOM_NODE_TYPE_ELEMENT && k->at->ns == LXB_NS_HTML &&
            lxb_html_tree_node_is(k->at, LXB_TAG_OPTION)) {
            size_t len = 0;
            const lxb_char_t *label =
                lxb_dom_element_get_attribute(lxb_dom_interface_element(k->at), (const lxb_char_t *)"label", 5, &len);

            k->options++;
            if (measures && label != NULL && len != 0) {
                IS_COMMIT(h, is_menu_label_set(k, (const char *)label, len, is_option_in_group(k->at, sel)));
            } else if (measures) {
                IS_COMMIT(h, {
                    html_option_text_begin(&k->text, k->at);
                    k->collecting = true;
                });
                continue;
            }
        }
        k->at = html_form_option_list_walk_next(sel, k->at);
    }
    h->sizes.max_content = css_px(k->widest);
    h->sizes.min_content = h->sizes.max_content;
    IS_COMMIT(h, is_menu_list_release(h));
    return true;
}

bool intrinsic_menu_list_label_width_ask(lxb_dom_element_t *select, CssPx *out)
{
    BlockFlowRun none;
    IsHeld *h;
    bool done = true;
    char nbuf[160];

    DCHECKF(lxb_html_tree_node_is(lxb_dom_interface_node(select), LXB_TAG_SELECT) &&
                layout_theme_select_uses_menu_list(select),
            "%s: a drop-down box's widest label was asked of an element that is none",
            box_subject(select, nbuf, sizeof nbuf));
    none.after = NULL;
    none.end = NULL;
    h = is_held_of(select, IS_ENTRY_MENU_LIST, none);
    if (h == NULL) return false;
    if (!h->answered) IS_ACTIVATION(h, done, is_menu_list_steps(select, h));
    if (done) *out = h->sizes.max_content;
    return done;
}

CssPx intrinsic_menu_list_label_width(lxb_dom_element_t *select)
{
    CssPx w;

    LAYOUT_READ(intrinsic_menu_list_label_width_ask(select, &w));
    return w;
}

IntrinsicSizeWalk *intrinsic_size_walk_of(lxb_dom_element_t *el)
{
    BlockFlowRun none;
    IsHeld *h;

    none.after = NULL;
    none.end = NULL;
    h = is_held_of(el, IS_ENTRY_FLEX, none);
    return h != NULL ? &h->walk : NULL;
}

/* One step of a run's collection: a character of the text node it is in, one child, or the end of a box. It
   answers the items it took, at least one, or zero for an atomic inline whose sizes are not ready, with the
   walk still naming it. */
static size_t is_collect_step(IsHeld *h)
{
    IsMeasure *k = h->meas;
    TextRunMeasure *m = &k->m;
    LayoutJobCommit commit;
    IsChildNext kind;
    size_t before = m->count;
    lxb_dom_element_t *parent;
    lxb_dom_node_t *node = NULL;
    BoxTreeChild c;

    if (k->in_text) {
        IS_COMMIT(h, {
            text_run_measure_text_step(m, &k->text);
            k->in_text = !text_run_measure_text_done(&k->text);
        });
        return m->count > before ? m->count - before : 1;
    }
    switch (inline_run_walk_next(&k->walk, &parent, &c)) {
    case INLINE_RUN_END:
        return 1;
    case INLINE_RUN_CLOSE: {
        /* The box is complete on this run, so its closing edge is here; a box the run ends inside gets none
           (§9.2.1.1's "open at the end of the line"). */
        CssPx edge = is_intrinsic_edge_px(parent, INTRINSIC_AXIS_HORIZONTAL, true);

        IS_COMMIT(h, {
            text_run_measure_add_box_edge(m, parent, edge);
            inline_run_walk_take(&k->walk, NULL);
        });
        return 1;
    }
    case INLINE_RUN_CHILD:
        break;
    }
    kind = is_child(m, &k->floats, parent, c, &node);
    if (kind == IS_CHILD_NOT_YET) return 0;
    /* Whatever `is_child` adds is its last act, after its reads. */
    layout_job_commit_begin(&commit, is_held_restart, h);
    switch (kind) {
    case IS_CHILD_NOT_YET:
        break;
    case IS_CHILD_PLACED:
        inline_run_walk_take(&k->walk, NULL);
        break;
    case IS_CHILD_TEXT:
        inline_run_walk_take(&k->walk, NULL);
        text_run_measure_text_begin(m, node, &k->text);
        k->in_text = !text_run_measure_text_done(&k->text);
        break;
    case IS_CHILD_SEQUENCE: {
        size_t len = 0;
        lxb_dom_element_t *own = lxb_dom_interface_element(node);
        const lxb_char_t *d = box_tree_text(own, &len);

        inline_run_walk_take(&k->walk, NULL);
        text_run_measure_chars_begin(m, own, d, len, &k->text);
        k->in_text = !text_run_measure_text_done(&k->text);
        break;
    }
    case IS_CHILD_INLINE_BOX:
        inline_run_walk_take(&k->walk, lxb_dom_interface_element(node));
        break;
    }
    layout_job_commit_end(&commit);
    return m->count > before ? m->count - before : 1;
}

/* Counts a run measurement answered, and again when the run was measured before as another context found it. */
static void is_count_measure(lxb_dom_element_t *el, BlockFlowRun run)
{
    const IntrinsicSizeRecord *r = layout_job_intrinsic_sizes();

    METRIC_ADD(run_measures, 1);
    if (r->tab[is_key_probe(r->tab, r->cap, el, IS_ENTRY_RUN, run, 1)].el != NULL) METRIC_ADD(run_measured_again, 1);
}

static bool is_run_steps(lxb_dom_element_t *el, BlockFlowRun run, IsHeld *h)
{
    IsMeasure *k;

    if (h->meas == NULL) {
        /* Collected before any of it is measured: [UAX14]'s rules read forward past the boundary they decide
           (LB25 by three characters, LB9 across any number of marks); see core/layout/text_run.h. */
        if (layout_job_allowance_spent()) return false;
        IS_COMMIT(h, {
            h->meas = is_measure_new();
            k = h->meas;
            k->walked = true;
            text_run_measure_init(&k->m);
            inline_run_walk_begin(&k->walk, el, run);
            k->floats.row = k->floats.rows = k->floats.min = css_px(0.0);
        });
    }
    k = h->meas;
    while (!k->collected) {
        size_t n;

        if (layout_job_allowance_spent()) return false;
        if (k->walk.done && !k->in_text) {
            const CssTextIndent indent = css_computed_text_indent(el);
            const bool first = block_flow_run_is_first(el, run);

            IS_COMMIT(h, {
                inline_run_walk_end(&k->walk);
                text_run_measure_set_indent(&k->m, indent, first, css_px(0.0));
                text_run_measure_finish_begin(&k->m);
                k->collected = true;
            });
            break;
        }
        n = is_collect_step(h);
        if (n == 0) {
            DCHECK(layout_job_allowance_spent() || layout_job_deferred(),
                   "an atomic inline's intrinsic sizes answered \"not yet\" with the drive's allowance unspent and no "
                   "question deferred (a grid's tracks are one); their \"not yet\" is one of those two");
            return false;
        }
        layout_job_line_items_charge(n);
    }
    while (!text_run_measure_finish_done(&k->m)) {
        if (layout_job_allowance_spent()) return false;
        IS_COMMIT(h, text_run_measure_finish_step(&k->m));
        layout_job_line_items_charge(1);
    }
    text_run_measure_cost_styles(&k->m);
    h->sizes.min_content = css_px_max(text_run_measure_min_content(&k->m), k->floats.min);
    h->sizes.max_content = css_px_max(text_run_measure_max_content(&k->m), k->floats.rows);
    /* §5.1's answer is two numbers, so the measurement is freed once they are read. */
    IS_COMMIT(h, is_measure_end(h));
    return true;
}

bool intrinsic_inline_run_sizes_ask(lxb_dom_element_t *el, BlockFlowRun run)
{
    IsHeld *h = is_held_of(el, IS_ENTRY_RUN, run);
    bool done;

    if (h == NULL) return false;
    if (h->rederive) {
        LayoutJobDrive d;

        /* On a drive nested at the ask, which takes no allowance and computes what the measurement defers. */
        thread_work_residency_begin();
        layout_job_drive_begin(&d);
        while (!is_run_steps(el, run, h)) (void)block_flow_drive_deferred(&d);
        layout_job_drive_end(&d);
        thread_work_residency_end();
        is_rederived(h);
    }
    if (h->answered) return true;
    IS_ACTIVATION(h, done, is_run_steps(el, run, h));
    if (!done) return false;
    is_count_measure(el, run);
    return true;
}

IntrinsicInlineSizes intrinsic_inline_run_sizes(lxb_dom_element_t *el, BlockFlowRun run)
{
    IsHeld *h;

    DCHECK(el != NULL, "CSS 2.2 §9.4.2's context was measured with no block container to style it");
    LAYOUT_READ(intrinsic_inline_run_sizes_ask(el, run));
    h = is_held_of(el, IS_ENTRY_RUN, run);
    DCHECK(h->answered, "an intrinsic inline size measurement answered its ask and holds no answer");
    return h->sizes;
}

/* css-sizing-3 §5.2's contribution of one box from its two inner sizes and edges (§2.2 "Intrinsic Size
   Contributions": "based on the outer size of the box; for this purpose, auto margins are treated as zero").
   §2.2's floor ("if the ideal max-content contribution would be smaller than the min-content contribution (e.g.
   due to the use of negative margins), the effective max-content contribution is floored by the min-content
   contribution") is live: a negative margin on an inline box inside the run (allowed by CSS 2.1 §8.3 "Margin
   properties") lowers the max-content line sum but not the widest min-content segment. So it is applied, not
   asserted. */
static IntrinsicInlineSizes is_contribution(IntrinsicInlineSizes inner, CssPx edge)
{
    IntrinsicInlineSizes out;

    out.min_content = css_px_add(inner.min_content, edge);
    out.max_content = css_px_max(css_px_add(inner.max_content, edge), out.min_content);
    return out;
}

IntrinsicInlineSizes intrinsic_outer_contribution(lxb_dom_element_t *el, IntrinsicInlineSizes inner)
{
    /* The inner pair is not asserted: an inversion is what §2.2's floor repairs (see `is_contribution`), and a
       negative inline-box margin inside the run can make a max-content sum negative. The shape is asserted at
       `intrinsic_inline_sizes`' boundary, where this codebase computed the pair. NULL is an anonymous box with
       zero edges (see intrinsic_size.h). */
    if (el == NULL) return is_contribution(inner, css_px(0.0));
    return is_contribution(inner, css_px_add(is_intrinsic_edge_px(el, INTRINSIC_AXIS_HORIZONTAL, false),
                                            is_intrinsic_edge_px(el, INTRINSIC_AXIS_HORIZONTAL, true)));
}

IntrinsicInlineSizes intrinsic_contribution_inline_sizes(lxb_dom_element_t *el)
{
    IntrinsicInlineSizes in = intrinsic_inline_sizes(el);

    if (intrinsic_is_ratio_only(el) && css_computed_length(el, "min-width").kind != CSS_LENGTH_ABSOLUTE &&
        css_computed_length(el, "min-height").kind != CSS_LENGTH_ABSOLUTE)
        in.max_content = in.min_content;
    return in;
}

/* §5.2's order: §5.1's measurement, then the box's `width`/`min-width`/`max-width`, then §2.2's outer size;
   a declaration applied after the outer step would clamp a margin box by a content-box property. */
IntrinsicInlineSizes intrinsic_inline_contributions(lxb_dom_element_t *el)
{
    DCHECK(el != NULL, "css-sizing-3 §5.2's contributions were asked of no element");
    return intrinsic_outer_contribution(el, is_declared_inline_sizes(el, intrinsic_contribution_inline_sizes(el)));
}

CssPx intrinsic_outer_block_contribution(lxb_dom_element_t *el, CssPx inner)
{
    /* §2.2's outer size over one number: a block size has one intrinsic size (css-sizing-3 §3.2: both keywords
       mean "its automatic size"), so there is no pair for §2.2's floor. The edge arithmetic is the shared table's
       vertical row. A table's outer box is its wrapper, whose captions stand outside the table box
       (core/layout/item_edges.h). */
    if (el == NULL) return inner;
    return css_px_add(css_px_add(inner, item_edges_wrapper_extent(el, true)),
                      css_px_add(is_intrinsic_edge_px(el, INTRINSIC_AXIS_VERTICAL, false),
                                 is_intrinsic_edge_px(el, INTRINSIC_AXIS_VERTICAL, true)));
}

/* One declared sizing value of `ch` on `axis`, as a content-box extent, for css-sizing-3 §5.2 "Intrinsic
   Contributions": true when it states a size to apply. False has two sources:
     - the initial keyword, which css-sizing-3 §3.2 "Sizing Values: the <length-percentage [0,∞]>, auto | none,
       stretch, min-content, max-content, and fit-content values" gives no size (`auto` "specifies an automatic
       size", `none` is "no limit"; a min size's `auto` "resolves to a used value of 0", applied by the caller
       since css-flexbox-1 §4.5 "Automatic Minimum Size of Flex Items" overrides it for flex items);
     - a percentage, cyclic in an intrinsic pass. §5.2.1 "Intrinsic Contributions of Percentage-Sized Boxes"
       treats a cyclic preferred or max size "as that property's initial value", and resolves a min size's
       "against zero"; both mean no size to apply here, though `min-width`'s is a number (zero).
   §3.2's intrinsic keywords are answered as intrinsic_size.h states; `stretch` is asserted away (as in
   core/layout/used_value.c). Exported for css-flexbox-1 §9.9.3 "Flex Item Intrinsic Size Contributions",
   whose item percentages are cyclic against the container's main size too; the composition is not shared
   (§5.2 replaces the measurement, §9.9.3 takes the larger). */
bool intrinsic_size_keyword(CssKeyword k)
{
    return k == CSS_KEYWORD_MIN_CONTENT || k == CSS_KEYWORD_MAX_CONTENT || k == CSS_KEYWORD_FIT_CONTENT;
}

IntrinsicInlineSizes intrinsic_keyword_inline_sizes(lxb_dom_element_t *el, CssKeyword k)
{
    bool through;
    IntrinsicInlineSizes in = aspect_ratio_inline_sizes(el, ASPECT_RATIO_USED, intrinsic_inline_sizes(el), &through);
    IntrinsicInlineSizes out = in;

    DCHECKF(intrinsic_size_keyword(k), "`%s` is not one of css-sizing-3 §3.2's intrinsic size keywords",
            css_keyword_name(k));
    if (k == CSS_KEYWORD_MIN_CONTENT) out.max_content = in.min_content;
    if (k == CSS_KEYWORD_MAX_CONTENT) out.min_content = in.max_content;
    return out;
}

CssPx intrinsic_keyword_inline_px(lxb_dom_element_t *el, CssKeyword k, CssPx available)
{
    IntrinsicInlineSizes in = intrinsic_keyword_inline_sizes(el, k);

    /* For `min-content` and `max-content` the two halves are equal, so the clamp is the identity. */
    return css_px_min(css_px_max(in.min_content, available), in.max_content);
}

bool intrinsic_declared_sizing_px(lxb_dom_element_t *ch, IntrinsicAxis axis, const char *name,
                                 CssKeyword initial, CssPx *out)
{
    CssLength len = css_computed_length(ch, name);
    CssPx declared, surround;
    bool border_box;

    if (len.kind == CSS_LENGTH_KEYWORD && intrinsic_size_keyword(len.keyword)) {
        if (axis == INTRINSIC_AXIS_VERTICAL || len.keyword == CSS_KEYWORD_FIT_CONTENT) return false;
        {
            bool through;
            IntrinsicInlineSizes in = aspect_ratio_inline_sizes(ch, ASPECT_RATIO_CONTRIBUTION,
                                                                intrinsic_inline_sizes(ch), &through);

            *out = len.keyword == CSS_KEYWORD_MIN_CONTENT ? in.min_content : in.max_content;
        }
        return true;
    }
    if (len.kind == CSS_LENGTH_KEYWORD) {
        DCHECKF(len.keyword == initial,
                "`%s` computed to the keyword `%s` rather than to its initial value `%s`. CSS 2.1 §10.2 "
                "\"Content width: the 'width' property\" and §10.4 \"Minimum and maximum widths: 'min-width' "
                "and 'max-width'\" admit no other keyword; of css-sizing-3 §3.2's level-3 additions the three "
                "intrinsic keywords are answered above and `stretch` (§4.2 \"Stretch-fit Sizing: filling the "
                "containing block\") is not built",
                name, css_keyword_name(len.keyword), css_keyword_name(initial));
        return false;
    }
    if (len.kind != CSS_LENGTH_ABSOLUTE) {
        DCHECKF(len.kind == CSS_LENGTH_PERCENTAGE || len.kind == CSS_LENGTH_CALCULATED,
                "`%s` computed to none of the shapes css-sizing-3 §3.2 \"Sizing Values: the "
                "<length-percentage [0,∞]>, auto | none, stretch, min-content, max-content, and fit-content "
                "values\" admits",
                name);
        return false;
    }
    /* css-sizing-3 §3.3 "Box Edges for Sizing: the box-sizing property"' conversion: under `border-box` the
       content box is the length less the two paddings and border widths `axis` names, floored at zero ("the
       specified padding and border widths of the box are subtracted from that size"; a `height` takes the top
       and bottom pair, css-writing-modes-4 §7.2 "Dimensional Mapping"). Cited, not quoted (editions differ; see
       core/layout/table_column_width.c). The surround is the intrinsic one (§5.2.1's zero basis), not
       used_value.h's, which answers the determined-width question. */
    declared = len.px;
    border_box = css_computed_keyword_is(ch, "box-sizing", CSS_KEYWORD_BORDER_BOX);
    if (border_box) {
        surround = css_px_add(is_intrinsic_pad_border_px(ch, axis, false),
                              is_intrinsic_pad_border_px(ch, axis, true));
        declared = css_px_max(css_px_sub(declared, surround), css_px(0.0));
    }
    *out = declared;
    return true;
}

/* css-sizing-3 §5.2 "Intrinsic Contributions"' contribution of a child that declares its own inline size, as
   content-box widths. "the size of the content box of a hypothetical auto-sized float that contains only that
   box": a float around a `width: 500px` box is 500px whatever its text measures, so a declaration replaces the
   measurement rather than being maxed with it. The measured pair is §5.1's ("given an auto preferred size in
   that axis and no minimum or maximum size in that axis"), the operand here.
   Both halves take the same declaration (one number under either containing block). The order is CSS 2.1
   §10.4 "Minimum and maximum widths: 'min-width' and 'max-width'"'s, max then min, so `min-width: 300px;
   max-width: 100px` gives 300px. §10.4's second pass re-solves an `auto` margin, already zero under §2.2
   ("auto margins are treated as zero"), so a clamp is equivalent here; core/layout/used_value.c runs the real
   pass. */
/* One of `ch`'s inline sizing properties as the pair §5.2 applies under each constraint: a length is one number
   under both, and an intrinsic keyword is its pair over `measured`, which is `ch`'s own §5.1 pair. */
static bool is_declared_pair(lxb_dom_element_t *ch, const char *name, CssKeyword initial,
                             IntrinsicInlineSizes measured, IntrinsicInlineSizes *out)
{
    CssLength len = css_computed_length(ch, name);
    CssPx v;

    if (len.kind == CSS_LENGTH_KEYWORD && intrinsic_size_keyword(len.keyword)) {
        *out = measured;
        if (len.keyword == CSS_KEYWORD_MIN_CONTENT) out->max_content = measured.min_content;
        if (len.keyword == CSS_KEYWORD_MAX_CONTENT) out->min_content = measured.max_content;
        return true;
    }
    if (!intrinsic_declared_sizing_px(ch, INTRINSIC_AXIS_HORIZONTAL, name, initial, &v)) return false;
    out->min_content = out->max_content = v;
    return true;
}

static IntrinsicInlineSizes is_declared_inline_sizes(lxb_dom_element_t *ch, IntrinsicInlineSizes measured)
{
    bool through;
    /* css-sizing-4 §4.2 and §4.4: the content sizes a box with a preferred aspect ratio takes through it, which
       `width: auto` and the intrinsic keywords mean. */
    IntrinsicInlineSizes content = aspect_ratio_inline_sizes(ch, ASPECT_RATIO_CONTRIBUTION, measured, &through);
    IntrinsicInlineSizes out = content, d;
    bool automatic_min = through && css_computed_length(ch, "width").kind == CSS_LENGTH_KEYWORD &&
                         css_computed_length_is(ch, "min-width", CSS_KEYWORD_AUTO) && !scroll_container_is(ch);

    if (is_declared_pair(ch, "width", CSS_KEYWORD_AUTO, content, &d)) out = d;
    /* css-sizing-4 §4.3 "Automatic Content-based Minimum Sizes": the min-content size "capped by its maximum size". */
    if (automatic_min) out = (IntrinsicInlineSizes){ css_px_max(out.min_content, measured.min_content),
                                                        css_px_max(out.max_content, measured.min_content) };
    if (is_declared_pair(ch, "max-width", CSS_KEYWORD_NONE, content, &d)) {
        out.min_content = css_px_min(out.min_content, d.min_content);
        out.max_content = css_px_min(out.max_content, d.max_content);
    }
    /* §3.2's `auto` minimum is otherwise a used 0, and §5.2.1 resolves a cyclic min size against zero, so the floor
       runs on both arms. It is on the content box, before a possibly negative margin is added by the caller. */
    if (!is_declared_pair(ch, "min-width", CSS_KEYWORD_AUTO, content, &d))
        d.min_content = d.max_content = css_px(0.0);
    out.min_content = css_px_max(out.min_content, d.min_content);
    out.max_content = css_px_max(out.max_content, d.max_content);
    return out;
}

/* Whether float `f`, whose containing block is `el`, sits in `el`'s content between the block-level boxes `prev`
   and `brk` (NULL for the content's start and end). */
static bool is_float_in_run(lxb_dom_element_t *f, lxb_dom_node_t *prev, lxb_dom_node_t *brk)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(f);

    return (prev == NULL || block_flow_node_precedes(prev, n)) && (brk == NULL || block_flow_node_precedes(n, brk));
}

/* CSS 2.2 §9.4.1 "Block formatting contexts"' context, whose intrinsic inline sizes are a maximum: "each box's
   left outer edge touches the left edge of the containing block", so children overlap in the inline axis and
   css-sizing-3 §5.2's hypothetical float is as wide as the widest. The list is §9.2.1.1's boxes, from
   core/layout/block_flow.h: one anonymous block box per maximal inline run, and the block-level boxes between.
   CSS 2.2 §9.5's floats are beside the content that follows them: the floats `el` holds between two block-level
   boxes add their margin boxes side by side, left and right apart, until a box with `clear` set clears a side; the
   next box's max-content contribution adds them when its line boxes are shortened beside them (an anonymous block
   box) or it must not overlap them (`block_flow_avoids_floats`), and it starts the next set, since later floats sit
   below it. Min-content is a maximum over all of them. A float
   in a run with inline content is the run walk's (`IsFloats`). Anonymous boxes have zero edges ("the margins
   will be 0") and `el`'s style. */
/* The anonymous table block-level box `brk` of `el`'s stack (block_flow.h's position node) opens, or false
   where `brk` is an element's box. */
static bool is_anon_table_at(lxb_dom_element_t *el, lxb_dom_node_t *brk, TableRef *out)
{
    BoxTreeChild m = box_tree_member_at(brk);

    if (!box_tree_child_is_table(m)) return false;
    *out = table_ref_of_member(el, m);
    return true;
}

/* An anonymous table's contribution to its container (css-sizing-3 §2.2 "Intrinsic Size Contributions"): its
   wrapper's margins are zero, and its table box's padding and border are the initial zeroes, or under CSS 2.1
   §17.6.2 the two half-borders that model gives it. */
static IntrinsicInlineSizes is_anon_table_contribution(TableRef table)
{
    IntrinsicInlineSizes out = intrinsic_table_inline_sizes(table);

    if (table_border_collapse_selected(table)) {
        TableCollapsedEdges e = table_collapsed_table_edges(table);
        CssPx edges = css_px_add(e.left, e.right);

        out.min_content = css_px_add(out.min_content, edges);
        out.max_content = css_px_add(out.max_content, edges);
    }
    return out;
}

static IntrinsicInlineSizes is_block_context(lxb_dom_element_t *el)
{
    TableRef anon;
    lxb_dom_node_t *prev = NULL;
    lxb_dom_element_t **fv = NULL;
    size_t fn = 0, i;
    CssPx left = css_px(0.0), right = css_px(0.0);
    IntrinsicInlineSizes out;

    out.min_content = css_px(0.0);
    out.max_content = css_px(0.0);
    if (!block_flow_context_floats_ask(el, &fv, &fn))
        CHECK_FAIL("a block container's floats were read before `is_block_context_ask` gathered them");
    for (;;) {
        lxb_dom_node_t *brk = block_flow_next_block_box(el, prev);
        IntrinsicInlineSizes one;
        BlockFlowRun run;
        bool cl, cr;

        run.after = prev;
        run.end = brk;
        if (!block_flow_run_generates_box(el, run)) {
            for (i = 0; i < fn; i++) {
                if (block_flow_static_position_containing_block(fv[i]) != el || !is_float_in_run(fv[i], prev, brk))
                    continue;
                if (block_flow_clear_sides(fv[i], &cl, &cr)) {
                    if (cl) left = css_px(0.0);
                    if (cr) right = css_px(0.0);
                }
                one = intrinsic_inline_contributions(fv[i]);
                if (block_flow_float_is_right(fv[i])) right = css_px_add(right, one.max_content);
                else left = css_px_add(left, one.max_content);
                out.min_content = css_px_max(out.min_content, one.min_content);
                out.max_content = css_px_max(out.max_content, css_px_add(left, right));
            }
        } else {
            one = intrinsic_outer_contribution(NULL, intrinsic_inline_run_sizes(el, run));
            out.min_content = css_px_max(out.min_content, one.min_content);
            out.max_content = css_px_max(out.max_content, css_px_add(one.max_content, css_px_add(left, right)));
            left = right = css_px(0.0);
        }
        if (brk == NULL) break;
        if (is_anon_table_at(el, brk, &anon)) {
            /* A table avoids the floats beside it (CSS 2.2 §9.5), and its `clear` is the initial `none`. */
            one = is_anon_table_contribution(anon);
            out.min_content = css_px_max(out.min_content, one.min_content);
            out.max_content = css_px_max(out.max_content, css_px_add(one.max_content, css_px_add(left, right)));
            left = right = css_px(0.0);
        } else {
            lxb_dom_element_t *ch = lxb_dom_interface_element(brk);

            if (block_flow_clear_sides(ch, &cl, &cr)) {
                if (cl) left = css_px(0.0);
                if (cr) right = css_px(0.0);
            }
            one = intrinsic_inline_contributions(ch);
            out.min_content = css_px_max(out.min_content, one.min_content);
            out.max_content = css_px_max(out.max_content, block_flow_avoids_floats(ch)
                                                              ? css_px_add(one.max_content, css_px_add(left, right))
                                                              : one.max_content);
            left = right = css_px(0.0);
        }
        /* Strictly forward: the enumeration is exclusive of the box it is seeded with, so the loop is one pass. */
        prev = brk;
    }
    layout_job_scratch_free(fv);
    return out;
}

/* css-sizing-3 §5.1 "Intrinsic Sizes" for a replaced box. Which rule applies depends on natural dimensions: "a
   block-level or inline-level replaced element whose height or width behaves as auto is effectively defined to
   use its max-content size (CSS2§10.3.2)", while "the intrinsic sizes of replaced elements without natural
   sizes are defined below". So a box with a natural size takes CSS 2.2 §10.3.2 "Inline, replaced elements"
   over the float's own preferred height (`is_replaced_float_width`), and one without takes §5.1's arms.
   Except under §5.1's first arm, both sizes are one number: §5.1 varies only the containing block "in that
   axis", and no arm of §10.3.2 reads the containing block's inline size (its arms are a natural dimension, a
   constant, or a height through the ratio). The box type is not asked: §5.1 sizes it "if it was a float", and CSS 2.2 §10.3.6
   "Floating, replaced elements" says "the used value of 'width' is determined as for inline replaced
   elements". */
/* The inline size of §5.1's hypothetical float for a replaced box with a natural width or height. Its `height`
   is the float's preferred height, never the box's used height where it stands: a flex item's used height is
   its container's lines, which may be laying out the very container this size is asked for.
   css-sizing-4 §4.2 "Effects of Preferred Aspect Ratio on Automatic Sizes": "the resolved preferred size in the
   ratio-determining axis (before applying min/max) gets transferred thru the ratio", and §4.4 "Min/Max Size
   Transfers" transfers that axis's definite minimum and then maximum, the minimum winning, as
   core/layout/used_value.c's transferred size suggestion does. A height that is not a <length> behaves as
   `auto`, which leaves CSS 2.2 §10.3.2's arms over the natural sizes; under both `auto`, §10.6.2's first arm
   makes the used height the natural height.
   Named residual. Not covered: a percentage `height` against a containing block whose height is definite, which
   resolves rather than behaving as `auto`. Next diff: resolve it against a definite containing block height
   asked without the box's own formatting context. Absence shows as: a replaced box with a ratio and a
   percentage height in a fixed-height parent contributing its natural width instead of the transferred one. */
static CssPx is_replaced_float_width(lxb_dom_element_t *el, const ReplacedElement *rep)
{
    CssPx sv = intrinsic_border_padding(el, INTRINSIC_AXIS_VERTICAL);
    CssPx sh = intrinsic_border_padding(el, INTRINSIC_AXIS_HORIZONTAL), h, v;

    DCHECK(rep->has_width || rep->has_height,
           "css-sizing-3 §5.1's float width was asked for a replaced box with neither natural size; §5.1's own "
           "arms answer that one before this is reached");
    if (rep->has_ratio && intrinsic_declared_sizing_px(el, INTRINSIC_AXIS_VERTICAL, "height", CSS_KEYWORD_AUTO, &h)) {
        if (intrinsic_declared_sizing_px(el, INTRINSIC_AXIS_VERTICAL, "max-height", CSS_KEYWORD_NONE, &v))
            h = css_px_min(h, v);
        if (intrinsic_declared_sizing_px(el, INTRINSIC_AXIS_VERTICAL, "min-height", CSS_KEYWORD_AUTO, &v))
            h = css_px_max(h, v);
        return replaced_element_transfer(rep, h, sv, sh, false);
    }
    if (rep->has_width) return rep->width;
    if (rep->has_ratio) return replaced_element_transfer(rep, rep->height, sv, sh, false);
    return used_value_default_replaced_size(el, false);
}

/* §5.1's "if the box has a <length> as its computed value for min-width or min-height", as a content-box
   extent on `axis` (css-sizing-3 §3.3 "Box Edges for Sizing: the box-sizing property"). The <length> test comes
   first: `intrinsic_declared_sizing_px` also answers `min-content` and `max-content`, which are this box's own
   intrinsic sizes and are not a <length>. */
static bool is_replaced_min_length_px(lxb_dom_element_t *el, IntrinsicAxis axis, CssPx *out)
{
    const char *name = axis == INTRINSIC_AXIS_VERTICAL ? "min-height" : "min-width";
    bool stated;

    if (css_computed_length(el, name).kind != CSS_LENGTH_ABSOLUTE) return false;
    stated = intrinsic_declared_sizing_px(el, axis, name, CSS_KEYWORD_AUTO, out);
    DCHECKF(stated, "`%s` computed to a <length> and stated no size to an intrinsic pass", name);
    (void)stated;
    return true;
}

/* css-sizing-3 §5.1's first replaced arm, a replaced element without natural sizes that "has a non-degenerate
   preferred aspect ratio": "for the min-content size, use zero", and the max-content size by its sub-arms.
   The pair is the box's intrinsic sizes, whose available space is infinite (css-sizing-3 §2.1 "Auto Box
   Sizes": the max-content size is the "size in a given axis when given infinite available space"), so the
   first sub-arm, "if the available space is definite in the inline axis, use the stretch fit into that size",
   is never this pair's: a used width over a definite containing block takes it, as
   used_value_replaced_auto_width_px does through CSS 2.2 §10.3.2's suggested equation. The second takes a
   <length> `min-width`, or a `min-height` "using the aspect ratio", and of both "the one that results in the
   larger overall size"; the third "an inline size matching the corresponding dimension of the initial
   containing block". */
static IntrinsicInlineSizes is_replaced_ratio_sizes(lxb_dom_element_t *el, const ReplacedElement *rep)
{
    IntrinsicInlineSizes out;
    CssPx w, h;
    bool has_w, has_h;

    DCHECK(!rep->has_width && !rep->has_height && rep->has_ratio && rep->ratio > 0.0,
           "css-sizing-3 §5.1's first replaced arm was asked of a box with a natural size or without a "
           "non-degenerate ratio");
    has_w = is_replaced_min_length_px(el, INTRINSIC_AXIS_HORIZONTAL, &w);
    has_h = is_replaced_min_length_px(el, INTRINSIC_AXIS_VERTICAL, &h);
    if (has_h)
        h = replaced_element_transfer(rep, h, intrinsic_border_padding(el, INTRINSIC_AXIS_VERTICAL),
                                      intrinsic_border_padding(el, INTRINSIC_AXIS_HORIZONTAL), false);
    out.min_content = css_px(0.0);
    if (has_w && has_h) out.max_content = css_px_max(w, h);
    else if (has_w) out.max_content = w;
    else if (has_h) out.max_content = h;
    else out.max_content = used_value_initial_containing_block_px(el, false);
    DCHECK(out.max_content.px >= 0.0,
           "css-sizing-3 §5.1's max-content size of a replaced box with only a ratio came out negative; each "
           "arm is a min size floored at zero, a product with a positive ratio, or the initial containing "
           "block's width");
    return out;
}

static IntrinsicInlineSizes is_replaced_sizes(lxb_dom_element_t *el, const ReplacedElement *rep)
{
    IntrinsicInlineSizes out;
    CssPx size;

    DCHECK(rep->replaced,
           "css-sizing-3 §5.1's replaced-element rules were asked of a box HTML §15.4 \"Replaced elements\" "
           "does not classify as one — core/layout/replaced_element.h makes every other field of a "
           "non-replaced answer meaningless and zeroed, so reading a natural dimension off it would size a box "
           "CSS 2.2 §10.3.3 owns from dimensions it does not have");
    /* §5.1's own rules: "without natural sizes" is the absence of both (css-images-3 §4.1 "Object-Sizing
       Terminology": each "may or may not exist"); an object with only a natural height takes §10.3.2's
       second arm. */
    if (!rep->has_width && !rep->has_height) {
        /* §5.1's first arm, "if it has a non-degenerate preferred aspect ratio": css-sizing-4 §4.1's, which
           core/layout/replaced_element.h answers, never a degenerate one. */
        if (rep->has_ratio) return is_replaced_ratio_sizes(el, rep);
        /* §5.1's second arm, "if it has no preferred aspect ratio": "for both the min-content size and max-content
           size: if the box has a <length> as its computed minimum size (min-width/min-height) in that
           dimension, use that size … otherwise, use 300px for the width and/or 150px for the height as needed."
           It consults `min-width` although §5.1 removes min sizes; its Note intends that ("this
           author-controllable behavior is made possible by the new auto value for the min size properties"),
           and §5.2's later floor by the same number is harmless.
           The fallback is `used_value_default_replaced_size`, not a literal 300: CSS 2.2 §10.3.2 qualifies it
           ("if 300px is too wide to fit the device, UAs should use the width of the largest rectangle that has
           a 2:1 ratio and fits the device instead"), so intrinsic and used widths agree. */
        if (!is_replaced_min_length_px(el, INTRINSIC_AXIS_HORIZONTAL, &size))
            size = used_value_default_replaced_size(el, false);
    } else {
        size = is_replaced_float_width(el, rep);
    }
    DCHECK(size.px >= 0.0,
           "css-sizing-3 §5.1's intrinsic inline size of a REPLACED box came out negative. Every arm that "
           "produces it is a natural dimension (core/layout/replaced_element.c asserts those non-negative at "
           "their origin), a <length> min size floored at zero by css-sizing-3 §3.3's own conversion, a "
           "product of a non-negative extent with a positive ratio, or the 300px default — so a negative here "
           "is a derivation that lost an operand rather than a document");
    out.min_content = size;
    out.max_content = size;
    return out;
}

/* CSS 2.1 §17.5.2 Table width algorithms: the 'table-layout' property's box, sized by its own module over the
   same grid core/layout/used_value.c's `uv_table_used_width` uses. The grid is built per call (per-flow
   state solver/dom_cow.h does not swap). */
static IntrinsicInlineSizes is_table_sizes(TableRef table)
{
    TableGrid grid;
    IntrinsicInlineSizes out;

    table_grid_build(table, &grid);
    out = table_intrinsic_inline_sizes(table, &grid);
    table_grid_release(&grid);
    return out;
}

/* `is_block_context`'s walk asked ahead of its read, in the read's order: each anonymous block box's run, then
   each block-level child's own sizes, its place held from one ask to the next. */
static bool is_block_context_steps(lxb_dom_element_t *el, IsHeld *h)
{
    TableRef anon;

    /* The floats `is_block_context` reads, gathered and measured first. */
    {
        lxb_dom_element_t **fv;
        size_t fn, i;

        if (!block_flow_context_floats_ask(el, &fv, &fn)) return false;
        for (i = 0; i < fn; i++)
            if (block_flow_static_position_containing_block(fv[i]) == el && !intrinsic_inline_sizes_ask(fv[i])) {
                layout_job_scratch_free(fv);
                return false;
            }
        layout_job_scratch_free(fv);
    }
    for (;;) {
        lxb_dom_node_t *brk;
        BlockFlowRun run;

        if (layout_job_allowance_spent()) return false;
        brk = block_flow_next_block_box(el, h->prev);
        run.after = h->prev;
        run.end = brk;
        if (block_flow_run_generates_box(el, run) && !intrinsic_inline_run_sizes_ask(el, run)) return false;
        if (brk == NULL) return true;
        if (is_anon_table_at(el, brk, &anon) ? !intrinsic_table_inline_sizes_ask(anon)
                                              : !intrinsic_inline_sizes_ask(lxb_dom_interface_element(brk)))
            return false;
        h->prev = brk;
        layout_job_line_items_charge(1);
    }
}

static bool is_block_context_ask(lxb_dom_element_t *el)
{
    BlockFlowRun none;
    IsHeld *h;
    bool done;

    none.after = NULL;
    none.end = NULL;
    h = is_held_of(el, IS_ENTRY_STACK, none);
    if (h == NULL) return false;
    if (h->answered) return true;
    IS_ACTIVATION(h, done, is_block_context_steps(el, h));
    return done;
}

/* `is_table_sizes`' operands asked ahead of its read: CSS 2.1 §17.5.2.2's column widths read every cell's sizes
   (core/layout/table_column_width.c) and CAPMIN every caption's (core/layout/table_width.c). The grid and the
   caption list are held from the first ask until every member is answered.
   NAMED RESIDUAL, the grid's own walk. Not covered: `table_grid_build` and `table_box_captions` run in the one
   step that begins the ask, over every row of the table. Next: §17.5's grid built as a held walk over
   core/layout/table_box.h's rows. How its absence shows: a REST_UNIT_LAYOUT_WORK overrun whose samples
   sit under `table_grid_build` reached from `is_table_ask`. */
static bool is_table_steps(TableRef table, IsHeld *h)
{
    IsTable *t;

    if (h->table == NULL) {
        if (layout_job_allowance_spent() || !table_box_ask(table)) return false;
        IS_COMMIT(h, {
            h->table = lexbor_calloc(1, sizeof *h->table);
            CHECK(h->table != NULL, "out of memory holding one table's grid for its intrinsic inline sizes");
            table_grid_build(table, &h->table->grid);
            h->table->ncaptions = table_box_captions(table, &h->table->captions);
        });
        DCHECK(h->table->captions != NULL || h->table->ncaptions == 0,
               "CSS 2.1 §17.4's caption boxes came back as a non-zero count with no array");
        layout_job_line_items_charge(h->table->grid.ncells + h->table->ncaptions + 1);
    }
    t = h->table;
    while (t->at < t->grid.ncells + t->ncaptions) {
        const TableBoxCell *cell = t->at < t->grid.ncells ? &t->grid.cells[t->at].box : NULL;

        if (layout_job_allowance_spent()) return false;
        if (!intrinsic_inline_sizes_ask(cell != NULL ? cell->element : t->captions[t->at - t->grid.ncells])) return false;
        t->at++;
        layout_job_line_items_charge(1);
    }
    IS_COMMIT(h, is_table_release(h));
    return true;
}

/* A table's entry is keyed by its element, or by an anonymous table's container and its run's first part. */
static bool is_table_ask(TableRef table)
{
    BlockFlowRun key;
    IsHeld *h;
    bool done;

    key.after = table.element != NULL ? NULL : table.first;
    key.end = NULL;
    h = is_held_of(table.element != NULL ? table.element : table.container, IS_ENTRY_TABLE, key);
    if (h == NULL) return false;
    if (h->answered) return true;
    IS_ACTIVATION(h, done, is_table_steps(table, h));
    return done;
}

IntrinsicInlineSizes intrinsic_table_inline_sizes(TableRef table)
{
    if (table.element != NULL) return intrinsic_inline_sizes(table.element);
    return is_table_sizes(table);
}

bool intrinsic_table_inline_sizes_ask(TableRef table)
{
    if (table.element != NULL) return intrinsic_inline_sizes_ask(table.element);
    return is_table_ask(table);
}

/* css-contain-2 §3.2 "Inline-Size Containment" (and §3.1, which implies it): "the inline-axis intrinsic sizes of
   the principal box are determined as if the element had no content", by §3.1's "sizing as if empty". A block
   container or a flex container with no content has intrinsic inline sizes of zero; a replaced element's are its
   natural ones, which core/layout/replaced_element.h already answers under containment; a grid container keeps
   its explicit tracks and gutters, which its own arm sizes (`grid_container_inline_sizes_ask`'s `as_if_empty`).
   True with `*out` written where this answers. */
static bool is_contained_as_empty(lxb_dom_element_t *el, IntrinsicInlineSizes *out)
{
    CssDisplay d;
    CssPx inline_size, block_size;

    /* As CalculateMinMaxSizesIgnoringChildren: css-sizing-4 §5.1's explicit intrinsic inner size, then a form control's default
       one, then size containment. */
    if (containment_inline_size(el) && !replaced_element_of(el).replaced &&
        containment_intrinsic_size(el, false, &out->min_content)) {
        out->max_content = out->min_content;
        return true;
    }
    if (layout_text_control_default_size(el, &inline_size, &block_size)) {
        out->min_content = inline_size;
        out->max_content = inline_size;
        return true;
    }
    if (!containment_inline_size(el) || replaced_element_of(el).replaced) return false;
    d = css_computed_display(el);
    if (!block_flow_display_is_block_container(d) && !flex_item_display_is_flex_container(d)) return false;
    out->min_content = css_px(0.0);
    out->max_content = css_px(0.0);
    return true;
}

/* `intrinsic_inline_sizes`' dispatch, asking each operand its read takes: the body of `el`'s question. */
static bool is_dispatch_ask(lxb_dom_element_t *el)
{
    CssDisplay d;
    IntrinsicInlineSizes empty;
    CssPx unused;
    bool ifc;

    DCHECK(el != NULL, "css-sizing-3 §5.1's intrinsic inline sizes were asked for with no element");
    /* The read's dispatch, in its order. A replaced element is sized by natural dimensions and measures no
       run; a box neither of §9.4's contexts nor a flex or table module lays out is refused by the read. */
    if (replaced_element_of(el).replaced) return true;
    if (lxb_html_tree_node_is(lxb_dom_interface_node(el), LXB_TAG_SELECT) &&
        lxb_dom_interface_node(el)->ns == LXB_NS_HTML && layout_theme_select_uses_menu_list(el) &&
        !intrinsic_menu_list_label_width_ask(el, &unused))
        return false;
    if (is_contained_as_empty(el, &empty)) return true;
    d = css_computed_display(el);
    if (flex_item_display_is_flex_container(d)) return flex_intrinsic_inline_sizes_ask(el);
    if (table_box_kind_generates_table_box(table_box_kind(d))) return is_table_ask(table_ref_of_element(el));
    if (css_display_spells(d, CSS_KEYWORD_GRID) || css_display_spells(d, CSS_KEYWORD_INLINE_GRID)) {
        CssPx min_content, max_content;

        return grid_container_inline_sizes_ask(el, containment_inline_size(el), &min_content, &max_content);
    }
    if (!block_flow_display_is_block_container(d)) return true;
    if (!block_flow_establishes_inline_context_ask(el, &ifc)) return false;
    if (ifc) {
        BlockFlowRun whole;

        whole.after = NULL;
        whole.end = NULL;
        return intrinsic_inline_run_sizes_ask(el, whole);
    }
    return is_block_context_ask(el);
}

static IntrinsicInlineSizes is_read(lxb_dom_element_t *el);

/* The refusal of a box no arm of the read sizes. */
static void is_refuse_unsized(lxb_dom_element_t *el)
{
    char nbuf[160];

    DFAILF("css-sizing-3 §5.1's intrinsic inline sizes were asked of %s, which is not a block container and whose "
           "`display` no module here sizes (the flex, table and grid arms are above). BUILD that module's intrinsic "
           "inline sizes", box_subject(el, nbuf, sizeof nbuf));
    (void)nbuf;
}

/* Whether one of `is_read`'s arms sizes `el`'s box: the dispatch's order, where a box no arm sizes is answered by
   the dispatch with nothing asked and refused by the read. */
static bool is_sized(lxb_dom_element_t *el)
{
    IntrinsicInlineSizes empty;
    CssDisplay d;

    if (replaced_element_of(el).replaced || is_contained_as_empty(el, &empty)) return true;
    d = css_computed_display(el);
    return flex_item_display_is_flex_container(d) || table_box_kind_generates_table_box(table_box_kind(d)) ||
           css_display_spells(d, CSS_KEYWORD_GRID) || css_display_spells(d, CSS_KEYWORD_INLINE_GRID) ||
           block_flow_display_is_block_container(d);
}

bool intrinsic_size_question_run(LayoutQuestion q, LayoutAnswer *a)
{
    DCHECKF(q.kind == LAYOUT_Q_INTRINSIC_INLINE && q.element != NULL && q.code == 1,
            "an intrinsic inline size body was handed a question of kind %d with parameter %u", (int)q.kind, q.code);
    if (!is_dispatch_ask(q.element)) return false;
    if (is_sized(q.element)) a->intrinsic = is_read(q.element);
    return true;
}

/* A stacked question, so a container's measurement asking a child's pushes it rather than measuring it in its
   own C frame: the drive loop runs the child's body, and the container's held walk resumes over the answer. */
static bool is_question_ask(lxb_dom_element_t *el, LayoutAnswer *a)
{
    LayoutQuestion q;

    DCHECK(el != NULL, "css-sizing-3 §5.1's intrinsic inline sizes were asked for with no element");
    q = layout_question(LAYOUT_Q_INTRINSIC_INLINE, el, 1);
    LAYOUT_QUESTION_REPEAT_CHECK(q,
        "A box's intrinsic inline sizes asked for themselves: a descendant's contribution read its ancestor's "
        "min-content or max-content size, which is what is being measured. Fix it at the rule that re-enters, "
        "never by a limit.");
    return layout_job_ask(q, a);
}

bool intrinsic_inline_sizes_ask(lxb_dom_element_t *el)
{
    LayoutAnswer a;

    return is_question_ask(el, &a);
}

/* `in` with the room of the bar `overflow-y: scroll` gives `el` whatever it holds (css-overflow-3 §5.1 "Scrollbar Contributions
   to Sizing"). A control's default size has it already. */
static IntrinsicInlineSizes is_with_bar(lxb_dom_element_t *el, IntrinsicInlineSizes in)
{
    CssPx bar, w, h;

    if (!scroll_container_is(el) || layout_text_control_default_size(el, &w, &h)) return in;
    bar = scroll_bars_forced_px(el, false);
    in.min_content = css_px_add(in.min_content, bar);
    in.max_content = css_px_add(in.max_content, bar);
    return in;
}

/* The memoized answer, so a container's body reads each child's sizes as its asks left them and the read nests
   no frame per level. A reader that did not ask first computes the question on a drive of its own. */
IntrinsicInlineSizes intrinsic_inline_sizes(lxb_dom_element_t *el)
{
    LayoutAnswer a;
    ReplacedElement rep = replaced_element_of(el);

    /* A replaced box's natural sizes and a box sized as if empty read no operand, so they are no question: a
       container's dispatch asks neither, and its read takes them here. */
    if (rep.replaced) return is_replaced_sizes(el, &rep);
    if (is_contained_as_empty(el, &a.intrinsic)) return is_with_bar(el, a.intrinsic);
    LAYOUT_READ(is_question_ask(el, &a));
    /* A box no arm sizes was answered unread, as zero, and its read is the refusal naming it. */
    if (!is_sized(el)) is_refuse_unsized(el);
    return is_with_bar(el, a.intrinsic);
}

/* css-sizing-3 §5.1's pair from the operands the question's body asked, each child's read from the memo. */
static IntrinsicInlineSizes is_read(lxb_dom_element_t *el)
{
    IntrinsicInlineSizes out;

    DCHECK(el != NULL, "css-sizing-3 §5.1's intrinsic inline sizes were asked for with no element");
    /* The replaced question first, as CSS 2.2 §10.3 asks it before the box type: a replaced element is sized
       by natural dimensions, not children (an `img` is not as wide as its `alt`). */
    {
        ReplacedElement rep = replaced_element_of(el);

        /* Read once and handed over: HTML §15.4.2 "Images" decides from the image request, which changes as a
           reply lands, so a second `replaced_element_of` could answer about a different moment. */
        if (rep.replaced) return is_replaced_sizes(el, &rep);
    }
    if (is_contained_as_empty(el, &out)) return out;
    /* §9.4.2's condition ("an inline formatting context is established by a block container box that contains
       no block-level boxes") applies only to block containers; other boxes are dispatched to their modules. */
    {
        CssDisplay d = css_computed_display(el);
        bool container = block_flow_display_is_block_container(d);
        bool flex = flex_item_display_is_flex_container(d);
        bool table = table_box_kind_generates_table_box(table_box_kind(d));
        bool grid = css_display_spells(d, CSS_KEYWORD_GRID) || css_display_spells(d, CSS_KEYWORD_INLINE_GRID);

        /* css-flexbox-1 §3 "Flex Containers: the flex and inline-flex display values"' box: css-flexbox-1 §9.9's
           answer is the same pair in the same box. */
        if (flex) return flex_intrinsic_inline_sizes(el);
        /* CSS 2.1 §17.2 The CSS table model's `table` and `inline-table`: §17.5.2.2 Automatic table layout's pair
           in the same box; one arm because only §17.4's wrapper (the caller's question) tells them apart. */
        if (table) return is_table_sizes(table_ref_of_element(el));
        /* css-grid-1 §5.2 "Sizing Grid Containers": "The max-content size (min-content size) of a grid container
           is the sum of the grid container's track sizes (including gutters) in the appropriate axis, when the
           grid is sized under a max-content constraint (min-content constraint)." */
        if (grid) {

            LAYOUT_READ(grid_container_inline_sizes_ask(el, containment_inline_size(el), &out.min_content,
                                                    &out.max_content));
            return out;
        }
        if (!container) is_refuse_unsized(el);
    }
    /* CSS 2.2 §9.2.1 "Block-level elements and block boxes"' alternative, asked once over the whole child list
       before either algorithm: "A block container box either contains only block-level boxes or establishes an
       inline formatting context and thus contains only inline-level boxes." It is core/layout/block_flow.h's
       predicate, shared with that file's stack.
       That classification refuses some boxes itself (a misparented table-internal box, an unmodelled
       `display`), naming block_flow.c's reason. A float is reported as a fact and refused by this file's run
       walk over §9.4.2's shortened line box. */
    if (block_flow_establishes_inline_context(el)) {
        BlockFlowRun whole;

        /* The whole of `el`'s content as one run, with no break on either side. */
        whole.after = NULL;
        whole.end = NULL;
        out = intrinsic_inline_run_sizes(el, whole);
    } else {
        out = is_block_context(el);
    }
    /* Asserted at the boundary where the pair leaves this component, so callers need not floor it: a negative
       size would give CSS 2.2 §10.3.5's formula a negative used width that css-sizing-3 §3.1 "Sizing
       Properties"' "the inner size is always floored at zero" would hide (§3.1, not §3.3, whose floor is a
       step of the `border-box` conversion). */
    DCHECK(out.min_content.px >= 0.0 && out.max_content.px >= 0.0,
           "css-sizing-3 §5.1's intrinsic inline sizes came out NEGATIVE. Both arms answer a maximum taken "
           "from zero (core/layout/text_run.c's lines, `is_block_context`'s child contributions), so a "
           "negative margin can lower a term but not the answer; this is an arm that stopped starting there");
    return out;
}
