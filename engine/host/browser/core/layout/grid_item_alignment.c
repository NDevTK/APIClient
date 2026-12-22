/* A grid item's self-alignment in its grid area. See grid_item_alignment.h. */
#include <string.h>

#include "check.h"
#include "core/css/css_align.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_keyword.h"
#include "core/layout/box_subject.h"
#include "core/layout/grid_item_alignment.h"
#include "core/layout/item_edges.h"
#include "core/layout/used_value.h"

/* css-align-3 §6.1's `auto`: "It behaves as the computed justify-items value of the parent box (minus any
   legacy keywords) otherwise", and `align-self`'s twin over `align-items`; a bare `legacy` is `normal`. An anonymous item (`item` NULL) has the initial
   `auto`. */
static CssAlign gia_self(lxb_dom_element_t *container, lxb_dom_element_t *item, bool vertical)
{
    CssAlign a;

    if (item != NULL) {
        a = css_computed_align(item, vertical ? "align-self" : "justify-self");
        if (a.value != CSS_KEYWORD_AUTO) return a;
    }
    a = css_computed_align(container, vertical ? "align-items" : "justify-items");
    if (a.value == CSS_KEYWORD_LEGACY && !a.legacy) a.value = CSS_KEYWORD_NORMAL;
    return a;
}

/* The share of the free space before `item`'s margin box on the axis for its resolved self-alignment `a` in a
   container whose inline direction is `ltr` (always on the block axis): 0 at the left or top edge, 1 at the
   right or bottom one. `a` is not `baseline`, which css-align-3 §9.3 places. */
static double gia_share(lxb_dom_element_t *container, lxb_dom_element_t *item, CssAlign a, bool vertical, bool ltr)
{
    double share = 0.0;
    char buf[160];

    if (!css_computed_keyword_is(container, "writing-mode", CSS_KEYWORD_HORIZONTAL_TB))
        DFAILF("%s is a grid item of a container whose `writing-mode` is not `horizontal-tb`; css-grid-1 §10.3 "
               "and css-grid-1 §10.4 align in that mode's flow-relative axes. BUILD the vertical-mode grid",
               box_subject(item, buf, sizeof buf));
    switch (a.value) {
    /* css-align-3 §6.1.5 "Grid Items": `normal` "Sizes as either stretch (typical non-replaced elements) or
       start (typical replaced elements) ... The resulting box is then start-aligned"; §6.1's `stretch` "falls
       back to flow-start generally"; css-align-3 §4.1's `flex-start` is "A legacy value alias for
       flow-start", which outside a flex or grid lanes container "behaves as start". A stretched box has no
       free space, so the share it takes moves nothing. */
    case CSS_KEYWORD_NORMAL:
    case CSS_KEYWORD_STRETCH:
    case CSS_KEYWORD_FLEX_START:
    case CSS_KEYWORD_START:
        share = ltr ? 0.0 : 1.0;
        break;
    case CSS_KEYWORD_END:
    case CSS_KEYWORD_FLEX_END:
        share = ltr ? 1.0 : 0.0;
        break;
    case CSS_KEYWORD_CENTER:
        share = 0.5;
        break;
    /* css-align-3 §4.1: the "line-left or physical left edge", the physical one in a horizontal-tb container. */
    case CSS_KEYWORD_LEFT:
    case CSS_KEYWORD_RIGHT:
        DCHECKF(!vertical, "`align-self: %s` is outside css-align-3 §6.2's grammar", css_keyword_name(a.value));
        share = a.value == CSS_KEYWORD_LEFT ? 0.0 : 1.0;
        break;
    case CSS_KEYWORD_SELF_START:
    case CSS_KEYWORD_SELF_END:
        if (!css_computed_keyword_is(item, "writing-mode", CSS_KEYWORD_HORIZONTAL_TB) ||
            (!vertical && css_computed_keyword_is(item, "direction", CSS_KEYWORD_LTR) != ltr))
            DFAILF("%s: `%s` on a grid item whose writing mode or direction is not its container's names the "
                   "item's own start side; BUILD that side's mapping before placing it",
                   box_subject(item, buf, sizeof buf), css_keyword_name(a.value));
        share = (a.value == CSS_KEYWORD_SELF_START) == ltr ? 0.0 : 1.0;
        break;
    default:
        DFAILF("%s: `%s` is no positional value css-align-3 §6.1's `justify-self` or §6.2's `align-self` "
               "resolves to (a baseline one is placed by its caller)",
               box_subject(item, buf, sizeof buf), css_keyword_name(a.value));
        break;
    }
    return share;
}

/* The offset of a margin box of extent `extent` in an area of extent `area`, by the share `share` its alignment `a` gives
   it. css-align-3 §4.4's `safe`: an overflowing subject is aligned "as if the alignment mode were flow-start", which is
   `start` here. */
static CssPx gia_offset(CssAlign a, double share, bool ltr, CssPx area, CssPx extent)
{
    CssPx free_space = css_px_sub(area, extent);

    if (a.overflow == CSS_KEYWORD_SAFE && free_space.px < 0.0) share = ltr ? 0.0 : 1.0;
    return css_px_scale(free_space, share);
}

bool grid_anonymous_item_stretches(lxb_dom_element_t *container, bool vertical)
{
    CssKeyword k = gia_self(container, NULL, vertical).value;

    return k == CSS_KEYWORD_NORMAL || k == CSS_KEYWORD_STRETCH;
}

CssPx grid_anonymous_item_alignment_offset(lxb_dom_element_t *container, CssPx area, CssPx extent, bool vertical)
{
    CssAlign a = gia_self(container, NULL, vertical);
    bool ltr = vertical || css_computed_keyword_is(container, "direction", CSS_KEYWORD_LTR);
    char buf[160];

    if (a.value == CSS_KEYWORD_BASELINE)
        DFAILF("%s has an anonymous grid item in baseline self-alignment, which css-grid-1 §10.3 and §10.4 hand to "
               "css-align-3 §9.3's baseline-sharing groups. BUILD them over the grid's rows and columns",
               box_subject(container, buf, sizeof buf));
    /* It inherits its container's writing mode and direction, so its own start side is the container's. */
    return gia_offset(a, gia_share(container, container, a, vertical, ltr), ltr, area, extent);
}

/* Named residual: css-align-3 §4.4.1.3 "All Other Alignment"'s second rule — an overflowing subject that would
   extend into its nearest scroll container's unscrollable region has that overflow biased to the other side —
   is not covered; the default overflow alignment is taken as unsafe, as core/layout/flex_position.c takes it.
   The next diff builds the bias over the scroll container's scrollable overflow area for both. Its absence
   shows as a centred item wider than its area reaching past a scroll container's start edge where a browser
   keeps it scrollable. */
bool grid_item_self_alignment_offset_ask(lxb_dom_element_t *container, lxb_dom_element_t *item, CssPx area,
                                         bool vertical, CssPx *out)
{
    CssAlign a = gia_self(container, item, vertical);
    CssPx margin_box;
    bool ltr = vertical || css_computed_keyword_is(container, "direction", CSS_KEYWORD_LTR);
    double share;
    char buf[160];

    if (a.value == CSS_KEYWORD_BASELINE)
        DFAILF("%s is a grid item in baseline self-alignment, which css-grid-1 §10.3 and §10.4 hand to "
               "css-align-3 §9.3's baseline-sharing groups. BUILD them over the grid's rows and columns",
               box_subject(item, buf, sizeof buf));
    share = gia_share(container, item, a, vertical, ltr);
    /* A subject at the area's start sits there whatever its size, so it is not laid out to find out. */
    if (share == 0.0) {
        *out = css_px(0.0);
        return true;
    }
    if (!used_value_margin_edge_ask(item, vertical, &margin_box) || !item_edges_wrapper_extent_ask(item)) return false;
    /* A table item's wrapper holds its captions outside the table box (core/layout/item_edges.h). */
    margin_box = css_px_add(margin_box, item_edges_wrapper_extent(item, vertical));
    *out = gia_offset(a, share, ltr, area, margin_box);
    return true;
}

double grid_item_static_share(lxb_dom_element_t *container, lxb_dom_element_t *child, bool vertical)
{
    CssAlign a = gia_self(container, child, vertical);
    bool ltr = vertical || css_computed_keyword_is(container, "direction", CSS_KEYWORD_LTR);

    /* The sole item of a grid area shares no baseline. css-align-3 §4.2 gives first baseline the fallback "safe
       self-start (for self-alignment)" and last baseline "safe self-end"; Chrome for Testing 155.0.8059.84
       aligns the static position at the container's `start` and `end` instead (an `ltr` child of an `rtl` grid
       sits at its right and left content edges), so this follows Chrome. */
    if (a.value == CSS_KEYWORD_BASELINE)
        a.value = a.baseline == CSS_KEYWORD_LAST ? CSS_KEYWORD_END : CSS_KEYWORD_START;
    return gia_share(container, child, a, vertical, ltr);
}
