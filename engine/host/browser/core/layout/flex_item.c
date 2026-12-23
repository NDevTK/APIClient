/* css-flexbox-1 §4 "Flex Items"' box tree, §5.1's main axis and §5.2's line count. See flex_item.h. */
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/dom/dom.h>

#include "check.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_logical.h"
#include "core/layout/block_flow.h"
#include "core/layout/box_subject.h"
#include "core/layout/box_tree.h"
#include "core/layout/flex_item.h"
#include "core/layout/used_value.h"

bool flex_item_display_is_flex_container(CssDisplay display)
{
    return css_display_is_flex(display);
}

bool flex_container_is_webkit_box(lxb_dom_element_t *container)
{
    return css_computed_display(container).inner == CSS_KEYWORD_WEBKIT_BOX;
}

/* The same of the box `item` is in. */
static bool fi_in_webkit_box(lxb_dom_element_t *item)
{
    lxb_dom_element_t *parent = box_tree_parent(box_tree_child_of_node(lxb_dom_interface_node(item)));

    return parent != NULL && flex_container_is_webkit_box(parent);
}

CssKeyword flex_container_direction(lxb_dom_element_t *container)
{
    bool vertical, reverse;

    if (!flex_container_is_webkit_box(container)) return css_computed_keyword(container, "flex-direction");
    vertical = css_computed_keyword_is(container, "-webkit-box-orient", CSS_KEYWORD_VERTICAL);
    reverse = css_computed_keyword_is(container, "-webkit-box-direction", CSS_KEYWORD_REVERSE);
    if (vertical) return reverse ? CSS_KEYWORD_COLUMN_REVERSE : CSS_KEYWORD_COLUMN;
    return reverse ? CSS_KEYWORD_ROW_REVERSE : CSS_KEYWORD_ROW;
}

CssKeyword flex_container_wrap(lxb_dom_element_t *container)
{
    return flex_container_is_webkit_box(container) ? CSS_KEYWORD_NOWRAP : css_computed_keyword(container, "flex-wrap");
}

static CssAlign fi_webkit_align(CssKeyword k)
{
    CssAlign a = { k, CSS_KEYWORD_INVALID, CSS_KEYWORD_INVALID, false };

    if (k == CSS_KEYWORD_START) a.value = CSS_KEYWORD_FLEX_START;
    if (k == CSS_KEYWORD_END) a.value = CSS_KEYWORD_FLEX_END;
    if (k == CSS_KEYWORD_JUSTIFY) a.value = CSS_KEYWORD_SPACE_BETWEEN;
    if (k == CSS_KEYWORD_BASELINE) a.baseline = CSS_KEYWORD_FIRST;
    return a;
}

CssAlign flex_container_justify_content(lxb_dom_element_t *container)
{
    if (!flex_container_is_webkit_box(container)) return css_computed_align(container, "justify-content");
    return fi_webkit_align(css_computed_keyword(container, "-webkit-box-pack"));
}

CssAlign flex_container_align_items(lxb_dom_element_t *container)
{
    if (!flex_container_is_webkit_box(container)) return css_computed_align(container, "align-items");
    return fi_webkit_align(css_computed_keyword(container, "-webkit-box-align"));
}

/* The container's `display` is asserted at every entry reading a property §5 declares `Applies to: flex
   containers`: off any other box `flex-direction` reads the initial `row`, a real keyword meaning nothing
   there. */
static void fi_require_container(lxb_dom_element_t *el, const char *section)
{
    CssDisplay d;
    bool container;
    char nbuf[160];

    DCHECKF(el != NULL, "css-flexbox-1 %s was asked about a flex container with no element", section);
    d = css_computed_display(el);
    container = flex_item_display_is_flex_container(d);
    DCHECKF(container,
            "%s: css-flexbox-1 %s states its property `Applies to: flex containers`, and this element's "
            "computed `display` is neither `flex` nor `inline-flex`. §3 \"Flex Containers: the flex and "
            "inline-flex display values\" is what makes those two the whole of the set, so the value read here "
            "would be the cascade's initial keyword standing for an answer this box has no question for",
            box_subject(el, nbuf, sizeof nbuf), section);
}

FlexMainAxis flex_container_main_axis(lxb_dom_element_t *el)
{
    CssKeyword v;

    fi_require_container(el, "§5.1 \"Flex Flow Direction: the flex-direction property\"");
    v = flex_container_direction(el);
    /* §5.1: `row` takes "the same orientation as the inline axis of the current writing mode", `column` "the
       block axis of the current writing mode", and each `-reverse` swaps main-start and main-end, an order this
       answer cannot carry. */
    switch (v) {
    case CSS_KEYWORD_ROW:
    case CSS_KEYWORD_ROW_REVERSE:
        return FLEX_MAIN_AXIS_INLINE;
    case CSS_KEYWORD_COLUMN:
    case CSS_KEYWORD_COLUMN_REVERSE:
        return FLEX_MAIN_AXIS_BLOCK;
    default:
        DFAILF("computed `flex-direction` is keyword %u, outside the row's set", (unsigned)v);
        return FLEX_MAIN_AXIS_INLINE;
    }
}

bool flex_container_axis_is_vertical(lxb_dom_element_t *container, FlexAxis axis)
{
    FlexMainAxis main_axis;
    CssLogicalAxis abstract;

    DCHECK(axis == FLEX_AXIS_MAIN || axis == FLEX_AXIS_CROSS,
           "css-flexbox-1 §2 \"Flex Layout Box Model\" gives a flex container TWO axes and this is neither — "
           "\"The axis perpendicular to the main axis is called the cross axis\" is the whole of the pair");
    /* §5.1's mapping, which also establishes that `container` is a flex container at all. */
    main_axis = flex_container_main_axis(container);
    /* §2: "The axis perpendicular to the main axis is called the cross axis", read over css-writing-modes-4
       §6.1 "Abstract Dimensions"' pair: the cross axis is the other abstract axis. One expression, not four
       arms; `css_logical_init` asserts §6.4 sends the two abstract axes to different physical ones. */
    abstract = (main_axis == FLEX_MAIN_AXIS_INLINE) == (axis == FLEX_AXIS_MAIN) ? CSS_LOGICAL_AXIS_INLINE
                                                                                : CSS_LOGICAL_AXIS_BLOCK;
    return css_logical_axis_is_vertical(container, abstract);
}

/* CSS Gaps 1 §2.3 "Percentages In gap Properties" says "In Flex Layout Cyclic percentage sizes resolve against
   zero in all cases". Chrome for Testing 155.0.8059.84 resolves a flex gap's percentage against the content box
   its layout determined on the inline axis, and on the block axis only where that size is definite, zero
   otherwise and in intrinsic sizes (Blink's ResolveColumnGapLength and ResolveRowGapLength over the flex
   algorithm's child percentage size): fixture/flexgap.h's row q2, an `inline-flex` container with `column-gap:
   10%`, is 100px wide and puts its second item at 60, where §2.3 gives 50. This follows Chrome.
   Named residual. Not covered: css-flexbox-1 §9.8 "Definite and Indefinite Sizes"' rules that make a stretched
   flex item's block size definite without a declaration. Next: the §9.8 test core/layout/flex_cross_size.c's
   line stretch also names. Absence shows as a stretched container's percentage `row-gap` resolving to zero. */
CssPx flex_container_gap(lxb_dom_element_t *container, FlexAxis axis, const CssPx *content)
{
    bool block = (flex_container_main_axis(container) == FLEX_MAIN_AXIS_BLOCK) == (axis == FLEX_AXIS_MAIN);
    bool vertical = flex_container_axis_is_vertical(container, axis), definite;
    CssLength gap;

    if (!css_computed_gap(container, block, &gap)) return css_px(0.0);
    if (gap.kind == CSS_LENGTH_ABSOLUTE) return gap.px;
    definite = content != NULL && (!block || (vertical ? !used_value_height_behaves_as_auto(container)
                                                       : used_value_width_is_definite(container)));
    return css_px_max(css_length_resolve_pct(gap, definite ? *content : css_px(0.0)), css_px(0.0));
}

const char *flex_container_start_margin(lxb_dom_element_t *container, FlexAxis axis)
{
    bool inline_axis = (flex_container_main_axis(container) == FLEX_MAIN_AXIS_INLINE) == (axis == FLEX_AXIS_MAIN);
    bool swapped;
    const char *side;

    DCHECK(axis == FLEX_AXIS_MAIN || axis == FLEX_AXIS_CROSS, "a flex container's start side was asked of no axis");
    swapped = axis == FLEX_AXIS_MAIN
                  ? flex_container_direction(container) == CSS_KEYWORD_ROW_REVERSE ||
                        flex_container_direction(container) == CSS_KEYWORD_COLUMN_REVERSE
                  : flex_container_wrap(container) == CSS_KEYWORD_WRAP_REVERSE;
    side = css_logical_partner_of(container, inline_axis ? (swapped ? "margin-inline-end" : "margin-inline-start")
                                                         : (swapped ? "margin-block-end" : "margin-block-start"));
    DCHECK(side != NULL, "css-writing-modes-4 §6.4 mapped a flow-relative margin to no physical one");
    return side;
}

const char *flex_margin_opposite(const char *side)
{
    if (strcmp(side, "margin-left") == 0) return "margin-right";
    if (strcmp(side, "margin-right") == 0) return "margin-left";
    if (strcmp(side, "margin-top") == 0) return "margin-bottom";
    DCHECKF(strcmp(side, "margin-bottom") == 0, "`%s` is none of the four physical margins", side);
    return "margin-top";
}

bool flex_margin_is_low(const char *side)
{
    DCHECKF(strcmp(side, "margin-left") == 0 || strcmp(side, "margin-right") == 0 ||
                strcmp(side, "margin-top") == 0 || strcmp(side, "margin-bottom") == 0,
            "`%s` is none of the four physical margins", side);
    return strcmp(side, "margin-left") == 0 || strcmp(side, "margin-top") == 0;
}

bool flex_container_is_multi_line(lxb_dom_element_t *el)
{
    CssKeyword v;

    fi_require_container(el, "§5.2 \"Flex Line Wrapping: the flex-wrap property\"");
    v = flex_container_wrap(el);
    /* §6 "Flex Lines" defines both words over §5.2's keywords: single-line is "one with flex-wrap: nowrap",
       multi-line "one with flex-wrap: wrap or flex-wrap: wrap-reverse". */
    switch (v) {
    case CSS_KEYWORD_NOWRAP:
        return false;
    case CSS_KEYWORD_WRAP:
    case CSS_KEYWORD_WRAP_REVERSE:
        return true;
    default:
        DFAILF("computed `flex-wrap` is keyword %u, outside the row's set", (unsigned)v);
        return false;
    }
}

/* The member of `container`'s box-tree sequence `n` names (flex_item.h). The sequence never yields the container or
   an element of `display: contents` as a node, so either names the text sequence that is its content. */
static BoxTreeChild fi_member(lxb_dom_element_t *container, lxb_dom_node_t *n)
{
    BoxTreeChild m = box_tree_child_of_node(n);

    DCHECK(container != NULL && n != NULL, "a flex or grid container's child was named with no container or no node");
    if (n == lxb_dom_interface_node(container) ||
        (n->type == LXB_DOM_NODE_TYPE_ELEMENT &&
         css_computed_display_is(lxb_dom_interface_element(n), CSS_KEYWORD_CONTENTS)))
        m.kind = BOX_TREE_TEXT;
    return m;
}

/* css-display-3 §2.3 "Generating Marker Boxes: the list-item keyword" pairs `list-item` with `flow` or `flow-root`
   only, so a flex or grid container has no marker, and §2.7 blockifies its children, so it has no table part. */
static lxb_dom_node_t *fi_name(BoxTreeChild m)
{
    return box_tree_child_is_text(m) ? m.node : box_tree_child_node(m);
}

lxb_dom_node_t *flex_container_first_child(lxb_dom_element_t *container)
{
    return fi_name(box_tree_first_child(container));
}

lxb_dom_node_t *flex_container_next_child(lxb_dom_element_t *container, lxb_dom_node_t *child)
{
    return fi_name(box_tree_next_sibling(container, fi_member(container, child)));
}

lxb_dom_node_t *flex_container_prev_child(lxb_dom_element_t *container, lxb_dom_node_t *child)
{
    return fi_name(box_tree_prev_sibling(container, fi_member(container, child)));
}

bool flex_container_child_is_text(lxb_dom_element_t *container, lxb_dom_node_t *child)
{
    return child->type == LXB_DOM_NODE_TYPE_TEXT || box_tree_child_is_text(fi_member(container, child));
}

/* Nodes invisible to contiguity: css-display-3 §1 "Introduction"'s "for the purposes of CSS, all of these
   additional types of nodes are ignored, as if they didn't exist", and §2.5 "Box Generation: the none and
   contents keywords"' `none` ("anonymous box generation rules will ignore the elided elements entirely, as if
   they did not exist in the box tree"). Anything else that generates a box ends the sequence. A `contents`
   element is never asked: core/layout/box_tree.h's sequence replaces it by its children, each judged on
   itself. */
static bool fi_invisible_to_a_text_sequence(lxb_dom_node_t *n)
{
    switch (n->type) {
    case LXB_DOM_NODE_TYPE_COMMENT:
    case LXB_DOM_NODE_TYPE_PROCESSING_INSTRUCTION:
    case LXB_DOM_NODE_TYPE_DOCUMENT_TYPE:
        return true;
    case LXB_DOM_NODE_TYPE_ELEMENT:
        return css_computed_display_is(lxb_dom_interface_element(n), CSS_KEYWORD_NONE);
    default:
        return false;
    }
}

/* The maximal child text sequence containing `n`, as its two end text nodes. Walked both ways so every member
   classifies alike ("the entire text sequence"). The list is `container`'s box-tree child sequence:
   css-display-3 §1 defines text sequences "in the box tree", and §2.5 puts a `contents` element's children in
   its box parent's sequence, `->next`-unreachable across that element. `container` is a parameter because the
   caller holds it; deriving it would repeat §2.5's ascent. */
static void fi_text_sequence(lxb_dom_element_t *container, lxb_dom_node_t *n,
                             lxb_dom_node_t **first, lxb_dom_node_t **last)
{
    lxb_dom_node_t *c;

    *first = *last = n;
    for (c = flex_container_prev_child(container, n); c != NULL; c = flex_container_prev_child(container, c)) {
        if (flex_container_child_is_text(container, c)) { *first = c; continue; }
        if (!fi_invisible_to_a_text_sequence(c)) break;
    }
    for (c = flex_container_next_child(container, n); c != NULL; c = flex_container_next_child(container, c)) {
        if (flex_container_child_is_text(container, c)) { *last = c; continue; }
        if (!fi_invisible_to_a_text_sequence(c)) break;
    }
}

/* §4's white-space rule over a whole sequence: "if the entire text sequences contains only document white
   space characters (i.e. characters that can be affected by the white-space property) it is instead not
   rendered (just as if its text nodes were display:none)". The character set is core/layout/block_flow.h's
   css-text-3 §4 "White Space Processing Rules" derivation; the condition reads no declaration, unlike CSS 2.2
   §9.2.2.1 "Anonymous inline boxes". */
static bool fi_sequence_is_all_white_space(lxb_dom_element_t *container, lxb_dom_node_t *first,
                                           lxb_dom_node_t *last)
{
    lxb_dom_node_t *c = first;

    for (;;) {
        if (flex_container_child_is_text(container, c) &&
            !block_flow_member_is_all_document_white_space(fi_member(container, c)))
            return false;
        if (c == last) return true;
        /* Stepped through the same box-tree sequence the ends came from; `->next` would stop at the end of a
           `contents` element's children. */
        c = flex_container_next_child(container, c);
        DCHECK(c != NULL,
               "css-flexbox-1 §4's text sequence ran off the end of the box-tree child sequence before "
               "reaching the last node the same walk had just found, so the two ends came from different "
               "sequences");
    }
}

FlexItemChildKind flex_item_child_kind(lxb_dom_element_t *container, lxb_dom_node_t *child)
{
    lxb_dom_node_t *first, *last;

    DCHECK(container != NULL && child != NULL,
           "css-flexbox-1 §4's flex-item classification was asked about a child with no node, or with no flex "
           "container for it to be a child OF — the container is not decoration here, since §4's rule is "
           "stated over ITS child list and §4.1 reads the child's own out-of-flow status against it");
    DCHECK(box_tree_parent(fi_member(container, child)) == container,
           "css-flexbox-1 §4's flex-item classification was asked about a node that names no child of the container "
           "in core/layout/box_tree.h's sequence; `n->parent` is not that relation under css-display-3 §2.5's splice");
    if (flex_container_child_is_text(container, child)) {
        fi_text_sequence(container, child, &first, &last);
        return fi_sequence_is_all_white_space(container, first, last) ? FLEX_ITEM_CHILD_NONE
                                                                     : FLEX_ITEM_CHILD_TEXT;
    }
    switch (child->type) {
    case LXB_DOM_NODE_TYPE_ELEMENT: {
        lxb_dom_element_t *el = lxb_dom_interface_element(child);
        CssDisplay d = css_computed_display(el);

        if (css_display_spells(d, CSS_KEYWORD_NONE)) return FLEX_ITEM_CHILD_NONE;
        /* §4.1 "Absolutely-Positioned Flex Children": "As it is out-of-flow, an absolutely-positioned child of
           a flex container does not participate in flex layout." A float is not asked about: §4's example
           marks a `float: left` child a flex item ("floating is ignored"). */
        if (css_computed_keyword_is(el, "position", CSS_KEYWORD_ABSOLUTE) || css_computed_keyword_is(el, "position", CSS_KEYWORD_FIXED))
            return FLEX_ITEM_CHILD_NONE;
        return FLEX_ITEM_CHILD_ELEMENT;
    }
    case LXB_DOM_NODE_TYPE_COMMENT:
    case LXB_DOM_NODE_TYPE_PROCESSING_INSTRUCTION:
    case LXB_DOM_NODE_TYPE_DOCUMENT_TYPE:
        /* css-display-3 §1: "for the purposes of CSS, all of these additional types of nodes are ignored, as
           if they didn't exist". */
        return FLEX_ITEM_CHILD_NONE;
    default:
        DFAIL("a node type css-display-3 §1's box tree does not describe is a CHILD of a flex container being "
              "laid out — the tree this walk iterates holds elements, text, comments, processing instructions "
              "and a doctype, and a CDATA section, a document or a fragment is not a child any parser this "
              "engine runs produces there. Find the writer that inserted it");
    }
    return FLEX_ITEM_CHILD_NONE;
}

lxb_dom_node_t *flex_item_text_sequence_end(lxb_dom_element_t *container, lxb_dom_node_t *first)
{
    lxb_dom_node_t *a, *b;

    DCHECK(flex_item_child_kind(container, first) == FLEX_ITEM_CHILD_TEXT,
           "css-flexbox-1 §4's child text sequence was delimited from a node that is not inside one. §4 wraps "
           "a sequence in an anonymous flex item only where it has content, so a run started anywhere else "
           "would be an EMPTY anonymous item — a box in every sum in §9.9 that no section generates");
    fi_text_sequence(container, first, &a, &b);
    /* One past the last text node, in the container's box-tree sequence. Nodes skipped before it are inside the
       jump; one after it is left for the caller to classify as `FLEX_ITEM_CHILD_NONE`. It is a sequence
       position, because callers advance their walk to it and pass it as core/layout/block_flow.h's
       `BlockFlowRun` `end`; `b->next` is NULL at the end of a `contents` element's children. */
    return flex_container_next_child(container, b);
}

BlockFlowRun flex_item_text_sequence_run(lxb_dom_element_t *container, lxb_dom_node_t *first)
{
    BlockFlowRun run;

    run.after = flex_container_prev_child(container, first);
    run.end = flex_item_text_sequence_end(container, first);
    return run;
}

bool flex_item_is_collapsed(lxb_dom_element_t *item)
{
    DCHECK(item != NULL, "css-flexbox-1 §4.4's collapsed-item question was asked with no element");
    return css_computed_keyword_is(item, "visibility", CSS_KEYWORD_COLLAPSE);
}

/* css-flexbox-1 §7.2.1 "The flex-grow property"' and §7.2.2 "The flex-shrink property"' factor; see
   flex_item.h. Lexbor validated the `Value:` line, so a parse failure here is an engine fault, not input. */
double flex_item_flexibility_factor(lxb_dom_element_t *item, const char *name)
{
    char *v;
    char *end;
    double n;

    DCHECK(item != NULL, "css-flexbox-1 §7.2's flexibility factor was asked for with no element");
    if (fi_in_webkit_box(item)) name = "-webkit-box-flex";
    v = css_computed_value(item, name);
    DCHECKF(v != NULL,
            "the cascade produced no computed `%s` — css-flexbox-1 §7.2.1 \"The flex-grow property\" and §7.2.2 "
            "\"The flex-shrink property\" give the two an `Initial:` of `0` and `1`, so the cascade's last "
            "layer always answers",
            name);
    n = strtod(v, &end);
    DCHECKF(end != v && *end == '\0',
            "`%s` computed to `%s`, which is not the `<number [0,∞]>` css-flexbox-1 §7.2.1 \"The flex-grow "
            "property\" and §7.2.2 \"The flex-shrink property\" declare. lexbor validates the `Value:` line "
            "before the cascade sees it, so a value of another shape is a declaration that should have been "
            "dropped",
            name, v);
    free(v);
    /* A `-webkit-box-flex` alone can be below zero. */
    return n > 0.0 ? n : 0.0;
}

long flex_item_order(lxb_dom_element_t *el)
{
    bool group = fi_in_webkit_box(el);
    char *v = css_computed_value(el, group ? "-webkit-box-ordinal-group" : "order"), *endp;
    long order;
    char nbuf[160];

    DCHECKF(v != NULL, "%s: the cascade produced no computed `order` — it is in lexbor's registry with an initial "
                       "value, so the last layer always answers", box_subject(el, nbuf, sizeof nbuf));
    order = strtol(v, &endp, 10);
    DCHECKF(endp != v && *endp == '\0',
            "%s: `order` computed to `%s`, which is not the integer its `Computed value:` line states",
            box_subject(el, nbuf, sizeof nbuf), v);
    free(v);
    return group ? order - 1 : order;
}
