/* css-flexbox-1 §9.3 "Main Size Determination" and §9.7 "Resolving Flexible Lengths" over a container's flex
   lines. See flex_line.h. */
#include <math.h>
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/dom/dom.h>

#include "check.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_length.h"
#include "core/layout/aspect_ratio.h"
#include "core/layout/block_flow.h"
#include "core/layout/box_subject.h"
#include "core/layout/box_tree.h"
#include "core/layout/flex_item.h"
#include "core/layout/flex_line.h"
#include "core/layout/percentage_height.h"
#include "core/layout/intrinsic_block_size.h"
#include "core/layout/intrinsic_size.h"
#include "core/layout/item_edges.h"
#include "core/layout/layout_job.h"
#include "core/layout/layout_unit.h"
#include "core/layout/replaced_element.h"
#include "core/layout/table_wrapper.h"
#include "core/timing/thread_work.h"
#include "core/layout/used_value.h"

/* One member of §6 "Flex Lines"' line, with every operand §9.7 reads and the two values it writes.
   `el` is NULL for §4's anonymous child text sequence: that box is unstyleable, so every property answers its
   `Initial:` line (`flex-grow` 0, `flex-shrink` 1, `flex-basis` `auto` over `width: auto`, `min-width` `auto`,
   `max-width` `none`, CSS 2.1 §8's edges zero); the NULL arms below are that.
   Every size is a content box: §9.7 floors "its content-box size at zero" and §7.2.3 "The flex-basis property"
   sizes "the content box, unless otherwise specified, such as by box-sizing", so css-sizing-3 §3.3 "Box Edges
   for Sizing: the box-sizing property" converts each operand once on read. `surround` is css-sizing-3 §2.2
   "Intrinsic Size Contributions"' outer step, kept apart because §9.7 asks for outer sizes in three places
   (step 1, initial and remaining free space). */
typedef struct {
    lxb_dom_element_t *el;
    /* The item's identity: the element's node, or the first text node of an anonymous item's sequence. A
       node the child list holds, so no two items on the line can share one. */
    lxb_dom_node_t    *first;
    lxb_dom_node_t    *end;   /* one past an anonymous item's text sequence (NULL at the list's end) */
    long   order;             /* css-display-3 §3 "Display Order: the order property"'s ordinal group */
    size_t doc_index;         /* the item's position in §4's document-order walk */
    size_t line;              /* §9.3's step 5 line, counted from zero in collection order */
    CssPx  base;          /* §9.2 "Line Length Determination"'s flex base size */
    CssPx  hypothetical;  /* §9.2's hypothetical main size */
    CssPx  surround;      /* the item's main-axis margin + border + padding */
    CssPx  min_main;      /* the used min main size, css-flexbox-1 §4.5's where `min-width` is `auto` */
    CssPx  max_main;      /* read only where `has_max` */
    bool   has_max;
    double grow;          /* Blink's FlexItem holds both factors as `float`, so each is a float's value */
    double shrink;
    CssPx  target;        /* §9.7's target main size, Blink's `flexed_content_size` */
    double violation;     /* §9.7's step 4d adjustment, `clamped size - unclamped size`; its sign is the kind */
    double fraction;      /* Blink's `free_space_fraction`: this item's share of what is left when it is reached */
    bool   frozen;
} FlItem;

/* css-writing-modes-4 §7.2 "Dimensional Mapping"'s physical names of the four main-axis properties read here,
   for a vertical (`vertical`) or horizontal main axis. css-writing-modes-4 §6.4 "Abstract-to-Physical Mappings"
   decides which physical axis (`flex_container_axis_is_vertical`, core/layout/flex_item.h); §7.2 says which
   property states a size on it: "The height properties (height, min-height, and max-height) refer to the
   physical height, and the width properties (width, min-width, and max-width) refer to the physical width."
   `overflow` is here because css-flexbox-1 §4.5 "Automatic Minimum Size of Flex Items" asks it of the main axis
   ("a flex item whose computed overflow value is non-scrollable"); css-overflow-3 §3.1 "Managing Overflow: the
   overflow-x, overflow-y, and overflow properties" names its longhands physically. `flex-basis` is absent: it
   is stated over the main axis itself (css-flexbox-1 §7.2.3 "The flex-basis property"). */
typedef struct {
    const char *size;      /* `width`      or `height`     */
    const char *min_size;  /* `min-width`  or `min-height` */
    const char *max_size;  /* `max-width`  or `max-height` */
    const char *overflow;  /* `overflow-x` or `overflow-y` */
} FlMainProps;

static FlMainProps fl_main_props(bool vertical)
{
    FlMainProps p;

    p.size     = vertical ? "height"     : "width";
    p.min_size = vertical ? "min-height" : "min-width";
    p.max_size = vertical ? "max-height" : "max-width";
    p.overflow = vertical ? "overflow-y" : "overflow-x";
    return p;
}

/* css-sizing-3 §5.1 "Intrinsic Sizes"' two sizes in this container's main axis. Not core/layout/
   intrinsic_size.h's `IntrinsicInlineSizes`, which is the inline axis; the two coincide only for a `row`
   container in `horizontal-tb`.
   On the block axis it is one number twice: css-sizing-3 §3.2 says at both keywords "for a box's block size,
   unless otherwise specified, this is equivalent to its automatic size", and css-writing-modes-4 §7.2
   "Dimensional Mapping" sends that to CSS 2.1 §10.6 ("the calculation rules in CSS2.1 Section 10.6 are used in
   the block dimension"), i.e. §10.6.3's content height for a blockified item: `block_flow_auto_height`, which
   ignores the declared height. Not `used_value_block_level_content_px`, which answers a declaration:
   css-sizing-3 §5.1 assumes "an auto preferred size in that axis", and §9.2's step 3 substitutes the flex basis
   "in place of its main size". Reading the declaration would make §4.5's specified size suggestion cap itself
   and break `flex-basis: content`. */
typedef struct {
    CssPx min_content;
    CssPx max_content;
} FlMainSizes;

/* The pair for §4's anonymous child text sequence, which has no element. An anonymous block container of a
   text sequence "establishes an inline formatting context and thus contains only inline-level boxes" (CSS 2.2
   §9.2.1 "Block-level elements and block boxes"), so the block arm is CSS 2.1 §10.6.3's first item, "the bottom
   edge of the last line box", via core/layout/intrinsic_block_size.h's run entry. `style` is the container: the
   box inherits "from the enclosing non-anonymous box" (CSS 2.2 §9.2.1.1 "Anonymous block boxes") and "the
   anonymous item's box is unstyleable" (§4), as `intrinsic_inline_run_sizes` pairs it. */
static FlMainSizes fl_measure_run(lxb_dom_element_t *container, BlockFlowRun run, bool vertical)
{
    FlMainSizes out;

    if (!vertical) {
        IntrinsicInlineSizes m = intrinsic_inline_run_sizes(container, run);

        out.min_content = m.min_content;
        out.max_content = m.max_content;
        return out;
    }
    out.min_content = out.max_content = intrinsic_block_run_size(container, run);
    return out;
}

/* The item's main-axis border and padding (core/layout/item_edges.h, a table's captions included): a
   percentage padding resolves against the flex container's content box, determined before §9.3 runs
   (core/layout/intrinsic_size.c's intrinsic pass resolves it against zero, css-sizing-3 §5.2.1 "Intrinsic
   Contributions of Percentage-Sized Boxes"). §4's anonymous item has none. */
static CssPx fl_main_border_padding(lxb_dom_element_t *el, bool vertical)
{
    if (el == NULL) return css_px(0.0);
    return item_edges_border_padding(el, vertical);
}

/* One main-axis margin as §9.7 counts it: "During calculations of flex bases and flexible lengths, auto margins
   are treated as 0" (§8.1 "Aligning with auto margins"); §9.5's first step gives an `auto` one its share of the
   free space afterwards (core/layout/flex_position.h), so it is read as computed here and never asked, which
   would ask that share before the free space it divides exists. */
static CssPx fl_main_margin(lxb_dom_element_t *el, const char *name)
{
    return css_computed_length_is(el, name, CSS_KEYWORD_AUTO) ? css_px(0.0) : used_value_px(el, name);
}

/* The item's main-axis margins, `auto` ones as 0. */
static CssPx fl_main_margins(lxb_dom_element_t *el, bool vertical)
{
    if (el == NULL) return css_px(0.0);
    if (vertical) return css_px_add(fl_main_margin(el, "margin-top"), fl_main_margin(el, "margin-bottom"));
    return css_px_add(fl_main_margin(el, "margin-left"), fl_main_margin(el, "margin-right"));
}

static bool fl_transferred_main(lxb_dom_element_t *el, bool vertical, CssPx *out);

/* The pair for one element item.
   Named residual: §9.2's step 3 ends "If a cross size is needed to determine the main size (e.g. when the flex
   item's main size is in its block axis, or when it has a preferred aspect ratio) and the flex item's cross
   size is auto and not definite, in this calculation use fit-content as the flex item's cross size", and this
   walk states no cross size, so line boxes break at whatever the item's cross-size route answers. Next:
   `line_box_content_height`'s `avail` threaded through CSS 2.1 §10.6.3's walk so a caller can state the
   width, over css-flexbox-1 §9.8 "Definite and Indefinite Sizes"' cross-axis definiteness test. Absence would
   show as a `column` item with an auto, indefinite cross size whose used height changes with its cross-size
   route rather than its content.
   An item with a preferred aspect ratio (css-sizing-4 §4.1) is measured through it: `max_content` is step 3's flex base
   size of a used flex basis of content, taken from a definite cross size, and `min_content` §4.5's content-based
   minimum before its caps, "the larger of the content size suggestion and the transferred size suggestion". On the
   block axis the cross size is the item's own before flexing, which the lines context gives.
   A replaced item with a ratio and no natural or declared size takes css-sizing-3 §5.1 "Intrinsic Sizes"' stretch fit
   into `inner_main`, which is definite here. */
static FlMainSizes fl_measure_element(lxb_dom_element_t *el, CssPx inner_main, bool vertical)
{
    UsedAspectRatio r;
    FlMainSizes out;

    if (!vertical) {
        IntrinsicInlineSizes m = intrinsic_inline_sizes(el), c;
        CssLength h = css_computed_length(el, "height");
        bool through;

        /* A replaced item's inline sizes under a definite percentage height are that height's through its ratio, which
           css-sizing-3 §5.1's measurement, with no containing block, takes as an automatic one. */
        if ((h.kind == CSS_LENGTH_PERCENTAGE || h.kind == CSS_LENGTH_CALCULATED) &&
            fl_transferred_main(el, false, &out.max_content)) {
            out.min_content = out.max_content;
            return out;
        }

        if (intrinsic_is_ratio_only(el)) {
            out.min_content = css_px_max(css_px_sub(css_px_sub(inner_main, fl_main_border_padding(el, false)),
                                                    fl_main_margins(el, false)), css_px(0.0));
            out.max_content = out.min_content;
            return out;
        }
        c = aspect_ratio_inline_sizes(el, ASPECT_RATIO_USED, m, &through);
        out.min_content = through ? css_px_max(c.min_content, m.min_content) : c.min_content;
        out.max_content = c.max_content;
        return out;
    }
    /* The block arm is core/layout/intrinsic_block_size.h, which states the css-sizing-3 §3.2 derivation, the
       choice of `block_flow_auto_height`, the replaced-element refusal and the writing-mode precondition once
       for both this pass and core/layout/flex_intrinsic_size.c's §9.9.3 "Flex Item Intrinsic Size
       Contributions" (the two diverge over declarations and percentages, not this measurement). Both fields
       carry the one block size. */
    out.min_content = out.max_content = intrinsic_block_size(el);
    if (used_value_aspect_ratio(el, &r))
        (void)aspect_ratio_item_block_sizes(el, ASPECT_RATIO_USED, used_value_content_px(el, false), out.min_content,
                                            &out.max_content, &out.min_content);
    return out;
}

/* One declared main-axis size of `el` as a content-box extent: true when the property states a size, false
   when it states its initial keyword `initial` (the only keyword admitted). `name` is the caller's because
   `flex-basis` has one spelling on both axes (css-flexbox-1 §7.2.3 "The flex-basis property"); `fl_main_props`
   picks the others.
   Not core/layout/intrinsic_size.h's `intrinsic_declared_sizing_px`: that answers false for a percentage
   (css-sizing-3 §5.2.1 drops a cyclic one from a contribution), while here the basis `inner_main` is
   determined and the percentage is definite. §3.3's conversion uses the used edges, as
   `fl_main_border_padding` does. */
static bool fl_declared_main_px(lxb_dom_element_t *el, CssPx inner_main, const char *name, CssKeyword initial,
                                bool vertical, CssPx *out)
{
    CssLength len;
    CssPx declared;
    char nbuf[160];

    if (el == NULL) return false;
    len = css_computed_length(el, name);
    /* css-sizing-3 §3.2's intrinsic keywords (core/layout/intrinsic_size.h): in the inline axis the keyword's
       size, `fit-content` clamping against the item's share of `inner_main`; a block size's keyword "is
       equivalent to its automatic size", so states no size here.
       Named residual. Not covered: a `column` item's `min-height`/`max-height` keyword as a limit, which is the
       automatic block size rather than no limit. Next diff: the item's automatic block size as that limit.
       Absence shows as a `column` flex item with `max-height: min-content` flexing past its content height. */
    if (len.kind == CSS_LENGTH_KEYWORD && intrinsic_size_keyword(len.keyword)) {
        if (vertical) return false;
        *out = intrinsic_keyword_inline_px(el, len.keyword,
                                           css_px_max(css_px_sub(css_px_sub(inner_main,
                                                                            fl_main_border_padding(el, false)),
                                                                 fl_main_margins(el, false)), css_px(0.0)));
        return true;
    }
    if (len.kind == CSS_LENGTH_KEYWORD) {
        DCHECKF(len.keyword == initial,
                "%s: `%s` computed to the keyword `%s` rather than to its initial value `%s`. Of css-sizing-3 "
                "§3.2's level-3 keywords, which css-flexbox-1 §7.2.3 \"The flex-basis property\" gains by "
                "reference, the intrinsic ones are answered above and `stretch` (§4.2) is not built",
                box_subject(el, nbuf, sizeof nbuf), name, css_keyword_name(len.keyword), css_keyword_name(initial));
        return false;
    }
    /* An absolute length is the answer and is split off: `css_length_resolve_pct` serves the two kinds that
       carry a percentage (css-values-4 §10.11 "Computed Value": "with used value time information, a math
       function always simplifies down to a single numeric value") and refuses an absolute length at its
       entry, as core/layout/intrinsic_size.c's margin arm and every other caller split it. */
    if (len.kind == CSS_LENGTH_ABSOLUTE) {
        declared = len.px;
    } else {
        DCHECKF(len.kind == CSS_LENGTH_PERCENTAGE || len.kind == CSS_LENGTH_CALCULATED,
                "%s: `%s` computed to a kind outside the four core/css/css_length.h declares. The keyword arm "
                "above and the absolute arm beside this one take the other two, so this is a four-way "
                "dispatch's `default:` over an enum this engine OWNS — a guard, and not a shape "
                "css-sizing-3 §3.2 \"Sizing Values: the <length-percentage [0,∞]>, auto | none, stretch, "
                "min-content, max-content, and fit-content values\" admits and this file has not built",
                box_subject(el, nbuf, sizeof nbuf), name);
        /* css-flexbox-1 §7.2.3: "percentage values of flex-basis are resolved against the flex item's containing
           block (i.e. its flex container)". */
        /* The basis is the container's inner size on the main axis: §7.2.3 says so for `flex-basis`, and CSS 2.1
           §10.2 "Content width: the 'width' property" and §10.5 "Content height: the 'height' property" resolve a
           size percentage against the containing block (the flex container) on its own axis. A `height`
           percentage over an indefinite height behaves as `auto` (css-sizing-3 §3.2.1 "“Behaving as auto”")
           and never reaches here. */
        declared = css_length_resolve_pct(len, inner_main);
    }
    if (css_computed_keyword_is(el, "box-sizing", CSS_KEYWORD_BORDER_BOX))
        declared = css_px_max(css_px_sub(declared, fl_main_border_padding(el, vertical)), css_px(0.0));
    *out = css_px_max(declared, css_px(0.0));
    return true;
}

/* One of `el`'s cross-axis sizing properties (`name`, whose initial value is `initial`) as a content-box extent
   where it is definite: css-sizing-3 §2 "Terminology" makes "a <length>" definite, and "a <percentage> or other
   formula ... that is resolved solely against definite sizes". A percentage resolves against the flex
   container, the item's containing block, on the cross axis: a width always, a height where CSS 2.1 §10.5's
   basis exists (`used_value_containing_block_height`), as Chrome 155.0.8059.84 measures (a 50% height under a
   100px container transfers 50px; under an `auto` one, nothing). False where it states no definite size. */
static bool fl_definite_cross_px(lxb_dom_element_t *el, bool vertical, const char *name, CssKeyword initial,
                                 CssPx *out)
{
    CssLength len = css_computed_length(el, name);
    CssPx basis, declared;

    if (len.kind != CSS_LENGTH_PERCENTAGE && len.kind != CSS_LENGTH_CALCULATED)
        return intrinsic_declared_sizing_px(el, vertical ? INTRINSIC_AXIS_HORIZONTAL : INTRINSIC_AXIS_VERTICAL, name,
                                            initial, out);
    if (vertical) basis = used_value_containing_block_width(el);
    else if (!used_value_containing_block_height(el, &basis)) return false;
    declared = css_length_resolve_pct(len, basis);
    /* css-sizing-3 §3.3 "Box Edges for Sizing: the box-sizing property". */
    if (css_computed_keyword_is(el, "box-sizing", CSS_KEYWORD_BORDER_BOX))
        declared = css_px_sub(declared, item_edges_border_padding(el, !vertical));
    *out = css_px_max(declared, css_px(0.0));
    return true;
}

/* css-flexbox-1 §4.5's transferred size suggestion of `el` on the main axis: "If the item has a preferred aspect
   ratio and its preferred cross size is definite, then the transferred size suggestion is that size (clamped
   by its minimum and maximum cross sizes if they are definite), converted through the aspect ratio". False where
   the suggestion does not exist. It is also §9.2's arm B, "calculated from its used cross size and the flex
   item's aspect ratio". */
static bool fl_transferred_main(lxb_dom_element_t *el, bool vertical, CssPx *out)
{
    ReplacedElement rep;
    CssPx cross, v;

    if (el == NULL) return false;
    rep = replaced_element_of(el);
    if (!rep.replaced || !rep.has_ratio) return false;
    /* css-flexbox-1 §9.8 "Definite and Indefinite Sizes"' third rule: a stretched cross size is definite where the
       container's is. A `column` item's stretched width is an operand of `measured` already. */
    if (!vertical && used_value_height_is_stretched_definite(el))
        cross = used_value_ratio_source_height_px(el);
    else if (!fl_definite_cross_px(el, vertical, vertical ? "width" : "height", CSS_KEYWORD_AUTO, &cross))
        return false;
    if (fl_definite_cross_px(el, vertical, vertical ? "max-width" : "max-height", CSS_KEYWORD_NONE, &v))
        cross = css_px_min(cross, v);
    if (fl_definite_cross_px(el, vertical, vertical ? "min-width" : "min-height", CSS_KEYWORD_AUTO, &v))
        cross = css_px_max(cross, v);
    *out = replaced_element_transfer(&rep, cross, item_edges_border_padding(el, !vertical),
                                     item_edges_border_padding(el, vertical), vertical);
    return true;
}

/* css-flexbox-1 §4.5 "Automatic Minimum Size of Flex Items"' used value of a main-axis automatic minimum size,
   which css-sizing-3 §3.2 hands to this module ("Unless otherwise defined by the relevant layout module,
   however, it resolves to a used value of 0"). §4.5: "the used value of a main axis automatic minimum size on a
   flex item whose computed overflow value is non-scrollable is its content-based minimum size; for main-axis
   scroll containers the automatic minimum size is zero, as usual." The gate is css-overflow-3 §3.1's
   membership ("The visible and clip values are known as the non-scrollable values") over the main axis's own
   longhand (`overflow-y` for a `column` container).
   For a replaced item: "Use the smaller of the content size suggestion and the transferred size suggestion
   (if one exists), capped by the specified size suggestion (if one exists)"; for any other, "the larger",
   which with no aspect ratio is the content size suggestion alone. Either is "clamped by the maximum main
   size if it's definite".
   §9.9.3 "Flex Item Intrinsic Size Contributions" must not read this: WPT's flex-container-min-content-001.html
   (rows with `flex: 0 1 0.2ch` over 1ch content, and rows 14 and 15) expects §9.9.3's clamp without a §4.5
   floor, which core/layout/flex_intrinsic_size.c records at its step four. */
static CssPx fl_automatic_minimum_main(lxb_dom_element_t *el, CssPx inner_main, FlMainSizes measured,
                                       bool vertical)
{
    FlMainProps prop = fl_main_props(vertical);
    CssPx out = measured.min_content, v;

    /* §4's anonymous item has `overflow: visible` (non-scrollable) and no declaration to cap or clamp. */
    if (el == NULL) return out;
    if (!css_computed_keyword_is(el, prop.overflow, CSS_KEYWORD_VISIBLE) &&
        !css_computed_keyword_is(el, prop.overflow, CSS_KEYWORD_CLIP))
        return css_px(0.0);
    if (fl_transferred_main(el, vertical, &v)) out = css_px_min(out, v);
    /* "capped by the specified size suggestion (if one exists)", whose own definition is "If the item's
       preferred main size is definite and not automatic, then the specified size suggestion is that size." */
    if (fl_declared_main_px(el, inner_main, prop.size, CSS_KEYWORD_AUTO, vertical, &v)) out = css_px_min(out, v);
    /* "In either case, the size is clamped by the maximum main size if it's definite." */
    if (fl_declared_main_px(el, inner_main, prop.max_size, CSS_KEYWORD_NONE, vertical, &v)) out = css_px_min(out, v);
    return out;
}

/* The two arms of §9.2 "Line Length Determination"' step 3 this component reaches:
     - arm A, "If the item has a definite used flex basis, that's the flex base size" (shared with
       core/layout/flex_intrinsic_size.c);
     - arm B, for a used flex basis of content with a preferred aspect ratio and a definite cross size
       (`fl_transferred_main`);
     - arm E, "Otherwise, size the item into the available space using its used flex basis in place of its main
       size, treating a value of content as max-content", for a container with a determined main size.
   flex_intrinsic_size.c takes arm C instead ("the flex container is being sized under a min-content or
   max-content constraint"). They diverge only at percentages, indefinite there and definite here, so they must
   not share one function. `flex-basis: auto` is §7.1 "The flex Shorthand"'s: "When specified on a flex item,
   the auto keyword retrieves the value of the main size property as the used flex-basis. If that value is
   itself auto, then the used value is content." */
static CssPx fl_flex_base_size(lxb_dom_element_t *el, CssPx inner_main, CssPx surround, bool webkit, FlMainSizes measured,
                               bool vertical)
{
    FlMainProps prop = fl_main_props(vertical);
    CssLength basis;
    CssPx v;

    /* §4's anonymous item: `flex-basis: auto` over an `auto` main size is `content` (§7.1), which §9.2's
       last arm sizes at max-content. */
    if (webkit) {
        /* Chrome 159.0.8154.112 sizes an item of a horizontal `-webkit-box` as css-sizing-3 §3.2's fit-content into the
           whole container, whatever the items beside it take: a long paragraph in a 100px box wraps at 100px. */
        CssPx room = css_px_max(css_px_sub(inner_main, surround), measured.min_content);

        measured.max_content = css_px_min(measured.max_content, room);
    }
    if (el == NULL) return measured.max_content;
    basis = css_computed_length(el, "flex-basis");
    if (basis.kind == CSS_LENGTH_KEYWORD) {
        /* §7.1's `auto` reads "the main size property", the one the axis names (`fl_main_props`). */
        if (basis.keyword == CSS_KEYWORD_AUTO &&
            fl_declared_main_px(el, inner_main, prop.size, CSS_KEYWORD_AUTO, vertical, &v))
            return v;
        /* A used flex basis of content. */
        if (basis.keyword == CSS_KEYWORD_CONTENT || basis.keyword == CSS_KEYWORD_AUTO) {
            if (fl_transferred_main(el, vertical, &v)) return v;
            return measured.max_content;
        }
    }
    /* css-flexbox-1 §7.2.3: "if that containing block's size is indefinite, the used value for flex-basis is content", as a
       `column` container's of automatic height is, though its lines are filled at the size its items gave it. */
    if (vertical && (basis.kind == CSS_LENGTH_PERCENTAGE || basis.kind == CSS_LENGTH_CALCULATED) &&
        !used_value_containing_block_height(el, &v))
        return measured.max_content;
    if (fl_declared_main_px(el, inner_main, "flex-basis", CSS_KEYWORD_AUTO, vertical, &v)) return v;
    return measured.max_content;
}

/* §9's algorithm is one ordered list continued from §9.1 to §9.6, so step numbers here are global (§9.1's
   list opens at 1 and later sections continue it; §9.8 "Definite and Indefinite Sizes" says "see step 11" for
   §9.4's fifth item). §9.2's items are steps 2, 3 and 4.
   §9.2's step 3 closes "The hypothetical main size is the item's flex base size clamped according to its used
   min and max main sizes (and flooring the content box size at zero)", applied in CSS 2.1 §10.4 "Minimum and
   maximum widths: 'min-width' and 'max-width'"' order (max first, then min), so a `min-width` above a
   `max-width` wins. The flex base size itself is not clamped ("When determining the flex base size, the item's
   min and max main sizes are ignored (no clamping occurs)"), so both are kept on `FlItem`. */
static CssPx fl_clamp_main(const FlItem *it, CssPx v)
{
    if (it->has_max) v = css_px_min(v, it->max_main);
    v = css_px_max(v, it->min_main);
    return css_px_max(v, css_px(0.0));
}

/* One item's operands, read once: §9.7 reads each several times, and nothing can change the document between
   its steps, so §9.2's work happens here and the loop reads only this struct. */
static void fl_fill(FlItem *it, lxb_dom_element_t *container, CssPx inner_main, FlMainSizes measured, bool vertical)
{
    const bool webkit = flex_container_is_webkit_box(container);
    FlMainProps prop = fl_main_props(vertical);
    CssPx v;
    char nbuf[160];

    if (it->el != NULL) {
        ReplacedElement rep = replaced_element_of(it->el);

        CssLength cross = css_computed_length(it->el, vertical ? "width" : "height");

        /* §9.2's arm B and §4.5's transferred size suggestion read a `<length-percentage>` cross size
           (`fl_definite_cross_px`). */
        if (rep.replaced && rep.has_ratio && cross.kind == CSS_LENGTH_KEYWORD && cross.keyword != CSS_KEYWORD_AUTO)
            DFAILF("%s: this replaced flex item has a preferred aspect ratio and the cross size keyword `%s`, whose "
                   "definiteness css-flexbox-1 §9.2's arm B and §4.5's transferred size suggestion both ask. "
                   "BUILD css-sizing-3 §3.2's intrinsic keywords on a replaced box's cross size",
                   box_subject(it->el, nbuf, sizeof nbuf), css_keyword_name(cross.keyword));
        it->grow = (float)flex_item_flexibility_factor(it->el, "flex-grow");
        it->shrink = (float)flex_item_flexibility_factor(it->el, "flex-shrink");
    } else {
        /* §4's anonymous item: css-flexbox-1 §7.2.1 "The flex-grow property" and §7.2.2 "The flex-shrink
           property" give `Initial:` values of `0` and `1`; `-webkit-box-flex` is 0. */
        it->grow = 0.0;
        it->shrink = webkit ? 0.0 : 1.0;
    }
    it->surround = css_px_add(fl_main_border_padding(it->el, vertical), fl_main_margins(it->el, vertical));
    it->base = fl_flex_base_size(it->el, inner_main, it->surround, webkit && !vertical, measured, vertical);
    it->has_max = fl_declared_main_px(it->el, inner_main, prop.max_size, CSS_KEYWORD_NONE, vertical, &v);
    it->max_main = it->has_max ? v : css_px(0.0);
    /* css-sizing-3 §3.1.2 "Minimum Size Properties: the min-width and min-height properties" gives both an
       initial `auto`, which css-sizing-3 §3.2 hands to css-flexbox-1 §4.5, so the false arm is that keyword. */
    if (!fl_declared_main_px(it->el, inner_main, prop.min_size, CSS_KEYWORD_AUTO, vertical, &v))
        /* An item of a `-webkit-box` has no automatic minimum in Chrome. */
        v = webkit ? css_px(0.0) : fl_automatic_minimum_main(it->el, inner_main, measured, vertical);
    /* css-tables-3 §3.9.1 "Computing the table width": "The used min-width of a table is the greater of the
       resolved min-width, CAPMIN, and GRIDMIN", which is the table's min-content width. */
    if (!vertical && it->el != NULL && table_wrapper_generates(css_computed_display(it->el)))
        v = css_px_max(v, measured.min_content);
    it->min_main = v;
    it->hypothetical = fl_clamp_main(it, it->base);
    /* Blink's FlexItem starts `flexed_content_size` at the hypothetical size, which §9.7's step 2 gives every
       frozen item and fl_flexer_freeze gives every unfrozen one before it is flexed. */
    it->target = it->hypothetical;
    it->frozen = false;
}

/* The `horizontal-tb` requirement. Every edge and size read here is physical (css-writing-modes-4 §7.2
   "Dimensional Mapping": "The height properties … refer to the physical height, and the width properties …
   refer to the physical width"), and `fl_main_props` composes them with §5.1 over
   `flex_container_axis_is_vertical`. That settles names but not rules: §7.2 says "the calculation rules in
   CSS2.1 Section 10.3 are used for the inline dimension measurements" and "the calculation rules in CSS2.1
   Section 10.6 are used in the block dimension", and this component picks between §10.3's intrinsic pair and
   §10.6's `block_flow_auto_height` by whether the main axis is vertical. In `horizontal-tb` vertical is the
   block dimension; in a vertical mode they come apart, so this is where the second question is asked (as at
   core/layout/flex_cross_size.c's entry). What is missing then is a dimension-parameterised reading of
   intrinsic_size.c (lays line boxes out horizontally) and block_flow.c (stacks downward).
   It is asked of each item too: an item in a perpendicular mode is a css-writing-modes-4 §7.3 "Orthogonal
   Flows" box, for which §9.2's step 3 has its own arm ("lay the item out using the rules for a box in an
   orthogonal flow"), refused likewise in core/layout/flex_intrinsic_size.c. */
static void fl_require_horizontal_tb(lxb_dom_element_t *el, const char *what)
{
    char nbuf[160], wbuf[64];

    if (css_computed_keyword_is(el, "writing-mode", CSS_KEYWORD_HORIZONTAL_TB)) return;
    DFAILF("%s, computed `writing-mode` `%s`: this %s's BLOCK dimension is not the vertical one, so "
           "css-writing-modes-4 §7.2 \"Dimensional Mapping\" does not put CSS 2.1 §10.6's rules on the "
           "vertical axis and §10.3's on the horizontal one — and this component chooses between exactly "
           "those two measurements by asking which physical axis css-flexbox-1 §5.1 \"Flex Flow Direction: "
           "the flex-direction property\" sent the MAIN axis to. In a vertical writing mode the two "
           "questions come apart: a `column` container's main axis lies along the HORIZONTAL while its block "
           "dimension is the vertical one, so `fl_measure_element`'s block arm would run CSS 2.1 §10.6.3's "
           "walk for a "
           "size CSS 2.1 §10.3 owns, and its inline arm would measure a `row` container's main size with "
           "the other "
           "dimension's rules. THE REMEDY THAT STOOD HERE SAID TO BUILD css-writing-modes-4 §7.4 "
           "\"Flow-Relative Mappings\" AND THE CITATION WAS MIS-AIMED: §7.4 is the rule for WHOSE writing "
           "mode a flow-relative question is read against, the TABLE is §6.4 \"Abstract-to-Physical "
           "Mappings\", and core/css/css_logical.c holds it with its dimension rows exported as "
           "`css_logical_axis_is_vertical`. A SECOND REMEDY IS RETIRED AND IS WHAT THIS ARM NOW STANDS ON: "
           "it said the BLOCK-DIMENSION reading of §9.2 \"Line Length Determination\"' step 3 and §4.5 "
           "\"Automatic Minimum Size of Flex Items\" was absent and that building it would make this an "
           "axis parameter. IT IS BUILT and this is that parameter's remaining precondition rather than the "
           "old refusal. WHAT IS ABSENT NOW IS THE DIMENSION-PARAMETERISED READING OF THE TWO WALKS "
           "THEMSELVES — core/layout/intrinsic_size.c measures an INLINE pair by laying out line boxes "
           "horizontally and core/layout/block_flow.c stacks children DOWNWARD, so each is one physical "
           "direction's algorithm wearing a logical name. BUILD either one over the other direction and this "
           "refusal becomes a third value of the same parameter",
           box_subject(el, nbuf, sizeof nbuf), box_subject_computed(el, "writing-mode", wbuf, sizeof wbuf),
           what);
}

/* §4's item list ("Each in-flow child of a flex container becomes a flex item", text sequences wrapped once
   each), enumerated as core/layout/flex_intrinsic_size.c enumerates it, in document order; `fl_lines_build`
   reorders and breaks it. `out` may be NULL to count only; it is one walk run twice, because classifying a
   text node walks its whole sequence and a half-built list would have to carry that. */
static size_t fl_collect(lxb_dom_element_t *container, CssPx inner_main, bool vertical, FlItem *out)
{
    /* §4's child list is css-display-3 §2.5 "Box Generation: the none and contents keywords"' spliced
       sequence ("the element must be treated as if it had been replaced in the element tree by its contents"),
       from core/layout/box_tree.h; `->first_child` would hand the classification a `contents` element and
       drop its children from every sum. Every member is a node (css-display-3 §2.3 "Generating Marker Boxes:
       the list-item keyword" pairs `list-item` with `flow` or `flow-root` only). */
    lxb_dom_node_t *c = flex_container_first_child(container);
    size_t n = 0;
    char nbuf[160];

    while (c != NULL) {
        lxb_dom_node_t *next = flex_container_next_child(container, c);
        FlexItemChildKind kind = flex_item_child_kind(container, c);
        FlItem it;

        if (kind == FLEX_ITEM_CHILD_NONE) { c = next; continue; }
        memset(&it, 0, sizeof it);
        switch (kind) {
        case FLEX_ITEM_CHILD_TEXT: {
            BlockFlowRun seq = flex_item_text_sequence_run(container, c);

            next = seq.end;
            it.el = NULL;
            it.first = c;
            it.end = seq.end;
            it.order = 0;
            if (out != NULL) fl_fill(&it, container, inner_main, fl_measure_run(container, seq, vertical), vertical);
            break;
        }
        case FLEX_ITEM_CHILD_ELEMENT:
            next = flex_container_next_child(container, c);
            it.el = lxb_dom_interface_element(c);
            it.first = c;
            it.end = NULL;
            /* css-flexbox-1 §4.4 "Collapsed Items" gives this item a second layout round and this component runs
               one. §9.4 "Cross Size Determination"' step 10: "If any flex items have visibility: collapse, note
               the cross size of the line they're in as the item's strut size, and restart layout from the
               beginning. In this second layout round, when collecting items into lines, treat the collapsed
               items as having zero main size." core/layout/flex_cross_size.c walks lines through this
               collection, so this refusal covers its strut too; what is missing is step 10's two rounds. */
            if (flex_item_is_collapsed(it.el))
                DFAILF("%s: this flex item's computed `visibility` is `collapse`, so css-flexbox-1 §4.4 "
                       "\"Collapsed Items\" makes it a COLLAPSED FLEX ITEM and §9.4 \"Cross Size "
                       "Determination\"' step 10 restarts the whole of "
                       "css-flexbox-1 §9 \"Flex Layout Algorithm\" for its container with every "
                       "collapsed item at ZERO main size. This component runs §9.3 \"Main Size "
                       "Determination\" once, so the used main size it would answer is the FIRST round's — "
                       "the one a browser throws away — and every other item on the line would be flexed "
                       "against free space this item is still occupying. BUILD §9.4's STEP 10, WHICH OWNS "
                       "BOTH ROUNDS — its step 8 is built (core/layout/flex_cross_size.h) and supplies "
                       "the STRUT SIZE the second one carries, so what is absent is the two ROUNDS and "
                       "neither measurement",
                       box_subject(it.el, nbuf, sizeof nbuf));
            if (out != NULL) {
                fl_require_horizontal_tb(it.el, "FLEX ITEM");
                it.order = flex_item_order(it.el);
                fl_fill(&it, container, inner_main, fl_measure_element(it.el, inner_main, vertical), vertical);
            }
            break;
        case FLEX_ITEM_CHILD_NONE:
            /* Unreachable by the guard above; asserted because the tail would count a zeroed record that §9.7
               would give a share of free space. The arm exists for `-Wswitch`. */
            DFAIL("css-flexbox-1 §4's classification answered FLEX_ITEM_CHILD_NONE for a child this walk had "
                  "already decided to collect. The loop skips that value before it reaches this switch, so "
                  "two readings of one child list disagreed — which means the child list changed under the "
                  "walk");
            break;
        /* No `default` arm: `-Wswitch` forces a new `FlexItemChildKind` to be handled, since §9.7's line sums
           must not silently drop a member. */
        }
        DCHECK(next != c,
               "css-flexbox-1 §4's item walk did not advance past the child it had just collected, so this "
               "walk would put the same flex item on the line for ever. A text sequence always contains at "
               "least the node it was delimited from, and an element item always advances by one sibling");
        it.doc_index = n;
        if (out != NULL) out[n] = it;
        n++;
        c = next;
    }
    return n;
}

/* Whether `container` has that context for a body that measures its items on an axis, as an ask. */
static bool fl_needs_context(lxb_dom_element_t *container, bool vertical, bool *needs)
{
    bool column = flex_container_axis_is_vertical(container, FLEX_AXIS_MAIN), ready = true;
    lxb_dom_node_t *c;

    *needs = flex_container_is_multi_line(container);
    if (*needs) return true;
    if (!box_tree_children_style_ask(container)) return false;
    for (c = flex_container_first_child(container); c != NULL; c = flex_container_next_child(container, c)) {
        lxb_dom_element_t *item;
        UsedAspectRatio r;
        bool below = false;

        if (c->type != LXB_DOM_NODE_TYPE_ELEMENT || flex_item_child_kind(container, c) != FLEX_ITEM_CHILD_ELEMENT) continue;
        item = lxb_dom_interface_element(c);
        if (column && used_value_aspect_ratio(item, &r)) below = true;
        else if (!percentage_height_ask(item, vertical, &below)) ready = false;
        if (below) {
            *needs = true;
            return ready;
        }
    }
    return ready;
}

bool flex_lines_context_enter(lxb_dom_element_t *container, bool vertical, FlexLinesContext *c)
{
    DCHECK(container != NULL && c != NULL, "a flex container's lines context was entered with no container");
    *c = (FlexLinesContext){ .container = container };
    if (!fl_needs_context(container, vertical, &c->entered)) return false;
    if (c->entered) c->outer = sizing_context_enter(container);
    return true;
}

void flex_lines_context_leave(const FlexLinesContext *c)
{
    if (c->entered) sizing_context_leave(c->container, c->outer);
}

/* fl_collect's measurements asked, over the same child list and the same two kinds, so the walk that follows
   reads answered sizes under a resting drive: false ("not yet") at the first item whose measurement defers. */
static bool fl_measures_ask(lxb_dom_element_t *container, bool vertical)
{
    lxb_dom_node_t *c;

    if (!box_tree_children_style_ask(container)) return false;
    c = flex_container_first_child(container);
    while (c != NULL) {
        lxb_dom_node_t *next = flex_container_next_child(container, c);
        BlockFlowRun seq;

        switch (flex_item_child_kind(container, c)) {
        case FLEX_ITEM_CHILD_NONE:
            break;
        case FLEX_ITEM_CHILD_TEXT:
            seq = flex_item_text_sequence_run(container, c);
            next = seq.end;
            if (!(vertical ? intrinsic_block_run_size_ask(container, seq)
                           : intrinsic_inline_run_sizes_ask(container, seq)))
                return false;
            break;
        case FLEX_ITEM_CHILD_ELEMENT:
            if (!(vertical ? intrinsic_block_size_ask(lxb_dom_interface_element(c))
                           : intrinsic_inline_sizes_ask(lxb_dom_interface_element(c))) ||
                !item_edges_ask(lxb_dom_interface_element(c)))
                return false;
            break;
        }
        c = next;
    }
    return true;
}

/* One line under Blink's LineFlexer (third_party/blink/renderer/core/layout/flex/line_flexer.cc at Chromium
   155.0.8059.84). `grow` is §9.7's step 1 choice, made once for the line. */
typedef struct {
    FlItem *items;
    size_t  n;
    CssPx   inner_main;
    CssPx   gap;           /* the container's gap between adjacent items (flex_container_gap) */
    bool    grow;
    double  total_factor;  /* the unfrozen items' factors, summed afresh by each freeze */
    CssPx   initial_free;  /* §9.7's step 3 initial free space */
    CssPx   free;          /* §9.7's step 4b remaining free space */
} FlLineFlexer;

/* Which items a freeze takes: §9.7's step 2 inflexible items, or one of step 4e's two violation kinds. */
typedef enum {
    FL_FREEZE_INFLEXIBLE = 0,
    FL_FREEZE_MIN_VIOLATIONS,
    FL_FREEZE_MAX_VIOLATIONS
} FlFreeze;

static bool fl_should_freeze(const FlItem *it, bool grow, FlFreeze what)
{
    switch (what) {
    case FL_FREEZE_INFLEXIBLE:
        /* Step 2: "any item that has a flex factor of zero; if using the flex grow factor: any item that has a
           flex base size greater than its hypothetical main size; if using the flex shrink factor: any item that
           has a flex base size smaller than its hypothetical main size". */
        return (grow ? it->grow : it->shrink) == 0.0 ||
               (grow ? it->base.px > it->hypothetical.px : it->base.px < it->hypothetical.px);
    case FL_FREEZE_MIN_VIOLATIONS:
        return it->violation > 0.0;
    case FL_FREEZE_MAX_VIOLATIONS:
        return it->violation < 0.0;
    }
    DFAIL("a §9.7 freeze was asked for a kind outside FlFreeze, which this file enumerates");
    return false;
}

/* LineFlexer::FreezeItems: freezes what `what` names, then sums afresh the unfrozen factors and §9.7's
   remaining free space (step 3's sum: a frozen item's outer target size, any other's outer flex base size),
   and writes each unfrozen item's share. A share is the item's factor (grow) or its factor times its inner
   flex base size (shrink, step 4c's scaled factor) over the running sum up to and including it, so handing
   shares out from the last item back divides exactly what is left. */
static void fl_flexer_freeze(FlLineFlexer *f, FlFreeze what)
{
    double weighted_total = 0.0;
    size_t i;

    f->total_factor = 0.0;
    /* The line's n - 1 gaps are not free space; LineFlexer takes one per item and returns one. */
    f->free = css_px_sub(f->inner_main, css_px_scale(f->gap, (double)(f->n - 1)));
    for (i = 0; i < f->n; i++) {
        FlItem *it = &f->items[i];
        double factor;

        if (!it->frozen && fl_should_freeze(it, f->grow, what)) it->frozen = true;
        if (it->frozen) {
            f->free = css_px_sub(f->free, css_px_add(it->target, it->surround));
            continue;
        }
        it->violation = 0.0;
        it->target = it->hypothetical;
        factor = f->grow ? it->grow : it->shrink;
        DCHECK(factor != 0.0, "an unfrozen §9.7 item has a zero factor, which step 2's freeze takes");
        f->total_factor += factor;
        if (f->grow) {
            it->fraction = factor / f->total_factor;
        } else {
            weighted_total += factor * it->base.px;
            it->fraction = (factor * it->base.px) / weighted_total;
        }
        f->free = css_px_sub(f->free, css_px_add(it->base, it->surround));
    }
}

/* LineFlexer::ResolveFlexibleLengths, one pass of §9.7's step 4; true when step 4e froze items and the loop
   goes on. Chrome differs from the editors' text in three ways a page can observe, and this follows Chrome
   (Chrome for Testing 155.0.8059.84; fixture/uichromeedit.h measures the first):
     - step 4c's shares are handed out from the last item back, each rounded to 1/64 px, and the first
       unfrozen item takes what is left: a tab's spinner and title shrink to 5.65625px and 226.34375px, where
       the exact shares are 5.658537px and 226.341463px;
     - step 4b's less-than-one product is truncated to 1/64 px;
     - free space whose sign does not match the line's factor is not distributed, and every unfrozen item
       keeps its hypothetical main size, where step 4c would distribute it. */
static bool fl_flexer_round(FlLineFlexer *f)
{
    double total_violation = 0.0;
    size_t i, froze = 0;

    if (f->total_factor > 0.0 && f->total_factor < 1.0) {
        CssPx scaled = layout_unit_truncate(css_px_scale(f->initial_free, f->total_factor));

        if (fabs(scaled.px) < fabs(f->free.px)) f->free = scaled;
    }
    if (f->grow ? f->free.px <= 0.0 : f->free.px >= 0.0) return false;

    for (i = f->n; i-- > 0;) {
        FlItem *it = &f->items[i];
        CssPx extra, unclamped;

        if (it->frozen) continue;
        if (it->fraction == 1.0) {
            extra = f->free;
        } else if (isfinite(f->free.px * it->fraction)) {
            extra = layout_unit_round(css_px_scale(f->free, it->fraction));
        } else {
            /* A shrinking line whose unfrozen items so far all have a zero flex base size divides zero by
               zero; Blink gives such an item no share. */
            extra = css_px(0.0);
        }
        f->free = css_px_sub(f->free, extra);
        /* Step 4d: "Clamp each non-frozen item's target main size by its used min and max main sizes and floor
           its content-box size at zero." */
        unclamped = css_px_add(it->base, extra);
        it->target = fl_clamp_main(it, unclamped);
        it->violation = it->target.px - unclamped.px;
        total_violation += it->violation;
    }
    /* Step 4e: zero total violation freezes every item, which ends the loop; otherwise the items whose
       violation has the total's sign freeze, and at least one does, since they make up that sum. */
    if (total_violation == 0.0) return false;
    for (i = 0; i < f->n; i++)
        if (!f->items[i].frozen && (total_violation > 0.0 ? f->items[i].violation > 0.0
                                                          : f->items[i].violation < 0.0))
            froze++;
    DCHECKF(froze > 0, "§9.7's step 4e froze no item under a total violation of %.17g, so the violations summed "
                       "and the violations tested were different values", total_violation);
    fl_flexer_freeze(f, total_violation > 0.0 ? FL_FREEZE_MIN_VIOLATIONS : FL_FREEZE_MAX_VIOLATIONS);
    return true;
}

/* css-flexbox-1 §9.7 "Resolving Flexible Lengths" over one line, ending "Set each item's used main size to its
   target main size" (`target` on return). Each pass that continues freezes at least one item, so the loop
   ends; an iteration cap would be a bound. */
static void fl_resolve(FlItem *items, size_t n, CssPx inner_main, CssPx gap)
{
    FlLineFlexer f;
    CssPx sum_hypothetical = css_px(0.0);
    size_t i;

    for (i = 0; i < n; i++) {
        DCHECK(!items[i].frozen && items[i].target.px == items[i].hypothetical.px,
               "a §9.7 item reached its line frozen or away from its hypothetical main size");
        sum_hypothetical = css_px_add(sum_hypothetical, css_px_add(items[i].hypothetical, items[i].surround));
    }
    /* The sum is the line's as §9.3's step 5 collected it, gaps included (Blink's InitialFlexLine). */
    sum_hypothetical = css_px_add(sum_hypothetical, css_px_scale(gap, (double)(n - 1)));
    f.items = items;
    f.n = n;
    f.inner_main = inner_main;
    f.gap = gap;
    /* Step 1: "If the sum is less than the flex container's inner main size, use the flex grow factor for the
       rest of this algorithm; otherwise, use the flex shrink factor." */
    f.grow = sum_hypothetical.px < inner_main.px;
    fl_flexer_freeze(&f, FL_FREEZE_INFLEXIBLE);
    f.initial_free = f.free;
    while (fl_flexer_round(&f)) {}
}

/* css-display-3 §3 "Display Order: the order property": "Flex and grid containers lay out their contents in
   order-modified document order, starting from the lowest numbered ordinal group and going up. Items with the
   same ordinal group are laid out in the order they appear in the source document." `doc_index` breaks ties,
   which makes the sort stable whatever qsort does. */
int flex_line_order_compare(long order_a, size_t doc_a, long order_b, size_t doc_b)
{
    if (order_a != order_b) return order_a < order_b ? -1 : 1;
    DCHECK(doc_a != doc_b, "two flex items of one container share a document-order position");
    return doc_a < doc_b ? -1 : 1;
}

static int fl_order_compare(const void *a, const void *b)
{
    const FlItem *x = (const FlItem *)a, *y = (const FlItem *)b;

    return flex_line_order_compare(x->order, x->doc_index, y->order, y->doc_index);
}

/* §9.3's step 5, "Collect flex items into flex lines", over `items` in order-modified document order, writing
   each item's `line`; returns the line count. "If the flex container is single-line, collect all the flex
   items into a single flex line. Otherwise, starting from the first uncollected item, collect consecutive
   items one by one until the first time that the next collected item would not fit into the flex container's
   inner main size … If the very first uncollected item wouldn't fit, collect just it into the line. For this
   step, the size of a flex item is its outer hypothetical main size."
   Step 5's forced breaks come from §10 "Fragmenting Flex Layout", which applies in a fragmentation context;
   this engine's layout establishes none, so there is no forced break to honour.
   Each item after the first on a line is preceded by the container's `gap`, as CSS Gaps 1 §2.1's gutter between
   adjacent items is (Blink's BreakIntoLines counts it before the item it tests). */
size_t flex_line_break_step(FlexLineBreak *b, CssPx outer, CssPx inner_main, CssPx gap, bool multi_line)
{
    DCHECK(b != NULL, "§9.3's step 5 was stepped with no line state");
    if (multi_line && b->open && b->used + gap.px + outer.px > inner_main.px) {
        b->line++;
        b->open = false;
    }
    b->used = (b->open ? b->used + gap.px : 0.0) + outer.px;
    b->open = true;
    return b->line;
}

static size_t fl_break_lines(FlItem *items, size_t n, CssPx inner_main, CssPx gap, bool multi_line)
{
    FlexLineBreak b = { 0.0, false, 0 };
    size_t i;

    for (i = 0; i < n; i++)
        items[i].line = flex_line_break_step(&b, css_px_add(items[i].hypothetical, items[i].surround), inner_main,
                                             gap, multi_line);
    return n == 0 ? 0 : b.line + 1;
}

/* §9.2 and §9.3's steps up to 5 for `container`, whose main-axis content box is `inner_main`: its items
   measured, in order-modified document order, and broken into lines. Returns the item count with `*items` owned
   by the caller (NULL when there are none). */
static size_t fl_lines_build(lxb_dom_element_t *container, CssPx inner_main, FlItem **items, CssPx *gap,
                             size_t *lines)
{
    size_t n, filled;
    bool vertical;

    DCHECK(container != NULL && items != NULL && gap != NULL && lines != NULL,
           "css-flexbox-1 §9.3 \"Main Size Determination\"'s lines were asked for with no container or no out");
    /* §5.1's mapping, asked first over the whole container: which physical axis is the main one is a fact of
       its `flex-direction` (§9.3 and §9.4 share no step). `fl_measure_element` and `fl_measure_run` measure
       either dimension. */
    vertical = flex_container_axis_is_vertical(container, FLEX_AXIS_MAIN);
    fl_require_horizontal_tb(container, "FLEX CONTAINER");
    /* §9.2 "Line Length Determination"'s step 2 for the main axis, first arm: "if that dimension of the flex
       container's content box is a definite size, use that". A `row` container's inline size is CSS 2.1
       §10.3.3's equation (core/layout/used_value.h). A `column` container's declared `height` is §10.6's used
       value; an auto one reaches core/layout/block_flow.c, which answers it with §9.2's last step ("The
       automatic block size of a block-level flex container is its max-content size") through
       `flex_intrinsic_automatic_block_size_ask`. So no definiteness gate here.
       It is the content box (§9.2 says "content box"; `used_value_px` would be the border box under
       `border-box`), on the main axis, "that dimension". The caller asked it outside the lines context: the
       container's own size is no answer of that context, and a read inside it would miss what the ask paid. */
    *gap = flex_container_gap(container, FLEX_AXIS_MAIN, &inner_main);
    *items = NULL;
    *lines = 0;
    n = fl_collect(container, inner_main, vertical, NULL);
    if (n == 0) return 0;
    *items = (FlItem *)layout_job_scratch_calloc(n, sizeof **items);
    CHECK(*items != NULL,
          "allocating css-flexbox-1 §6 \"Flex Lines\"' items for §9.7 \"Resolving Flexible Lengths\" failed. "
          "The record is one per flex item of ONE container and its caller frees it before returning, so this "
          "is the physical RAM floor and not a leak");
    filled = fl_collect(container, inner_main, vertical, *items);
    DCHECK(filled == n,
           "css-flexbox-1 §4 \"Flex Items\"' walk counted one number of items and then filled another over the "
           "same child list, so the list changed under the walk");
    qsort(*items, n, sizeof **items, fl_order_compare);
    *lines = fl_break_lines(*items, n, inner_main, *gap, flex_container_is_multi_line(container));
    return n;
}

/* What LAYOUT_Q_FLEX_LINES answers, in the job's answer storage: §9.3's step 5 members in order-modified
   document order with their lines, and each one's §9.7 used main size (`target`). */
struct FlexLinesAnswer {
    size_t n, lines;
    FlexLineMember *members;
    CssPx *target;
};

bool flex_lines_answer_same(const struct FlexLinesAnswer *a, const struct FlexLinesAnswer *b)
{
    size_t i;

    if (a->n != b->n || a->lines != b->lines) return false;
    for (i = 0; i < a->n; i++)
        if (!layout_node_same(a->members[i].first, b->members[i].first) || a->members[i].line != b->members[i].line ||
            !layout_example_same(a->target[i], b->target[i]))
            return false;
    return true;
}

uint64_t flex_lines_answer_digest(uint64_t h, const struct FlexLinesAnswer *a)
{
    size_t i;

    h = layout_digest_u64(layout_digest_u64(h, a->n), a->lines);
    for (i = 0; i < a->n; i++) {
        h = layout_digest_u64(layout_digest_u64(h, (uintptr_t)a->members[i].first), (uintptr_t)a->members[i].end);
        h = layout_digest_px(layout_digest_u64(layout_digest_u64(h, a->members[i].anonymous), a->members[i].line), a->target[i]);
    }
    return h;
}

/* §9.3's steps 5 and 6 over measured operands, copied into the job's storage; `inner_main` is §9.2's step 2. */
static const struct FlexLinesAnswer *fl_answer_of(lxb_dom_element_t *container, CssPx inner_main)
{
    struct FlexLinesAnswer *a;
    FlItem *items;
    size_t n, i, start, lines;
    CssPx gap;

    n = fl_lines_build(container, inner_main, &items, &gap, &lines);
    /* §9.3's step 6, "Resolve the flexible lengths of all the flex items to find their used main size", which
       §9.7 states per line ("To resolve the flexible lengths of the items within a flex line"). Each line is a
       contiguous run of the reordered items. */
    for (start = 0; start < n; ) {
        size_t end = start;

        while (end < n && items[end].line == items[start].line) end++;
        fl_resolve(items + start, end - start, inner_main, gap);
        start = end;
    }
    DCHECK(n == 0 || items[n - 1].line + 1 == lines, "§9.3's step 5 counted a different number of lines than it wrote");
    a = layout_job_answer_storage(sizeof *a + n * (sizeof *a->members + sizeof *a->target));
    a->n = n;
    a->lines = lines;
    a->members = (FlexLineMember *)(a + 1);
    a->target = (CssPx *)(a->members + n);
    for (i = 0; i < n; i++) {
        a->members[i].first = items[i].first;
        a->members[i].anonymous = items[i].el == NULL;
        a->members[i].end = items[i].end;
        a->members[i].line = items[i].line;
        a->target[i] = items[i].target;
    }
    layout_job_scratch_free(items);
    return a;
}

bool flex_line_question_run(LayoutQuestion q, LayoutAnswer *a)
{
    CssPx inner;
    FlexLinesContext context;
    bool vertical, ready;

    DCHECKF(q.kind == LAYOUT_Q_FLEX_LINES && q.element != NULL && q.code == 1,
            "a flex lines body was handed a question of kind %d with parameter %u", (int)q.kind, q.code);
    vertical = flex_container_axis_is_vertical(q.element, FLEX_AXIS_MAIN);
    /* §9.2's step 2 reads the container's main-axis content box, whose containing-block chain can cross an
       enclosing container's lines or a grid's columns, and step 3 each item's measurement, in its lines context;
       the lines are built from those measurements there too. */
    inner = used_value_content_px(q.element, vertical);
    if (!flex_lines_context_enter(q.element, vertical, &context)) return false;
    ready = fl_measures_ask(q.element, vertical);
    if (ready) a->flex_lines = fl_answer_of(q.element, inner);
    flex_lines_context_leave(&context);
    return ready;
}

/* The lines asked of the job: true with `*out` the memoized answer, or false ("not yet") with the question
   suspended for the caller's drive. */
static bool fl_lines_ask(lxb_dom_element_t *container, const struct FlexLinesAnswer **out)
{
    static const struct FlexLinesAnswer NONE;
    LayoutQuestion q;
    LayoutAnswer a;

    DCHECK(container != NULL && out != NULL, "a flex container's lines were asked with no container or no answer");
    q = layout_question(LAYOUT_Q_FLEX_LINES, container, 1);
    LAYOUT_QUESTION_REPEAT_CHECK(q,
        "A flex container's lines asked for themselves: an item's measurement or the container's main size read "
        "an item's used main size, which these lines decide. Fix it at the rule that re-enters, never by a "
        "limit.");
    if (!layout_job_ask(q, &a)) return false;
    /* A cycle's zero answer is a container with no item (layout_job_ask). */
    *out = a.flex_lines != NULL ? a.flex_lines : &NONE;
    return true;
}

/* The lines read. The answer is the memo's and outlives the read. */
static const struct FlexLinesAnswer *fl_lines(lxb_dom_element_t *container)
{
    const struct FlexLinesAnswer *a;

    LAYOUT_READ(fl_lines_ask(container, &a));
    return a;
}

bool flex_line_lines_ask(lxb_dom_element_t *container)
{
    const struct FlexLinesAnswer *a;

    return fl_lines_ask(container, &a);
}

/* `item`'s §9.7 target in the lines `a` answers for `container`. */
static CssPx fl_target_of(const struct FlexLinesAnswer *a, lxb_dom_element_t *container, lxb_dom_node_t *item)
{
    char nbuf[160];
    size_t i;

    DCHECK(container != NULL && item != NULL,
           "css-flexbox-1 §9.3 \"Main Size Determination\"'s used main size was asked for with no container "
           "or no item");
    for (i = 0; i < a->n; i++)
        if (a->members[i].first == item) return a->target[i];
    DFAILF("%s: css-flexbox-1 §4 \"Flex Items\"' walk over this item's own flex container did not produce "
           "the item the used main size was asked for. Every caller establishes that it IS one before asking "
           "— core/layout/used_value.c classifies the box as a flex item from its box parent's `display`, and "
           "core/layout/flex_cross_size.c reaches §4's anonymous item through the container's members — so the "
           "two readings of one child list have disagreed, and the number this entry would otherwise return "
           "is another item's",
           box_subject_node(item, nbuf, sizeof nbuf));
    return css_px(0.0);
}

CssPx flex_line_used_main_size(lxb_dom_element_t *container, lxb_dom_node_t *item)
{
    return fl_target_of(fl_lines(container), container, item);
}

bool flex_line_used_main_size_ask(lxb_dom_element_t *container, lxb_dom_node_t *item, CssPx *out)
{
    const struct FlexLinesAnswer *a;

    DCHECK(out != NULL, "css-flexbox-1 §9.7's used main size was asked for with nowhere to put it");
    if (!fl_lines_ask(container, &a)) return false;
    *out = fl_target_of(a, container, item);
    return true;
}

/* The answer's members copied to a calloc'd list the caller frees (NULL when there are none). */
static size_t fl_members_copy(const struct FlexLinesAnswer *a, FlexLineMember **out)
{
    *out = NULL;
    if (a->n == 0) return 0;
    *out = (FlexLineMember *)layout_job_scratch_calloc(a->n, sizeof **out);
    CHECK(*out != NULL, "allocating css-flexbox-1 §6 \"Flex Lines\"' membership list failed — it is one record "
                        "per flex item of one container, so this is the physical RAM floor");
    memcpy(*out, a->members, a->n * sizeof **out);
    return a->n;
}

size_t flex_line_members(lxb_dom_element_t *container, FlexLineMember **out)
{
    DCHECK(out != NULL, "css-flexbox-1 §9.3's line membership was asked for with nowhere to put it");
    return fl_members_copy(fl_lines(container), out);
}

bool flex_line_members_ask(lxb_dom_element_t *container, FlexLineMember **out, size_t *n)
{
    const struct FlexLinesAnswer *a;

    DCHECK(container != NULL && out != NULL && n != NULL,
           "css-flexbox-1 §9.3's line membership was asked for with no container or nowhere to put it");
    if (!fl_lines_ask(container, &a)) return false;
    *n = fl_members_copy(a, out);
    return true;
}
