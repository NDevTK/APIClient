/* css-flexbox-1 §9.5 "Main-Axis Alignment" and §9.6 "Cross-Axis Alignment"; see flex_position.h. */
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/dom/dom.h>

#include "check.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_keyword.h"
#include "core/css/css_length.h"
#include "core/css/css_logical.h"
#include "core/layout/block_flow.h"
#include "core/layout/box_subject.h"
#include "core/layout/box_tree.h"
#include "core/layout/flex_baseline.h"
#include "core/layout/flex_cross_size.h"
#include "core/layout/flex_item.h"
#include "core/layout/flex_line.h"
#include "core/layout/flex_position.h"
#include "core/layout/item_edges.h"
#include "core/layout/layout_job.h"
#include "core/layout/used_value.h"
#include "core/timing/thread_work.h"
#include <lexbor/core/base.h>   /* lexbor_malloc: the allocator the engine gives its refusal edge */

/* The container's two axes as physical sides, derived once per entry: whether the main axis is the vertical one,
   and the margin longhand on its main-start and cross-start sides (core/layout/flex_item.h) and on its own start
   side in the cross axis, css-align-3 §4.1's `start` (its block-start in `row`, its inline-start in `column`). */
typedef struct {
    bool        main_vertical;
    const char *main_start;   /* the margin on the main-start side */
    const char *cross_start;  /* the margin on the cross-start side */
    const char *start;        /* the margin on the container's start side in the cross axis */
} FpAxes;

/* css-flexbox-1 §5.2 "Flex Line Wrapping: the flex-wrap property": "When flex-wrap is wrap-reverse, the
   cross-start and cross-end directions are swapped", so the container's start side is its cross-start side
   under every other value and its cross-end side under that one. */
static bool fp_start_is_cross_start(FpAxes a)
{
    return strcmp(a.start, a.cross_start) == 0;
}

/* The container's start side in the cross axis, for `FpAxes.start`. */
static const char *fp_start_side(lxb_dom_element_t *container, bool main_vertical)
{
    const char *side = css_logical_partner_of(container, main_vertical ? "margin-inline-start" : "margin-block-start");

    DCHECK(side != NULL, "css-writing-modes-4 §6.4 mapped a flow-relative margin to no physical one");
    return side;
}

/* One item's main-axis terms: its border-box extent, and its two margins with `auto` ones zero and flagged. */
typedef struct {
    CssPx border, m_start, m_end;
    bool  auto_start, auto_end;
} FpMain;

/* A margin on one side of `el`, `auto` read as computed (used_value.c refuses an `auto` flex-item margin). */
static CssPx fp_margin(lxb_dom_element_t *el, const char *name, bool *is_auto)
{
    *is_auto = css_computed_length_is(el, name, CSS_KEYWORD_AUTO);
    return *is_auto ? css_px(0.0) : used_value_px(el, name);
}

/* §9.5 step 1's operand for one member. An anonymous item (§4) has the initial margins, border and padding,
   so its border box is its used main size, read from the lines answer the caller's members came from. */
static FpMain fp_main_terms(lxb_dom_element_t *container, const FlexLineMember *m, FpAxes a)
{
    FpMain t = { css_px(0.0), css_px(0.0), css_px(0.0), false, false };
    lxb_dom_element_t *el;
    char nbuf[160];

    if (m->anonymous) {
        bool served = flex_line_used_main_size_ask(container, m->first, &t.border);

        DCHECK(served, "an anonymous flex item's used main size was not answered while its container's members, "
                       "read from the same lines answer, were");
        return t;
    }
    el = lxb_dom_interface_element(m->first);
    if (flex_item_is_collapsed(el))
        DFAILF("%s: css-flexbox-1 §4.4 \"Collapsed Items\" leaves a collapsed item a strut on its line, which "
               "§9.5 places with zero main size; build the strut here before positioning its siblings",
               box_subject(el, nbuf, sizeof nbuf));
    t.border = item_edges_border_box(el, a.main_vertical);
    t.m_start = fp_margin(el, a.main_start, &t.auto_start);
    t.m_end = fp_margin(el, flex_margin_opposite(a.main_start), &t.auto_end);
    return t;
}

/* css-align-3 §4.1 "Positional Alignment: the center, start, end, self-start, self-end, flow-start, flow-end,
   flex-start, flex-end, left, and right keywords"' `justify-content` position `v` on §9.5's main axis, as the
   share of the free space before the first item: 0 at main-start, 1 at main-end. `start` and `end` are the
   container's own edges in the main axis and `left` and `right` physical ones, which in a `column` container
   "behaves as start" because the axis "is not parallel with either left↔right axis". */
static double fp_main_share(lxb_dom_element_t *container, CssKeyword v, FpAxes a)
{
    bool start_is_main_start = !css_computed_keyword_is(container, "flex-direction", CSS_KEYWORD_ROW_REVERSE) &&
                               !css_computed_keyword_is(container, "flex-direction", CSS_KEYWORD_COLUMN_REVERSE);

    if (a.main_vertical && (v == CSS_KEYWORD_LEFT || v == CSS_KEYWORD_RIGHT)) v = CSS_KEYWORD_START;
    switch (v) {
    case CSS_KEYWORD_FLEX_START: return 0.0;
    case CSS_KEYWORD_FLEX_END:   return 1.0;
    case CSS_KEYWORD_CENTER:     return 0.5;
    case CSS_KEYWORD_START:      return start_is_main_start ? 0.0 : 1.0;
    case CSS_KEYWORD_END:        return start_is_main_start ? 1.0 : 0.0;
    case CSS_KEYWORD_LEFT:       return flex_margin_is_low(a.main_start) ? 0.0 : 1.0;
    case CSS_KEYWORD_RIGHT:      return flex_margin_is_low(a.main_start) ? 1.0 : 0.0;
    default:
        DFAILF("`%s` reached the main-axis share and is no `justify-content` position", css_keyword_name(v));
        return 0.0;
    }
}

/* The line of the item `first` names (flex_line_members' identity node) among the container's members `m`. */
static size_t fp_line_index(const FlexLineMember *m, size_t n, const lxb_dom_node_t *first)
{
    size_t i;
    char nbuf[160];

    for (i = 0; i < n; i++)
        if (m[i].first == first) return m[i].line;
    DFAILF("%s: §9.3's step 5 collected no flex item this node names in its container — an element item is "
           "named by its element and an anonymous one by its sequence's first text node only",
           box_subject_node((lxb_dom_node_t *)first, nbuf, sizeof nbuf));
    return 0;
}

/* The members of the flex line holding the item `first` names, in order, out of the container's members `m`, to
   a calloc'd `*out` the caller frees; returns how many. §9.5 and §9.6 run per line. */
static size_t fp_line_of(const FlexLineMember *m, size_t n, const lxb_dom_node_t *first, FlexLineMember **out)
{
    size_t line = fp_line_index(m, n, first), i, k = 0;

    *out = n == 0 ? NULL : lexbor_calloc(n, sizeof **out);
    CHECK(n == 0 || *out != NULL, "out of memory holding one flex line's members");
    for (i = 0; i < n; i++)
        if (m[i].line == line) (*out)[k++] = m[i];
    return k;
}

/* One member's §9.5 placement on its line: the distance from the line's main-start edge to its border box's
   main-start edge, its main extent, and its used main-start and main-end margins. */
typedef struct {
    CssPx at, border, ms, me;
} FpMainPlace;

/* §9.5 for one line, the `n` members `m` in order: each one's placement into `out`. Free space is decided on the
   examples, as css_length.h's extremes are. The container's gap (CSS Gaps 1 §2.1) separates adjacent items and is
   not free space, and `justify-content`'s distributed space is added to it (Blink's FlexLayoutAlgorithm). */
static void fp_line_main(lxb_dom_element_t *container, const FlexLineMember *m, size_t n, FpAxes a, FpMainPlace *out)
{
    size_t i, nauto = 0;
    FpMain *t;
    CssPx inner = used_value_content_px(container, a.main_vertical), free_space = inner, lead = css_px(0.0);
    CssPx gap = css_px(0.0), share = css_px(0.0), pos, item_gap = flex_container_gap(container, FLEX_AXIS_MAIN, &inner);
    CssAlign jc;

    if (n > 1) free_space = css_px_sub(free_space, css_px_scale(item_gap, (double)(n - 1)));
    t = n == 0 ? NULL : lexbor_calloc(n, sizeof *t);
    CHECK(n == 0 || t != NULL, "out of memory holding one flex line's main-axis terms");
    for (i = 0; i < n; i++) {
        t[i] = fp_main_terms(container, &m[i], a);
        free_space = css_px_sub(free_space, css_px_add(t[i].border, css_px_add(t[i].m_start, t[i].m_end)));
        nauto += (size_t)t[i].auto_start + (size_t)t[i].auto_end;
    }
    /* Step 1: "If the remaining free space is positive and at least one main-axis margin on this line is auto,
       distribute the free space equally among these margins. Otherwise, set all auto margins to zero." */
    if (free_space.px > 0.0 && nauto > 0) {
        share = css_px_scale(free_space, 1.0 / (double)nauto);
        free_space = css_px(0.0);
    }
    /* Step 2, over css-align-3 §5.1's `justify-content`. A distribution that cannot distribute takes
       css-align-3 §4.3's fallback, `safe flow-start` or `safe center`, and css-align-3 §4.4's `safe` aligns an
       overflowing subject "as if the alignment mode were flow-start", the main-start side here: with no
       positive free space all three lead with nothing. */
    jc = css_computed_align(container, "justify-content");
    switch (jc.value) {
    /* css-align-3 §5.1.3 "Flex Containers": `normal` "behaves as stretch", and `stretch` "behaves as
       flex-start" because flex controls main-axis stretching. */
    case CSS_KEYWORD_NORMAL:
    case CSS_KEYWORD_STRETCH:
        break;
    case CSS_KEYWORD_SPACE_BETWEEN:
        if (free_space.px > 0.0 && n > 1) gap = css_px_scale(free_space, 1.0 / (double)(n - 1));
        break;
    case CSS_KEYWORD_SPACE_AROUND:
        if (free_space.px > 0.0) {
            gap = css_px_scale(free_space, 1.0 / (double)n);
            lead = css_px_scale(gap, 0.5);
        }
        break;
    case CSS_KEYWORD_SPACE_EVENLY:
        if (free_space.px > 0.0) {
            gap = css_px_scale(free_space, 1.0 / (double)(n + 1));
            lead = gap;
        }
        break;
    default:
        if (jc.overflow != CSS_KEYWORD_SAFE || free_space.px >= 0.0)
            lead = css_px_scale(free_space, fp_main_share(container, jc.value, a));
        break;
    }
    pos = lead;
    for (i = 0; i < n; i++) {
        out[i].ms = t[i].auto_start ? share : t[i].m_start;
        out[i].me = t[i].auto_end ? share : t[i].m_end;
        out[i].border = t[i].border;
        pos = css_px_add(pos, out[i].ms);
        out[i].at = pos;
        pos = css_px_add(css_px_add(pos, t[i].border), css_px_add(out[i].me, css_px_add(gap, item_gap)));
    }
    free(t);
}

/* §9.5 for the line holding `item` (fp_line_main), read for `item`: its placement's distance with `*border`,
   `*ms` and `*me`. `all` is the container's members. */
static CssPx fp_main_offset(lxb_dom_element_t *container, const FlexLineMember *all, size_t n_all,
                            const lxb_dom_node_t *item, FpAxes a, CssPx *border, CssPx *ms, CssPx *me)
{
    FlexLineMember *m = NULL;
    size_t n = fp_line_of(all, n_all, item, &m), i;
    FpMainPlace *p = n == 0 ? NULL : lexbor_calloc(n, sizeof *p);
    CssPx at = css_px(0.0);
    bool found = false;
    char nbuf[160];

    CHECK(n == 0 || p != NULL, "out of memory holding one flex line's placements");
    fp_line_main(container, m, n, a, p);
    for (i = 0; i < n; i++)
        if (m[i].first == item) {
            at = p[i].at;
            *border = p[i].border;
            *ms = p[i].ms;
            *me = p[i].me;
            found = true;
        }
    DCHECKF(found, "%s: §9.3's step 5 collected no flex item this node names in its container",
            box_subject_node((lxb_dom_node_t *)item, nbuf, sizeof nbuf));
    free(p);
    free(m);
    return at;
}

/* §9.6 step 13 for `item` on the one line, whose cross size is `line`: its used cross-start and cross-end
   margins, and whether either was `auto` (step 14 then does not align it). */
static bool fp_cross_margins(lxb_dom_element_t *item, FpAxes a, CssPx line, CssPx *mt, CssPx *mb)
{
    bool auto_top, auto_bottom;
    CssPx outer, diff;

    *mt = fp_margin(item, a.cross_start, &auto_top);
    *mb = fp_margin(item, flex_margin_opposite(a.cross_start), &auto_bottom);
    if (!auto_top && !auto_bottom) return false;
    outer = css_px_add(item_edges_border_box(item, !a.main_vertical), css_px_add(*mt, *mb));
    diff = css_px_sub(line, outer);
    /* "If its outer cross size (treating those auto margins as zero) is less than the cross size of its flex
       line, distribute the difference in those sizes equally to the auto margins." Its "Otherwise" sets the
       opposite margin to make the outer size the line's; Chrome for Testing 155.0.8059.84 leaves every margin
       as it was, the `auto` ones at zero (flex_layout_algorithm.cc clamps the space at zero), and reports
       that through getComputedStyle (fixture/flexautomargin.h). The item stands at the same place either way:
       only a single-line container's line can be shorter than an item, and its start margin is zero in both. */
    if (diff.px > 0.0) {
        CssPx each = css_px_scale(diff, auto_top && auto_bottom ? 0.5 : 1.0);

        if (auto_top) *mt = each;
        if (auto_bottom) *mb = each;
    }
    return true;
}

/* css-align-3 §6.2's `align-self` position `align` (resolved, not `baseline`) as the share of the line's free
   cross space before `item`'s margin box: 0 at cross-start, 1 at cross-end. `flex-start` is the line's
   cross-start edge and `start` the container's start side (css-align-3 §4.1), which differ under
   `wrap-reverse`. */
static double fp_cross_share(lxb_dom_element_t *item, CssAlign align, FpAxes a)
{
    char nbuf[160];

    switch (align.value) {
    /* css-align-3 §6.2.4 "Flex Items": `normal` "Behaves as stretch". A stretched item's used cross size
       already fills the line (§9.4 step 11), and one that is not stretched takes css-align-3 §4.3's
       `flex-start` fallback. */
    case CSS_KEYWORD_NORMAL:
    case CSS_KEYWORD_STRETCH:
    case CSS_KEYWORD_FLEX_START:
        return 0.0;
    case CSS_KEYWORD_FLEX_END:
        return 1.0;
    case CSS_KEYWORD_START:
    case CSS_KEYWORD_END:
        return fp_start_is_cross_start(a) == (align.value == CSS_KEYWORD_START) ? 0.0 : 1.0;
    case CSS_KEYWORD_CENTER:
        return 0.5;
    /* css-align-3 §4.1: "the edge of the alignment container corresponding to the alignment subject's start
       side in the appropriate axis", the item's own block-start (`row`) or inline-start (`column`) side, which
       its own writing mode and direction map. */
    case CSS_KEYWORD_SELF_START:
    case CSS_KEYWORD_SELF_END: {
        const char *self_start;

        if (!css_computed_keyword_is(item, "writing-mode", CSS_KEYWORD_HORIZONTAL_TB))
            DFAILF("%s: `align-self: %s` on an item whose writing mode is not its container's names the item's "
                   "own start side in the cross axis; build that side's mapping before placing it",
                   box_subject(item, nbuf, sizeof nbuf), css_keyword_name(align.value));
        self_start = css_logical_partner_of(item, a.main_vertical ? "margin-inline-start" : "margin-block-start");
        return (strcmp(self_start, a.cross_start) == 0) == (align.value == CSS_KEYWORD_SELF_START) ? 0.0 : 1.0;
    }
    default:
        DFAILF("%s: `%s` is no value css-align-3 §6.2's `align-self` or css-align-3 §7.2's `align-items` resolves to",
               box_subject(item, nbuf, sizeof nbuf), css_keyword_name(align.value));
        return 0.0;
    }
}

/* §9.6 steps 13 and 14 for `item` on the one line, whose cross size is `line`: the distance from the line's
   cross-start edge to the item's border box. `m` and `n` are the container's §9.3 members. */
static CssPx fp_cross_offset(lxb_dom_element_t *container, const FlexLineMember *m, size_t n,
                             lxb_dom_element_t *item, FpAxes a, CssPx line)
{
    CssPx mt, mb, outer, diff;
    CssAlign align;
    double share;

    if (fp_cross_margins(item, a, line, &mt, &mb)) return mt;
    outer = css_px_add(item_edges_border_box(item, !a.main_vertical), css_px_add(mt, mb));
    diff = css_px_sub(line, outer);
    /* Step 14, over css-align-3 §6.2's `align-self`: the margin box is what is aligned. css-align-3 §9.3 places
       a baseline-aligned item by its baseline-sharing group, fallback alignment included, so the share and the
       `safe` test below do not apply to it. */
    align = flex_cross_size_resolved_align(container, item);
    if (align.value == CSS_KEYWORD_BASELINE)
        return css_px_add(flex_baseline_margin_offset(container, m, n, item, line), mt);
    share = fp_cross_share(item, align, a);
    /* css-align-3 §4.4's `safe`: an overflowing subject is aligned "as if the alignment mode were flow-start",
       the cross-start side here. */
    if (align.overflow == CSS_KEYWORD_SAFE && diff.px < 0.0) share = 0.0;
    return css_px_add(css_px_scale(diff, share), mt);
}

/* The container's axes, refusing by name the placements not built. */
static FpAxes fp_axes(lxb_dom_element_t *container)
{
    FpAxes a;
    char nbuf[160];

    if (!css_computed_keyword_is(container, "writing-mode", CSS_KEYWORD_HORIZONTAL_TB))
        DFAILF("%s: css-flexbox-1 §9.5 and §9.6 are built in `horizontal-tb`. Build the item axes of a vertical "
               "writing mode", box_subject(container, nbuf, sizeof nbuf));
    a.main_vertical = flex_container_axis_is_vertical(container, FLEX_AXIS_MAIN);
    a.main_start = flex_container_start_margin(container, FLEX_AXIS_MAIN);
    a.cross_start = flex_container_start_margin(container, FLEX_AXIS_CROSS);
    a.start = fp_start_side(container, a.main_vertical);
    return a;
}

/* The checks every entry about one item makes, and the container's axes. */
static FpAxes fp_require_built(lxb_dom_element_t *container, lxb_dom_element_t *item)
{
    char nbuf[160];

    DCHECK(container != NULL && item != NULL, "a flex item's position was asked with no container or no item");
    DCHECKF(box_tree_parent(box_tree_child_of_node(lxb_dom_interface_node(item))) == container &&
                flex_item_display_is_flex_container(css_computed_display(container)),
            "%s: a flex item's position was asked against an element that is not its flex container",
            box_subject(item, nbuf, sizeof nbuf));
    return fp_axes(container);
}

double flex_position_static_share(lxb_dom_element_t *container, lxb_dom_element_t *child, bool vertical)
{
    FpAxes a = fp_require_built(container, child);
    bool main = vertical == a.main_vertical;
    CssAlign align;
    double share;

    if (main) {
        align = css_computed_align(container, "justify-content");
        /* css-align-3 §5.1.3's `normal` "behaves as stretch", which "behaves as flow-start" in a flex container,
           as does §4.3's `space-between` fallback; `space-around` and `space-evenly` fall back to `center`. */
        switch (align.value) {
        case CSS_KEYWORD_NORMAL:
        case CSS_KEYWORD_STRETCH:
        case CSS_KEYWORD_SPACE_BETWEEN:
            share = 0.0;
            break;
        case CSS_KEYWORD_SPACE_AROUND:
        case CSS_KEYWORD_SPACE_EVENLY:
            share = 0.5;
            break;
        default:
            share = fp_main_share(container, align.value, a);
            break;
        }
        return flex_margin_is_low(a.main_start) ? share : 1.0 - share;
    }
    /* A sole item shares no baseline. css-align-3 §4.2 gives first baseline the fallback "safe self-start (for
       self-alignment)" and last baseline "safe self-end"; Chrome for Testing 155.0.8059.84 aligns the static
       position at the container's `start` and `end` instead (an `ltr` child of an `rtl` column container sits at
       its right and left content edges, and a child of a `row wrap-reverse` one at its top and bottom, as WPT
       css/css-flexbox/abspos/flex-abspos-staticpos-align-self-rtl-004.html and -002.html assert), so this
       follows Chrome. */
    align = flex_cross_size_resolved_align(container, child);
    if (align.value == CSS_KEYWORD_BASELINE)
        align.value = align.baseline == CSS_KEYWORD_LAST ? CSS_KEYWORD_END : CSS_KEYWORD_START;
    share = fp_cross_share(child, align, a);
    return flex_margin_is_low(a.cross_start) ? share : 1.0 - share;
}

/* §9.6 step 15 for every line of `container`: each line's cross size, to a calloc'd `*cross` the caller frees,
   and the distance from the container's cross-start content edge to its cross-start edge, to a calloc'd `*at`
   the caller frees; returns the line count. A multi-line container's lines are placed over css-align-3 §5.1's
   `align-content` (§5.1.3: the flex lines are the alignment subjects in the container's content box, and
   `normal` "behaves as stretch", which §9.4's step 9 has already applied). A distribution with nothing to
   distribute takes css-align-3 §4.3's default fallback ("safe flow-start" for space-between, "safe center" for
   the other two). §4.4's `safe` aligns an overflowing subject "as if the alignment mode were flow-start", the
   cross-start side; Chrome for Testing 155.0.8059.84 aligns it at the container's `start` side, and applies
   space-between's fallback unsafe (fixture/wrapreverse.h's `wrap-reverse` rows tell the sides apart), so this
   follows Chrome. A single-line container's one line is its inner cross size (§6 "Flex Lines"). */
static size_t fp_lines_place(lxb_dom_element_t *container, FpAxes a, CssPx **cross, CssPx **at)
{
    CssPx *sizes = NULL, inner = used_value_content_px(container, !a.main_vertical), free_space, gap = css_px(0.0);
    CssPx lead = css_px(0.0), pos, at_start, at_end, line_gap;
    size_t lines, i;
    CssAlign ac;
    bool overflowing;
    char nbuf[160];

    if (!flex_container_is_multi_line(container)) {
        *cross = lexbor_calloc(1, sizeof **cross);
        *at = lexbor_calloc(1, sizeof **at);
        CHECK(*cross != NULL && *at != NULL, "out of memory holding a flex container's line");
        (*cross)[0] = inner;
        (*at)[0] = css_px(0.0);
        return 1;
    }
    lines = flex_cross_size_lines(container, &sizes);
    /* The gap between adjacent lines (CSS Gaps 1 §2.1) is not free space, and `align-content`'s distributed space
       is added to it (Blink's FlexLayoutAlgorithm). */
    line_gap = flex_container_gap(container, FLEX_AXIS_CROSS, &inner);
    free_space = lines > 1 ? css_px_sub(inner, css_px_scale(line_gap, (double)(lines - 1))) : inner;
    for (i = 0; i < lines; i++) free_space = css_px_sub(free_space, sizes[i]);
    ac = css_computed_align(container, "align-content");
    /* The lead that puts the lines flush with the container's start or end side, measured from cross-start. */
    at_start = fp_start_is_cross_start(a) ? css_px(0.0) : free_space;
    at_end = fp_start_is_cross_start(a) ? free_space : css_px(0.0);
    overflowing = ac.overflow == CSS_KEYWORD_SAFE && free_space.px < 0.0;
    switch (ac.value) {
    case CSS_KEYWORD_NORMAL:
    case CSS_KEYWORD_STRETCH:
    case CSS_KEYWORD_FLEX_START:
        if (overflowing) lead = at_start;
        break;
    case CSS_KEYWORD_START:
        lead = at_start;
        break;
    case CSS_KEYWORD_FLEX_END:
        lead = overflowing ? at_start : free_space;
        break;
    case CSS_KEYWORD_END:
        lead = overflowing ? at_start : at_end;
        break;
    case CSS_KEYWORD_CENTER:
        lead = overflowing ? at_start : css_px_scale(free_space, 0.5);
        break;
    case CSS_KEYWORD_SPACE_BETWEEN:
        if (free_space.px > 0.0 && lines > 1) gap = css_px_scale(free_space, 1.0 / (double)(lines - 1));
        break;
    case CSS_KEYWORD_SPACE_AROUND:
        if (free_space.px > 0.0) {
            gap = css_px_scale(free_space, 1.0 / (double)lines);
            lead = css_px_scale(gap, 0.5);
        } else {
            lead = at_start;
        }
        break;
    case CSS_KEYWORD_SPACE_EVENLY:
        if (free_space.px > 0.0) {
            gap = css_px_scale(free_space, 1.0 / (double)(lines + 1));
            lead = gap;
        } else {
            lead = at_start;
        }
        break;
    default:
        DFAILF("%s: `align-content: %s` is no value css-align-3 §5.1 places flex lines by",
               box_subject(container, nbuf, sizeof nbuf), css_keyword_name(ac.value));
        break;
    }
    *at = lexbor_calloc(lines ? lines : 1, sizeof **at);
    CHECK(*at != NULL, "out of memory holding a flex container's line positions");
    pos = lead;
    for (i = 0; i < lines; i++) {
        (*at)[i] = pos;
        pos = css_px_add(pos, css_px_add(sizes[i], css_px_add(gap, line_gap)));
    }
    *cross = sizes;
    return lines;
}

/* §9.6 step 15 for `item`'s line (fp_lines_place): its cross size, and with `*start` where it starts. `m` and `n`
   are the container's §9.3 members. */
static CssPx fp_line_place(lxb_dom_element_t *container, const FlexLineMember *m, size_t n,
                           const lxb_dom_node_t *item, FpAxes a, CssPx *start)
{
    CssPx *cross = NULL, *at = NULL, out;
    size_t line = fp_line_index(m, n, item), lines = fp_lines_place(container, a, &cross, &at);

    DCHECK(line < lines, "an item's §9.3 line is past the lines §9.4 measured over the same walk");
    *start = at[line];
    out = cross[line];
    free(cross);
    free(at);
    return out;
}

/* The physical coordinate, from the container's low (left or top) content edge, of a box `offset` from the
   start edge on `start`'s axis whose extent there is `extent`, in a content box `size` long. */
static CssPx fp_physical(const char *start, CssPx offset, CssPx extent, CssPx size)
{
    return flex_margin_is_low(start) ? offset : css_px_sub(css_px_sub(size, offset), extent);
}

CssPx flex_position_item_margin(lxb_dom_element_t *container, lxb_dom_element_t *item, const char *name)
{
    FpAxes a = fp_require_built(container, item);
    CssPx border = css_px(0.0), ms = css_px(0.0), me = css_px(0.0), mt, mb, start, out;
    FlexLineMember *m = NULL;
    size_t n;

    DCHECK(name != NULL, "a flex item's used margin was asked for with no property name");
    /* The one drive: a used margin is a synchronous used value (`used_value_px`), and its asks
       (`uv_operands_ask`'s width and cross-line arms) leave the lines memoized for a reader under a resting job. */
    n = flex_line_members(container, &m);
    if (strcmp(name, a.main_start) == 0 || strcmp(name, flex_margin_opposite(a.main_start)) == 0) {
        (void)fp_main_offset(container, m, n, lxb_dom_interface_node(item), a, &border, &ms, &me);
        out = strcmp(name, a.main_start) == 0 ? ms : me;
    } else {
        DCHECKF(strcmp(name, a.cross_start) == 0 || strcmp(name, flex_margin_opposite(a.cross_start)) == 0,
                "`%s`: a flex item's used margin was asked for a property that is not a margin", name);
        (void)fp_cross_margins(item, a, fp_line_place(container, m, n, lxb_dom_interface_node(item), a, &start),
                               &mt, &mb);
        out = strcmp(name, a.cross_start) == 0 ? mt : mb;
    }
    free(m);
    return out;
}

/* What LAYOUT_Q_FLEX_PLACE answers, in the job's answer storage: each §9.3 member in order, and for an element
   item its border box's physical offset from the container's content box (an anonymous item's is
   flex_position_anonymous_box's, so it is left zero). */
struct FlexPlaceAnswer {
    size_t                 n;
    const lxb_dom_node_t **first;
    CssPx                 *x, *y;
};

/* §9.5 and §9.6 for every member of `container`, whose operands are answered: each line's main-axis placement
   once (fp_line_main), and each line's cross size and position once (fp_lines_place), so the placement of a
   container is linear in its members. */
static const struct FlexPlaceAnswer *fp_place_all(lxb_dom_element_t *container)
{
    struct FlexPlaceAnswer *ans;
    FlexLineMember *m = NULL;
    FpMainPlace *p;
    CssPx *cross = NULL, *at = NULL, main_box, cross_box;
    size_t n = 0, lines, s, e, i;
    FpAxes a = fp_axes(container);
    bool served = flex_line_members_ask(container, &m, &n);

    DCHECK(served, "a flex placement body read its container's members unasked; its operand pass asks them");
    lines = fp_lines_place(container, a, &cross, &at);
    main_box = used_value_content_px(container, a.main_vertical);
    cross_box = used_value_content_px(container, !a.main_vertical);
    ans = layout_job_answer_storage(sizeof *ans + n * (sizeof *ans->first + 2 * sizeof *ans->x));
    ans->n = n;
    ans->first = (const lxb_dom_node_t **)(ans + 1);
    ans->x = (CssPx *)(ans->first + n);
    ans->y = ans->x + n;
    p = n == 0 ? NULL : lexbor_calloc(n, sizeof *p);
    CHECK(n == 0 || p != NULL, "out of memory holding a flex container's placements");
    for (s = 0; s < n; s = e) {
        for (e = s; e < n && m[e].line == m[s].line; e++) {}
        DCHECK(m[s].line < lines, "a member's §9.3 line is past the lines §9.4 measured over the same walk");
        fp_line_main(container, m + s, e - s, a, p + s);
        for (i = s; i < e; i++) {
            lxb_dom_element_t *item;
            CssPx main, c;

            ans->first[i] = m[i].first;
            ans->x[i] = ans->y[i] = css_px(0.0);
            if (m[i].anonymous) continue;
            item = lxb_dom_interface_element(m[i].first);
            main = fp_physical(a.main_start, p[i].at, p[i].border, main_box);
            c = fp_physical(a.cross_start,
                            css_px_add(at[m[i].line], fp_cross_offset(container, m, n, item, a, cross[m[i].line])),
                            item_edges_border_box(item, !a.main_vertical), cross_box);
            ans->x[i] = a.main_vertical ? c : main;
            ans->y[i] = a.main_vertical ? main : c;
        }
    }
    free(p);
    free(cross);
    free(at);
    free(m);
    return ans;
}

void flex_position_item_offset(lxb_dom_element_t *container, lxb_dom_element_t *item, CssPx *x, CssPx *y)
{
    LayoutAnswer a;
    size_t i;
    bool served;
    char nbuf[160];

    DCHECK(x != NULL && y != NULL, "a flex item's position was asked with nowhere to put it");
    (void)fp_require_built(container, item);
    served = layout_job_ask(layout_question(LAYOUT_Q_FLEX_PLACE, container, NULL, 1), &a);
    DCHECK(served, "a flex item's offset was read with its container's placement unasked; every reader asks "
                   "flex_position_operands_ask first");
    for (i = 0; i < a.flex_place->n; i++)
        if (a.flex_place->first[i] == lxb_dom_interface_node(item)) {
            *x = a.flex_place->x[i];
            *y = a.flex_place->y[i];
            return;
        }
    DFAILF("%s: §9.3's step 5 collected no flex item this element names in its container",
           box_subject(item, nbuf, sizeof nbuf));
}

/* The operand pass the question below answers: every member, asked in order, stopping at the first deferred. */
static bool fp_operands_ask(lxb_dom_element_t *container)
{
    FlexLineMember *m = NULL;
    size_t n, i;
    bool done = true;
    CssPx px;

    if (!used_value_content_ask(container, false, &px) || !used_value_content_ask(container, true, &px) ||
        !flex_line_members_ask(container, &m, &n))
        return false;
    /* Every member, not only the asked item's line: a multi-line container's lines are placed over every
       line's cross size (§9.6 step 15), and a stretched item's line is read before its own size. Operands only:
       one member's used size can read another's, so no size is computed until all are answered. */
    for (i = 0; done && i < n; i++) {
        lxb_dom_element_t *el;

        if (m[i].anonymous) {
            done = flex_cross_size_anonymous_lines_ask(container, &m[i]);
            continue;
        }
        el = lxb_dom_interface_element(m[i].first);
        done = used_value_offset_operands_ask(el, false) && used_value_offset_operands_ask(el, true) &&
               item_edges_wrapper_extent_ask(el);
        if (done) done = flex_baseline_member_ask(container, &m[i]);
    }
    free(m);
    return done;
}

void flex_position_question_run(LayoutQuestion q, size_t at)
{
    LayoutAnswer a;
    ThreadWorkSpan tw;

    DCHECKF(q.kind == LAYOUT_Q_FLEX_PLACE && q.element != NULL && q.code == 1,
            "a flex placement body was handed a question of kind %d with parameter %u", (int)q.kind, q.code);
    thread_work_begin(&tw);
    if (!fp_operands_ask(q.element)) {
        thread_work_end(&tw, THREAD_WORK_LAYOUT_BOX, 0);
        layout_job_suspend(at);
        return;
    }
    a.flex_place = fp_place_all(q.element);
    thread_work_end(&tw, THREAD_WORK_LAYOUT_BOX, 1);
    layout_job_answer(at, &a);
}

bool flex_position_operands_ask(lxb_dom_element_t *container)
{
    LayoutQuestion q;
    LayoutAnswer a;

    DCHECK(container != NULL, "a flex container's placement operands were asked with no container");
    q = layout_question(LAYOUT_Q_FLEX_PLACE, container, NULL, 1);
    LAYOUT_QUESTION_REPEAT_CHECK(q,
        "A flex container's placement operands asked for themselves: an item's used size or baseline read an "
        "item's placement in the same container. Fix it at the rule that re-enters, never by a limit.");
    if (!layout_job_ask(q, &a)) return false;
    DCHECK(a.flex_place != NULL, "a flex placement question was memoized with no placement");
    return true;
}

/* css-align-3 §6.2's share of the free cross space before an item resolving to `align`: 0 at the line's
   cross-start, 1 at its cross-end. The values an anonymous item can take, since its own `align-self` is the
   initial `auto` (css-flexbox-1 §4: "align-items sets the default alignment for all of the flex container's
   items, including anonymous flex items"); `self-start`, `self-end` and `baseline` are refused by name. */
static double fp_anonymous_cross_share(lxb_dom_element_t *container, CssAlign align, FpAxes a)
{
    char nbuf[160];

    switch (align.value) {
    case CSS_KEYWORD_NORMAL:
    case CSS_KEYWORD_STRETCH:
    case CSS_KEYWORD_FLEX_START:
        return 0.0;
    case CSS_KEYWORD_FLEX_END:
        return 1.0;
    case CSS_KEYWORD_START:
    case CSS_KEYWORD_END:
        return fp_start_is_cross_start(a) == (align.value == CSS_KEYWORD_START) ? 0.0 : 1.0;
    case CSS_KEYWORD_CENTER:
        return 0.5;
    default:
        DFAILF("%s: `align-items: %s` places an anonymous flex item by its own start side or its baseline; build "
               "css-align-3 §4.1's self-alignment and §9.3's baseline sharing group for an item with no element",
               box_subject(container, nbuf, sizeof nbuf), css_keyword_name(align.value));
        return 0.0;
    }
}

void flex_position_anonymous_box(lxb_dom_element_t *container, const lxb_dom_node_t *first,
                                 CssPx *x, CssPx *y, CssPx *w, CssPx *h)
{
    FlexLineMember *m = NULL, *me = NULL;
    FpAxes a;
    CssPx border = css_px(0.0), ms = css_px(0.0), mend = css_px(0.0), main, line, start, cross, fb, lb, diff;
    CssAlign align;
    size_t n = 0, i;
    double share;
    bool served;
    char nbuf[160];

    DCHECK(x != NULL && y != NULL && w != NULL && h != NULL,
           "an anonymous flex item's box was asked with nowhere to put it");
    DCHECKF(container != NULL && first != NULL && first->type == LXB_DOM_NODE_TYPE_TEXT &&
                flex_item_display_is_flex_container(css_computed_display(container)),
            "%s: an anonymous flex item's box was asked of a node that is not a text node of a flex container",
            box_subject_node((lxb_dom_node_t *)first, nbuf, sizeof nbuf));
    if (!css_computed_keyword_is(container, "writing-mode", CSS_KEYWORD_HORIZONTAL_TB) ||
        flex_container_axis_is_vertical(container, FLEX_AXIS_MAIN))
        DFAILF("%s: an anonymous flex item is placed for `row` and `row-reverse` in `horizontal-tb`, the axis "
               "core/layout/flex_line.c's main size for it is built for. Build the column main size (its line "
               "boxes' height at the container's inner width)", box_subject(container, nbuf, sizeof nbuf));
    a.main_vertical = false;
    a.main_start = flex_container_start_margin(container, FLEX_AXIS_MAIN);
    a.cross_start = flex_container_start_margin(container, FLEX_AXIS_CROSS);
    a.start = fp_start_side(container, false);
    served = flex_line_members_ask(container, &m, &n);
    DCHECK(served, "an anonymous flex item's box was read with its container's members unasked; every reader asks "
                   "flex_position_operands_ask first");
    for (i = 0; i < n; i++)
        if (m[i].first == first) me = &m[i];
    DCHECKF(me != NULL && me->anonymous,
            "%s: no anonymous flex item of this container starts at this node. A child text sequence is one item "
            "and only its first text node names it, so a later node of the sequence is not a name for the item",
            box_subject_node((lxb_dom_node_t *)first, nbuf, sizeof nbuf));
    main = fp_main_offset(container, m, n, first, a, &border, &ms, &mend);
    *w = border;
    *x = fp_physical(a.main_start, main, border, used_value_content_px(container, false));
    /* §9.4 step 11: "If a flex item has align-self: stretch, its computed cross size property is auto, and
       neither of its cross-axis margins are auto, the used outer cross size is the used cross size of its flex
       line"; an anonymous item's cross size and margins are their initial `auto` and 0. Otherwise its cross
       size is step 7's hypothetical one, its line boxes' height at its used main size. */
    line = fp_line_place(container, m, n, first, a, &start);
    align = flex_cross_size_resolved_align(container, NULL);
    if (align.value == CSS_KEYWORD_STRETCH || align.value == CSS_KEYWORD_NORMAL) {
        cross = line;
        share = 0.0;
    } else {
        cross = flex_cross_size_anonymous_lines(container, me, &fb, &lb);
        share = fp_anonymous_cross_share(container, align, a);
    }
    diff = css_px_sub(line, cross);
    /* css-align-3 §4.4's `safe`: an overflowing subject is aligned "as if the alignment mode were flow-start",
       the cross-start side here. */
    if (align.overflow == CSS_KEYWORD_SAFE && diff.px < 0.0) share = 0.0;
    *h = cross;
    *y = fp_physical(a.cross_start, css_px_add(start, css_px_scale(diff, share)), cross,
                     used_value_content_px(container, true));
    free(m);
}
