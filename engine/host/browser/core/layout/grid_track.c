/* css-grid-1 §11.3 "Track Sizing Algorithm" over a grid container's columns and rows. See grid_track.h. */
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_display.h"
#include "core/layout/aspect_ratio.h"
#include "core/layout/block_flow.h"
#include "core/layout/box_subject.h"
#include "core/layout/box_tree.h"   /* the style ask placement makes of the items before it reads them */
#include "core/layout/flex_item.h"
#include "core/layout/grid_anonymous_item.h"
#include "core/layout/grid_explicit_tracks.h"
#include "core/layout/grid_placement.h"
#include "core/layout/grid_subgrid.h"
#include "core/layout/grid_track.h"
#include "core/layout/item_edges.h"
#include "core/layout/intrinsic_size.h"
#include "core/layout/layout_job.h"
#include "core/layout/replaced_element.h"
#include "core/layout/scroll_container.h"
#include "core/layout/used_value.h"
#include "core/timing/thread_work.h"
#include <lexbor/core/base.h>   /* lexbor_realloc: the allocator the engine gives its refusal edge */

/* `item`'s number among `container`'s grid items, as grid_item_next answers them. */
static size_t gt_item_index(lxb_dom_element_t *container, lxb_dom_element_t *item)
{
    lxb_dom_node_t *c = flex_container_first_child(container), *it;
    size_t k = 0;

    for (; (it = grid_item_next(container, &c)) != NULL; k++)
        if (it == lxb_dom_interface_node(item)) return k;
    DFAIL("a grid item's placement was asked for an element the container's grid items do not include");
    return 0;
}

/* css-grid-1 §11.5's minimum contribution: "if the item's computed preferred size behaves as auto or depends
   on the size of its containing block in the relevant axis, its minimum contribution is the outer size that
   would result from assuming the item's used minimum size as its preferred size; else the item's minimum
   contribution is its min-content contribution". The used minimum of `min-width: auto` is §6.6 "Automatic
   Minimum Size of Grid Items"': 0 for a scroll container, else the content size suggestion (the min-content
   size, "clamped by the maximum size in the affected axis, if it's definite"). The suggestion is asked only
   where §6.6's track conditions hold (`gt_auto_minimum_applies`); elsewhere the automatic minimum is zero.
   `area_max` is non-NULL where the item "spans only grid tracks that have a fixed max track sizing function":
   its content size suggestion is then "further clamped to less than or equal to the stretch fit into the grid
   area's maximum size", `*area_max` being that maximum (the tracks' fixed maxes and the gutters between them).
   Named residual. Not covered: that clamp on a replaced item, whose transferred size suggestion takes it from
   the other dimension's input. Next: used_value_replaced_content_based_minimum stating which suggestion it
   chose. Absence shows as a replaced grid item forcing a column with a fixed max wider than that max. */
static CssPx gt_content_size_suggestion(lxb_dom_element_t *item, const CssPx *area_max)
{
    static const char *const SIZE[2] = { "width", "max-width" };
    ReplacedElement rep = replaced_element_of(item);
    CssPx m, mx;

    /* A replaced item's is its transferred size suggestion, else its content size suggestion (used_value.h). */
    if (rep.replaced) {
        m = used_value_replaced_content_based_minimum(item, &rep, false);
        /* css-grid-2 §6.6: a compressible replaced element's suggestion "is capped by" its preferred and maximum sizes, of
           which "any indefinite percentages ... are resolved against zero". */
        for (int i = 0; i < 2; i++) {
            CssLength size = css_computed_length(item, SIZE[i]);

            if (size.kind != CSS_LENGTH_PERCENTAGE && size.kind != CSS_LENGTH_CALCULATED) continue;
            mx = css_length_resolve_pct(size, css_px(0.0));
            if (css_computed_keyword_is(item, "box-sizing", CSS_KEYWORD_BORDER_BOX))
                mx = css_px_sub(mx, intrinsic_border_padding(item, INTRINSIC_AXIS_HORIZONTAL));
            m = css_px_min(m, css_px_max(mx, css_px(0.0)));
        }
    } else {
        IntrinsicInlineSizes edges = { css_px(0.0), css_px(0.0) };
        bool through;

        /* css-sizing-4 §4.2: an item with a preferred aspect ratio takes a definite height through it, and §4.3's
           minimum keeps it as wide as its min-content size. */
        m = intrinsic_inline_sizes(item).min_content;
        m = css_px_max(aspect_ratio_inline_sizes(item, ASPECT_RATIO_CONTRIBUTION, intrinsic_inline_sizes(item),
                                                 &through).min_content, through ? m : css_px(0.0));
        /* css-sizing-3 §4.2's stretch fit: the area's size less the item's margins, border and padding. */
        if (area_max != NULL)
            m = css_px_min(m, css_px_max(css_px_sub(*area_max, intrinsic_outer_contribution(item, edges).min_content),
                                         css_px(0.0)));
    }
    if (intrinsic_declared_sizing_px(item, INTRINSIC_AXIS_HORIZONTAL, "max-width", CSS_KEYWORD_NONE, &mx))
        m = css_px_min(m, mx);
    return m;
}

/* The inner size `item`'s minimum contribution reads of a declared minimum size, `surround` being its border and padding on
   the axis: a percentage of it is cyclic through the grid area, and css-sizing-3 §5.2.1 "Intrinsic Contributions of
   Percentage-Sized Boxes" resolves one against zero. False where it is `auto`. */
static bool gt_declared_minimum(lxb_dom_element_t *item, bool vertical, CssPx surround, CssPx *out)
{
    const char *name = vertical ? "min-height" : "min-width";
    CssLength m = css_computed_length(item, name);
    CssPx px;

    if (m.kind == CSS_LENGTH_KEYWORD)
        return intrinsic_declared_sizing_px(item, vertical ? INTRINSIC_AXIS_VERTICAL : INTRINSIC_AXIS_HORIZONTAL, name,
                                            CSS_KEYWORD_AUTO, out);
    px = m.kind == CSS_LENGTH_ABSOLUTE ? m.px : css_length_resolve_pct(m, css_px(0.0));
    if (css_computed_keyword_is(item, "box-sizing", CSS_KEYWORD_BORDER_BOX)) px = css_px_sub(px, surround);
    *out = css_px_max(px, css_px(0.0));
    return true;
}

/* css-sizing-3 §3.2's `min-content` and `max-content` are sizes of the box alone, so an item declaring one does
   not depend on its containing block and contributes its min-content contribution; `fit-content` clamps by the
   stretch fit into the containing block, so it does, and takes the used-minimum arm with `auto` and a
   percentage. */
static CssPx gt_minimum_contribution(lxb_dom_element_t *item, IntrinsicInlineSizes contributions,
                                     bool content_based, const CssPx *area_max)
{
    CssLength w = css_computed_length(item, "width");
    IntrinsicInlineSizes used;
    CssPx m;
    char buf[160];

    if (w.kind == CSS_LENGTH_ABSOLUTE) return contributions.min_content;
    if (w.kind == CSS_LENGTH_KEYWORD &&
        (w.keyword == CSS_KEYWORD_MIN_CONTENT || w.keyword == CSS_KEYWORD_MAX_CONTENT))
        return contributions.min_content;
    if (w.kind == CSS_LENGTH_KEYWORD && w.keyword != CSS_KEYWORD_AUTO && w.keyword != CSS_KEYWORD_FIT_CONTENT)
        DFAILF("%s has a `width` keyword outside css-sizing-3 §3.2's `auto` and intrinsic three, whose css-grid-1 "
               "§11.5 minimum contribution is not built. BUILD the keyword's preferred size first",
               box_subject(item, buf, sizeof buf));
    if (!gt_declared_minimum(item, false, intrinsic_border_padding(item, INTRINSIC_AXIS_HORIZONTAL), &m))
        m = scroll_container_is(item) || !content_based ? css_px(0.0) : gt_content_size_suggestion(item, area_max);
    used.min_content = m;
    used.max_content = m;
    return intrinsic_outer_contribution(item, used).min_content;
}

/* The row's twin of `gt_minimum_contribution`, for an item whose height behaves as auto, whose margins sum to `margins` and
   whose content makes its border box `outer` tall. */
static CssPx gt_row_minimum(lxb_dom_element_t *item, CssPx outer, CssPx margins, bool content_based, const CssPx *area_max)
{
    CssPx surround = item_edges_border_padding(item, true), m;

    if (gt_declared_minimum(item, true, surround, &m)) outer = css_px_add(m, surround);
    else if (scroll_container_is(item) || !content_based) outer = surround;
    else if (area_max != NULL) outer = css_px_min(outer, css_px_max(css_px_sub(*area_max, margins), surround));
    return css_px_add(outer, margins);
}

/* One item's contributions to its row (§11.5): `*minimum`, and `*content` for its min-content and max-content ones, which are
   one size. The item is a block container whose min-content and max-content block sizes are both its automatic block size
   (css-sizing-3 §5.1 "Intrinsic Sizes"), measured at its used column width. A percentage among the item's block-axis sizes
   is cyclic here, and css-sizing-3 §5.2.1 "Intrinsic Contributions of Percentage-Sized Boxes" treats a preferred or
   maximum one as its initial value, as used_value.c does in the row context this runs in, which gives the item's grid area
   no block size, and resolves a minimum one against zero (`gt_declared_minimum`). False is "not yet". */
static bool gt_row_contribution_ask(lxb_dom_element_t *item, bool content_based, const CssPx *area_max, GridContribution *out)
{
    static const char *const SIZES[] = { "height", "min-height", "max-height" };
    ReplacedElement rep;
    CssPx content, unused, outer, margins;
    char buf[160];
    size_t i;

    for (i = 0; i < sizeof SIZES / sizeof SIZES[0]; i++) {
        CssLength l = css_computed_length(item, SIZES[i]);

        if (l.kind == CSS_LENGTH_KEYWORD && l.keyword != CSS_KEYWORD_AUTO && l.keyword != CSS_KEYWORD_NONE)
            DFAILF("%s is a grid item with an intrinsic `%s` keyword, whose row contribution is not built. BUILD "
                   "css-sizing-3 §3.2's keyword in the row sizing",
                   box_subject(item, buf, sizeof buf), SIZES[i]);
    }
    /* A replaced item with a declared block size contributes that size like any box; an `auto` one
       contributes css-sizing-3 §5.1's block size of a replaced element, CSS 2.1 §10.6.2's height at its used
       column width. */
    rep = replaced_element_of(item);
    if (rep.replaced && used_value_height_behaves_as_auto(item)) {
        if (!used_value_replaced_auto_height_ask(item, &rep)) return false;
        content = used_value_replaced_row_height_px(item, &rep);
    } else {
        /* The one ask that can stop: the item's own content-based block size, held once answered. */
        if (used_value_height_behaves_as_auto(item) && !block_flow_auto_height_ask(item, &unused)) return false;
        content = used_value_block_level_content_px(item, true);
    }
    /* A table item's wrapper holds its captions outside the table box (core/layout/item_edges.h). */
    if (!item_edges_ask(item)) return false;
    outer = css_px_add(used_value_border_edge_from_content_px(item, content, true), item_edges_wrapper_extent(item, true));
    margins = css_px_add(used_value_px(item, "margin-top"), used_value_px(item, "margin-bottom"));
    out->minimum = rep.replaced || !used_value_height_behaves_as_auto(item)
                       ? css_px_add(outer, margins)
                       : gt_row_minimum(item, outer, margins, content_based, area_max);
    out->min_content = out->max_content = css_px_max(css_px_add(outer, margins), out->minimum);
    return true;
}

/* ---- one axis ------------------------------------------------------------------------------------------- */

/* The track kinds §11 branches on. A min is intrinsic when it is `auto`, `min-content` or `max-content`; a max
   when it is one of those or `fit-content()`, which "auto max track sizing functions are treated the same as
   max-content except where explicitly specified otherwise" makes a max-content max. */
static bool gt_min_intrinsic(const GridTrack *t)
{
    return t->min != CSS_GRID_BREADTH_LENGTH;
}

static bool gt_max_intrinsic(const GridTrack *t)
{
    return t->max != CSS_GRID_BREADTH_LENGTH && t->max != CSS_GRID_BREADTH_FLEX;
}

static bool gt_max_max_content(const GridTrack *t)
{
    return t->max == CSS_GRID_BREADTH_MAX_CONTENT || t->max == CSS_GRID_BREADTH_AUTO ||
           t->max == CSS_GRID_BREADTH_FIT_CONTENT;
}

static bool gt_flexible(const GridTrack *t)
{
    return t->max == CSS_GRID_BREADTH_FLEX;
}

/* A track no item sizes: both sizing functions fixed. */
static bool gt_fixed(const GridTrack *t)
{
    return t->min == CSS_GRID_BREADTH_LENGTH && t->max == CSS_GRID_BREADTH_LENGTH;
}

/* The fixed limit §11.5's limited contributions read: a fixed max, or "the argument to a fit-content() track
   sizing function". False where the max is neither. */
static bool gt_max_limit(const GridTrack *t, CssPx *out)
{
    if (t->max != CSS_GRID_BREADTH_LENGTH && t->max != CSS_GRID_BREADTH_FIT_CONTENT) return false;
    *out = t->max_fixed;
    return true;
}

/* One sizing function with its length resolved: an absolute length as itself, a percentage against the
   available grid space where there is one, and otherwise "the <percentage> must be treated as auto" (§7.2.1),
   which for a `fit-content()` argument leaves the max-content max it is the limit of. */
static void gt_breadth_resolve(const GridAxisSizing *g, const CssGridBreadth *b, CssGridBreadthKind *kind,
                               CssPx *px)
{
    *kind = b->kind;
    *px = css_px(0.0);
    if (b->kind != CSS_GRID_BREADTH_LENGTH && b->kind != CSS_GRID_BREADTH_FIT_CONTENT) return;
    if (b->length.kind == CSS_LENGTH_ABSOLUTE) {
        *px = b->length.px;
    } else if (g->constraint == GRID_SIZING_AVAILABLE) {
        *px = css_px_max(css_length_resolve_pct(b->length, g->avail), css_px(0.0));
    } else {
        *kind = b->kind == CSS_GRID_BREADTH_LENGTH ? CSS_GRID_BREADTH_AUTO : CSS_GRID_BREADTH_MAX_CONTENT;
    }
}

static GridTrack *gt_push(GridAxisSizing *g, const CssGridTrackSize *size)
{
    GridTrack *t;

    if (g->ntracks == g->capacity) {
        size_t c = g->capacity ? g->capacity * 2 : 4;
        GridTrack *grown = layout_job_scratch_realloc(g->tracks, c * sizeof *grown);

        CHECK(grown != NULL, "css-grid-1 §11: out of memory holding a grid axis's tracks");
        g->tracks = grown;
        g->capacity = c;
    }
    t = &g->tracks[g->ntracks++];
    gt_breadth_resolve(g, &size->min, &t->min, &t->min_fixed);
    gt_breadth_resolve(g, &size->max, &t->max, &t->max_fixed);
    DCHECK(t->min != CSS_GRID_BREADTH_FLEX && t->min != CSS_GRID_BREADTH_FIT_CONTENT,
           "a track's min sizing function is a <flex> or fit-content(), which §7.2's grammar admits only as a max");
    t->flex = size->max.flex;
    t->growable = false;
    t->collapsed = false;
    /* §11.4 "Initialize Track Sizes": a fixed min is the base size and an intrinsic one gives zero; a fixed max is
       the growth limit and an intrinsic or flexible one gives infinity; "in all cases, if the growth limit is
       less than the base size, increase the growth limit to match the base size". */
    t->base = t->min == CSS_GRID_BREADTH_LENGTH ? t->min_fixed : css_px(0.0);
    t->growth_inf = t->max != CSS_GRID_BREADTH_LENGTH;
    t->growth = t->growth_inf ? t->base : css_px_max(t->max_fixed, t->base);
    return t;
}

/* Whether any item's area on this axis covers track `t`: §7.2.3.2's "An empty track is one with no in-flow
   grid items placed into or spanning across it". */
static bool gt_track_occupied(const GridAxisSizing *g, size_t t)
{
    size_t i;

    for (i = 0; i < g->placement.n; i++) {
        const GridCell *c = &g->placement.cells[i];
        size_t start = g->vertical ? c->row : c->col, span = g->vertical ? c->rows : c->cols;

        if (t >= start && t < start + span) return true;
    }
    return false;
}

/* The axis's tracks: the explicit ones (core/layout/grid_explicit_tracks.h), then the ones the track list does
   not size, which §7.6's `grid-auto-rows` or `grid-auto-columns` sizes: the implicit ones §8.5's placement needs
   and any explicit one the template's areas add (§7.1 "The Explicit Grid"). css-grid-1 §7.2.3.2 "Repeat-to-fill:
   auto-fill and auto-fit repetitions": "The auto-fit keyword behaves the same as auto-fill, except that after
   grid item placement any empty repeated tracks are collapsed", and "a collapsed grid track is treated as having a fixed track sizing function of 0px,
   and the gutters on either side of it ... collapse". */
static void gt_tracks_init(GridAxisSizing *g)
{
    GridExplicitTracks ex;
    CssGridTrackList auto_list;
    CssGridTrackSize collapsed;
    size_t i, total = g->vertical ? g->placement.rows : g->placement.columns;

    (void)grid_explicit_tracks(g->container, g->vertical, g->constraint != GRID_SIZING_AVAILABLE, &ex);
    css_computed_grid_auto_tracks(g->container, g->vertical ? "grid-auto-rows" : "grid-auto-columns", &auto_list);
    memset(&collapsed, 0, sizeof collapsed);
    collapsed.min.kind = collapsed.max.kind = CSS_GRID_BREADTH_LENGTH;
    collapsed.min.length.kind = collapsed.max.length.kind = CSS_LENGTH_ABSOLUTE;
    collapsed.min.length.px = collapsed.max.length.px = css_px(0.0);
    for (i = 0; i < ex.list.n; i++) {
        bool collapse = ex.auto_fit && i >= ex.repeat_lo && i < ex.repeat_hi && !gt_track_occupied(g, i);

        gt_push(g, collapse ? &collapsed : &ex.list.tracks[i])->collapsed = collapse;
    }
    while (g->ntracks < total) gt_push(g, grid_track_size_at(&ex, &auto_list, g->ntracks));
    grid_explicit_tracks_free(&ex);
    css_grid_track_list_free(&auto_list);
}

/* Whether `container`'s gap on the axis has a percentage in it, which the layout pass resolves against its
   content box. */
static bool gt_gap_has_percentage(lxb_dom_element_t *container, bool vertical)
{
    CssLength gap;

    return css_computed_gap(container, vertical, &gap) && gap.kind != CSS_LENGTH_ABSOLUTE;
}

/* css-grid-1 §10.1 "Gutters: the row-gap, column-gap, and gap properties": "each gutter is treated as an extra,
   empty, fixed-size track of the specified size, which is spanned by any grid items that span across its
   corresponding grid line", and `normal` is "a used value of 0px" (CSS Gaps 1 §2.1). CSS Gaps 1 §2.3
   "Percentages In gap Properties": in Grid Layout a percentage resolves "against zero for determining intrinsic
   size contributions, but ... against the box's content box when laying out the box's contents". `laying_out`
   is the question's own constraint being the available space; where the container's height is indefinite
   that content box is its auto height, §5.2's max-content size, sized with a zero gap and floored by a
   definite `min-height` (Chrome for Testing 155.0.8059.84 agrees, fixture/gridgap.h); a `max-height` the rows
   exceed is refused where they are sized. grid_track_question_run asks that size before the run begins. */
static CssPx gt_used_gap(const GridAxisSizing *g, bool laying_out)
{
    CssLength gap;
    CssPx basis = css_px(0.0);

    if (!css_computed_gap(g->container, g->vertical, &gap)) return css_px(0.0);
    if (gap.kind == CSS_LENGTH_ABSOLUTE) return gap.px;
    if (laying_out && g->constraint == GRID_SIZING_AVAILABLE) {
        basis = g->avail;
    } else if (laying_out) {
        bool asked = grid_container_max_content_block_size_ask(g->container, false, &basis);

        DCHECK(asked, "a grid's percentage row gap was resolved before its max-content height was asked");
        if (g->min_definite) basis = css_px_max(basis, g->min_avail);
    }
    return css_px_max(css_length_resolve_pct(gap, basis), css_px(0.0));
}

/* The gutters between the `n` adjacent tracks from `start`: "Gutters only appear between tracks of the implicit
   grid; there is no gutter before the first track or after the last track", and a collapsed track's gutters
   collapse (§7.2.3.2), so a gutter stands between each two consecutive tracks that are not collapsed. */
static CssPx gt_gutters(const GridAxisSizing *g, size_t start, size_t n)
{
    size_t t, kept = 0;

    DCHECK(start + n <= g->ntracks, "gutters were asked over tracks the axis does not have");
    for (t = start; t < start + n; t++)
        if (!g->tracks[t].collapsed) kept++;
    return kept > 1 ? css_px_scale(g->gap, (double)(kept - 1)) : css_px(0.0);
}

/* The inner height of `container`, whose own is indefinite, at its `property` (css-sizing-3 §3.3 "Box Edges for Sizing: the
   box-sizing property"); false where that is none or a percentage of an indefinite height (CSS 2.1 §10.7). */
static bool gt_inner_limit(lxb_dom_element_t *container, const char *property, CssPx *out)
{
    CssLength m = css_computed_length(container, property);
    CssPx cb;
    char buf[160];

    if (m.kind == CSS_LENGTH_KEYWORD) {
        if (m.keyword != CSS_KEYWORD_AUTO && m.keyword != CSS_KEYWORD_NONE)
            DFAILF("%s is a grid container of indefinite height with an intrinsic `%s` keyword. BUILD css-sizing-3 §3.2's keyword "
                   "in the row sizing", box_subject(container, buf, sizeof buf), property);
        return false;
    }
    if (m.kind == CSS_LENGTH_ABSOLUTE) *out = m.px;
    else if (used_value_containing_block_height(container, &cb)) *out = css_length_resolve_pct(m, cb);
    else return false;
    if (css_computed_keyword_is(container, "box-sizing", CSS_KEYWORD_BORDER_BOX))
        *out = css_px_sub(*out, used_value_border_edge_from_content_px(container, css_px(0.0), true));
    *out = css_px_max(*out, css_px(0.0));
    return true;
}

static GridAxisFrame *gt_frame_push(GridAxisSizing *g, lxb_dom_element_t *container, size_t at, size_t span)
{
    GridAxisFrame *f;

    if (g->nframes == g->frames_cap) {
        g->frames_cap = g->frames_cap ? g->frames_cap * 2 : 2;
        g->frames = layout_job_scratch_realloc(g->frames, g->frames_cap * sizeof *g->frames);
        CHECK(g->frames != NULL, "css-grid-2 §9: out of memory entering a subgrid");
    }
    f = &g->frames[g->nframes++];
    memset(f, 0, sizeof *f);
    f->container = container;
    f->cursor = flex_container_first_child(container);
    f->at = at;
    f->span = span;
    f->edge[0] = f->edge[1] = f->inner = f->gap = css_px(0.0);
    return f;
}

/* Leaves the innermost subgrid. */
static void gt_frame_pop(GridAxisSizing *g)
{
    GridAxisFrame *f = &g->frames[--g->nframes];

    DCHECK(g->nframes > 0, "a grid axis left its own container as if it were a subgrid");
    if (g->vertical) sizing_context_leave(f->container, f->outer_ctx);
    grid_placement_free(&f->placement);
}

void grid_axis_sizing_begin(GridAxisSizing *g, lxb_dom_element_t *container, bool vertical,
                            GridSizingConstraint constraint, bool as_if_empty)
{
    char buf[160];
    bool ratio_first;

    DCHECK(g != NULL && container != NULL, "css-grid-1 §11.3 was begun with no state or no grid container");
    DCHECKF(css_computed_display_is(container, CSS_KEYWORD_GRID) ||
                css_computed_display_is(container, CSS_KEYWORD_INLINE_GRID),
            "css-grid-1 §11.3 was begun over %s, which generates no grid container box",
            box_subject(container, buf, sizeof buf));
    /* §3.1's empty box is a measurement; the layout in place sizes the tracks over the content. */
    DCHECK(!as_if_empty || constraint != GRID_SIZING_AVAILABLE,
           "a grid axis was laid out as if empty, but css-contain-2 §3.1 sizes only the intrinsic sizes that way "
           "and lays the content out in place in the box they give");
    /* The content height of a container sized through its aspect ratio, css-sizing-4 §4.3's automatic minimum, is its
       rows' over the height §4.2 makes definite, not §5.2's max-content size: Chrome 155 gives `1fr 1fr` rows over a
       150px item at `aspect-ratio: 2` and 200px a 150px container and not a 300px one. */
    ratio_first = vertical && constraint == GRID_SIZING_MAX_CONTENT && !as_if_empty &&
                  used_value_height_is_ratio_dependent(container);
    if (ratio_first) constraint = GRID_SIZING_AVAILABLE;
    g->container = container;
    g->vertical = vertical;
    g->constraint = constraint;
    g->as_if_empty = as_if_empty;
    /* css-contain-2 §3.1's empty box has no items, so its sequence is never read: under a resting drive nothing
       asked its styles (grid_track_question_run). */
    g->items_done = as_if_empty;
    g->sized = false;
    g->frames = NULL;
    g->nframes = g->frames_cap = 0;
    g->tracks = NULL;
    g->ntracks = g->capacity = 0;
    g->contribs = NULL;
    g->ncontribs = g->contribs_cap = 0;
    g->avail = css_px(0.0);
    g->min_definite = g->max_definite = false;
    g->min_avail = g->max_avail = css_px(0.0);
    grid_placement_run(container, constraint != GRID_SIZING_AVAILABLE, as_if_empty, &g->placement);
    /* §11.2 "Track Sizing Terminology"'s available grid space: "If the grid container's size is definite, then
       use the size of its content box." A container whose size depends on its tracks is sized under the
       max-content constraint its §5.2 auto size is defined by. */
    if (constraint == GRID_SIZING_AVAILABLE) {
        if (vertical && grid_explicit_tracks_height_is_indefinite(container)) {
            g->constraint = GRID_SIZING_MAX_CONTENT;
            g->min_definite = gt_inner_limit(container, "min-height", &g->min_avail) && g->min_avail.px > 0.0;
            g->max_definite = gt_inner_limit(container, "max-height", &g->max_avail);
            /* CSS 2.1 §10.7: a minimum height over the maximum one is the one that holds. */
            if (g->min_definite) g->max_avail = css_px_max(g->max_avail, g->min_avail);
        } else {
            g->avail = ratio_first ? used_value_ratio_height_px(container) : used_value_content_px(container, vertical);
        }
    }
    g->gap = gt_used_gap(g, constraint == GRID_SIZING_AVAILABLE);
    gt_tracks_init(g);
    if (vertical) g->outer_ctx = sizing_context_enter(container);
    if (!as_if_empty) {
        GridAxisFrame *f = gt_frame_push(g, container, 0, g->ntracks);

        f->placement = g->placement;
        f->gap = g->gap;
    }
}

/* A subgrid's gutter on the axis: its own, or with `normal` its parent's, which is `up`. */
static CssPx gt_subgrid_gap(lxb_dom_element_t *subgrid, bool vertical, bool laid_out, CssPx up)
{
    CssLength gap;

    if (!css_computed_gap(subgrid, vertical, &gap)) return up;
    if (gap.kind == CSS_LENGTH_ABSOLUTE) return gap.px;
    return css_px_max(css_length_resolve_pct(gap, laid_out ? used_value_content_px(subgrid, vertical) : css_px(0.0)), css_px(0.0));
}

/* What a subgrid's edge takes of the track beside it, where an item may not account for it: the least base size of a track with an
   intrinsic min, before any item's contribution (Blink's AccommodateSubgridExtraMargins). */
static void gt_edge_accommodate(GridTrack *t, CssPx px)
{
    if (!gt_min_intrinsic(t)) return;
    t->base = css_px_max(t->base, px);
    if (!t->growth_inf) t->growth = css_px_max(t->growth, t->base);
}

/* css-grid-2 §9: the subgrid `el`, on tracks `at` to `at + span`, "acts as if it was completely empty for track sizing purposes",
   and its "own grid items participate in the sizing of its parent grid" with its edges around them, so the walk goes on in it. */
static bool gt_subgrid_enter(GridAxisSizing *g, lxb_dom_element_t *el, size_t at, size_t span, CssPx before, CssPx after)
{
    const CssPx up = g->frames[g->nframes - 1].gap;
    GridAxisFrame *f;
    CssPx edge[2];

    if (!box_tree_children_style_ask(el) || (g->vertical && (!item_edges_ask(el) || !grid_track_columns_ask(el)))) return false;
    grid_subgrid_edges(el, g->vertical, !g->vertical, edge);
    f = gt_frame_push(g, el, at, span);
    f->edge[0] = css_px_add(before, edge[0]);
    f->edge[1] = css_px_add(after, edge[1]);
    f->gap = gt_subgrid_gap(el, g->vertical, false, up);
    f->inner = css_px_scale(css_px_sub(f->gap, g->gap), 0.5);
    grid_placement_run(el, g->constraint != GRID_SIZING_AVAILABLE, false, &f->placement);
    if (g->vertical) f->outer_ctx = sizing_context_enter(el);
    if (span == 1) {
        gt_edge_accommodate(&g->tracks[at], css_px_add(f->edge[0], f->edge[1]));
    } else {
        gt_edge_accommodate(&g->tracks[at], f->edge[0]);
        gt_edge_accommodate(&g->tracks[at + span - 1], f->edge[1]);
    }
    return true;
}

/* §6.6's track conditions over the item's spanned tracks `[start, start + span)`: "it spans at least one track
   in that axis whose min track sizing function is auto" (a bare `<flex>` track's min is `auto`), and "if it
   spans more than one track in that axis, none of those tracks are flexible". */
static bool gt_auto_minimum_applies(const GridAxisSizing *g, size_t start, size_t span)
{
    bool autoish = false, flex = false;
    size_t t;

    DCHECK(span >= 1 && start + span <= g->ntracks, "§6.6 was asked over tracks the axis does not have");
    for (t = start; t < start + span; t++) {
        if (g->tracks[t].min == CSS_GRID_BREADTH_AUTO) autoish = true;
        if (gt_flexible(&g->tracks[t])) flex = true;
    }
    return autoish && !(span > 1 && flex);
}

/* §6.6's grid area maximum size over `[start, start + span)`: "the sum of those grid tracks' max track sizing
   functions plus any intervening fixed gutters", true where every spanned track has a fixed max. A
   `fit-content()` argument is not one ("The argument to fit-content() does not clamp the content-based minimum
   size in the same way as a fixed max track sizing function"). */
static bool gt_area_fixed_max(const GridAxisSizing *g, size_t start, size_t span, CssPx *out)
{
    CssPx sum = gt_gutters(g, start, span);
    size_t t;

    for (t = start; t < start + span; t++) {
        if (g->tracks[t].max != CSS_GRID_BREADTH_LENGTH) return false;
        sum = css_px_add(sum, g->tracks[t].max_fixed);
    }
    *out = sum;
    return true;
}

/* One item's contributions on the axis. Columns: §11.5's minimum contribution and the min-content and max-content ones.
   Rows: the minimum one, and one size for both others. False is "not yet". */
static bool gt_contributions_ask(const GridAxisSizing *g, lxb_dom_element_t *container, lxb_dom_node_t *named, GridContribution *out)
{
    IntrinsicInlineSizes c;
    lxb_dom_element_t *item = grid_item_element(container, named);
    CssPx area_max;
    char buf[160], cbuf[160];

    DCHECKF(!g->vertical || sizing_context_has(container),
            "%s's row contribution was asked outside %s's grid row context, so a percentage cyclic through its "
            "grid area would resolve against the rows being sized",
            box_subject_node(named, buf, sizeof buf), box_subject(container, cbuf, sizeof cbuf));
    if (item == NULL) {
        /* §6's anonymous item: no edges, `auto` sizes and visible overflow, so its contributions are its own sizes
           and §11.5's minimum one is §6.6's content size suggestion. */
        if (g->vertical) {
            if (!grid_anonymous_item_height_ask(container, named, &out->minimum)) return false;
            out->min_content = out->max_content = out->minimum;
            return true;
        }
        if (!grid_anonymous_item_inline_sizes_ask(container, named, &c)) return false;
        out->min_content = out->minimum = c.min_content;
        out->max_content = c.max_content;
        if (!gt_auto_minimum_applies(g, out->start, out->span)) out->minimum = css_px(0.0);
        else if (gt_area_fixed_max(g, out->start, out->span, &area_max))
            out->minimum = css_px_min(out->minimum, area_max);
        return true;
    }
    if (g->vertical) {
        return gt_row_contribution_ask(item, gt_auto_minimum_applies(g, out->start, out->span),
                                       gt_area_fixed_max(g, out->start, out->span, &area_max) ? &area_max : NULL, out);
    }
    if (!intrinsic_inline_sizes_ask(item)) return false;
    c = intrinsic_inline_contributions(item);
    out->minimum = gt_minimum_contribution(item, c, gt_auto_minimum_applies(g, out->start, out->span),
                                           gt_area_fixed_max(g, out->start, out->span, &area_max) ? &area_max : NULL);
    out->min_content = c.min_content;
    out->max_content = c.max_content;
    return true;
}

static CssPx gt_sum(const GridAxisSizing *g)
{
    CssPx s = css_px(0.0);
    size_t i;

    for (i = 0; i < g->ntracks; i++) s = css_px_add(s, g->tracks[i].base);
    return css_px_add(s, gt_gutters(g, 0, g->ntracks));
}

/* §11.6 "Maximize Tracks" over a definite available grid space. */
static void gt_maximize(GridAxisSizing *g, CssPx avail)
{
    CssPx free_space = css_px_sub(avail, gt_sum(g));
    bool froze = true;

    while (froze && free_space.px > 0.0) {
        size_t unfrozen = 0;
        CssPx share;

        for (size_t i = 0; i < g->ntracks; i++)
            if (g->tracks[i].base.px < g->tracks[i].growth.px) unfrozen++;
        if (unfrozen == 0) break;
        share = css_px_scale(free_space, 1.0 / (double)unfrozen);
        froze = false;
        for (size_t i = 0; i < g->ntracks; i++) {
            GridTrack *t = &g->tracks[i];
            CssPx room = css_px_sub(t->growth, t->base), inc;

            if (room.px <= 0.0) continue;
            inc = css_px_min(share, room);
            if (inc.px >= room.px) froze = true;
            t->base = css_px_add(t->base, inc);
            free_space = css_px_sub(free_space, inc);
        }
    }
}

/* The grid's size were every flexible track's base size raised to `fraction` times its flex factor (§11.7's
   last step), for §11.7's comparison against the container's min-height. */
static CssPx gt_sum_at_fraction(const GridAxisSizing *g, CssPx fraction)
{
    CssPx s = css_px(0.0);
    size_t i;

    for (i = 0; i < g->ntracks; i++) {
        const GridTrack *t = &g->tracks[i];

        s = css_px_add(s, gt_flexible(t) ? css_px_max(t->base, css_px_scale(fraction, t->flex)) : t->base);
    }
    return css_px_add(s, gt_gutters(g, 0, g->ntracks));
}

/* §11.7.1 "Find the Size of an fr" over the tracks `[lo, hi)` and a space to fill, whose gutters are fixed
   tracks among them. */
static CssPx gt_find_fr(const GridAxisSizing *g, size_t lo, size_t hi, CssPx space)
{
    bool *inflexible = layout_job_scratch_calloc(hi - lo, sizeof *inflexible);
    CssPx hyp = css_px(0.0);
    bool restart = true;
    size_t i;

    CHECK(inflexible != NULL, "css-grid-1 §11.7.1: out of memory marking inflexible tracks");
    while (restart) {
        CssPx leftover = css_px_sub(space, gt_gutters(g, lo, hi - lo));
        double sum = 0.0;

        /* "Let leftover space be the space to fill minus the base sizes of the non-flexible grid tracks. Let
           flex factor sum be the sum of the flex factors of the flexible tracks. If this value is less than 1,
           set it to 1 instead. Let the hypothetical fr size be the leftover space divided by the flex factor
           sum." */
        for (i = lo; i < hi; i++) {
            if (!gt_flexible(&g->tracks[i]) || inflexible[i - lo])
                leftover = css_px_sub(leftover, g->tracks[i].base);
            else
                sum += g->tracks[i].flex;
        }
        hyp = css_px_scale(leftover, 1.0 / (sum < 1.0 ? 1.0 : sum));
        /* "If the product of the hypothetical fr size and a flexible track's flex factor is less than the track's
           base size, restart this algorithm treating all such tracks as inflexible." */
        restart = false;
        for (i = lo; i < hi; i++)
            if (gt_flexible(&g->tracks[i]) && !inflexible[i - lo] &&
                hyp.px * g->tracks[i].flex < g->tracks[i].base.px) {
                inflexible[i - lo] = true;
                restart = true;
            }
    }
    layout_job_scratch_free(inflexible);
    return hyp;
}

/* Whether the item spans a track with a flexible sizing function. */
static bool gt_crosses_flex(const GridAxisSizing *g, const GridContribution *c)
{
    size_t t;

    for (t = c->start; t < c->start + c->span; t++)
        if (gt_flexible(&g->tracks[t])) return true;
    return false;
}

/* Which of a track's two sizes a distribution grows, and which contribution it accommodates: the minimum, the
   min-content, the limited max-content or the max-content contribution. */
typedef enum { GT_BASE = 0, GT_GROWTH } GtSize;
typedef enum { GT_MINIMUM = 0, GT_MIN_CONTENT, GT_LIMITED_MAX_CONTENT, GT_MAX_CONTENT } GtKind;
/* Which tracks one sub-step of §11.5's spanning steps affects, by its own words: "an intrinsic min track sizing
   function", "a min track sizing function of min-content or max-content", "of auto or max-content", "of
   max-content", "intrinsic max track sizing function", and "a max track sizing function of max-content". */
typedef enum {
    GT_AFFECT_MIN_INTRINSIC = 0,
    GT_AFFECT_MIN_CONTENT_BASED,
    GT_AFFECT_MIN_AUTO_OR_MAX_CONTENT,
    GT_AFFECT_MIN_MAX_CONTENT,
    GT_AFFECT_MAX_INTRINSIC,
    GT_AFFECT_MAX_MAX_CONTENT
} GtAffect;

/* Whether sub-step `a` affects `t`. For the items crossing a flexible track (`flex_items`) only flexible
   tracks are affected, "treating all other tracks as having a fixed sizing function". */
static bool gt_affected(const GridTrack *t, GtAffect a, bool flex_items)
{
    if (flex_items && !gt_flexible(t)) return false;
    switch (a) {
    case GT_AFFECT_MIN_INTRINSIC: return gt_min_intrinsic(t);
    case GT_AFFECT_MIN_CONTENT_BASED:
        return t->min == CSS_GRID_BREADTH_MIN_CONTENT || t->min == CSS_GRID_BREADTH_MAX_CONTENT;
    case GT_AFFECT_MIN_AUTO_OR_MAX_CONTENT:
        return t->min == CSS_GRID_BREADTH_AUTO || t->min == CSS_GRID_BREADTH_MAX_CONTENT;
    case GT_AFFECT_MIN_MAX_CONTENT: return t->min == CSS_GRID_BREADTH_MAX_CONTENT;
    case GT_AFFECT_MAX_INTRINSIC: return gt_max_intrinsic(t);
    case GT_AFFECT_MAX_MAX_CONTENT: return gt_max_max_content(t);
    default:
        DFAILF("§11.5 sub-step %d is not one of the six this file enumerates", (int)a);
        return false;
    }
}

/* §11.5's limited min-/max-content contribution: the contribution "limited by the max track sizing function
   (which could be the argument to a fit-content() track sizing function) if that is fixed and ultimately floored
   by its minimum contribution"; for a spanning item the limit "is the sum of the fixed max track sizing functions
   of any tracks it spans, and is applied if it only spans such tracks". The gutters it crosses are fixed tracks
   (§11.4's Note). */
static CssPx gt_limited(const GridAxisSizing *g, const GridContribution *c, CssPx contribution)
{
    CssPx limit = gt_gutters(g, c->start, c->span), px;
    size_t t;

    for (t = c->start; t < c->start + c->span; t++) {
        if (!gt_max_limit(&g->tracks[t], &px)) return contribution;
        limit = css_px_add(limit, px);
    }
    return css_px_max(c->minimum, css_px_min(contribution, limit));
}

static CssPx gt_contribution(const GridAxisSizing *g, const GridContribution *c, GtKind k)
{
    switch (k) {
    case GT_MINIMUM:
        /* §11.5 has a container sized under a min- or max-content constraint "use the items' limited min-content
           contributions in place of their minimum contributions here". Chrome 159.0.8154.112 uses the minimum ones
           there too: a `min-width: 1px` item leaves an `auto` or `1fr` column of a `width: min-content` grid 1px. */
        return c->minimum;
    case GT_MIN_CONTENT: return c->min_content;
    case GT_LIMITED_MAX_CONTENT: return gt_limited(g, c, c->max_content);
    case GT_MAX_CONTENT: return c->max_content;
    default:
        DFAILF("§11.5 contribution %d is not one of the four this file enumerates", (int)k);
        return c->max_content;
    }
}

/* §11.5.1's affected size: "(For infinite growth limits, substitute the track's base size.)" */
static CssPx gt_affected_size(const GridTrack *t, GtSize which)
{
    return which == GT_BASE || t->growth_inf ? t->base : t->growth;
}

/* How far §11.5.1 lets a track's item-incurred increase go. Up to limits: "For base sizes, the limit is its
   growth limit, capped by its fit-content() argument if any. For growth limits, the limit is the growth limit if
   the growth limit is finite and the track is not infinitely growable, otherwise its fit-content() argument if it
   has a fit-content() track sizing function, and infinity otherwise." Beyond limits: "the max track sizing
   function of a fit-content() track is treated as max-content until the track reaches the limit specified as
   the fit-content() argument, after which its max track sizing function is treated as being a fixed sizing
   function of that argument", and no other track has a limit. Unlimited: none at all. False is infinity. */
typedef enum { GT_UP_TO_LIMITS = 0, GT_BEYOND_LIMITS, GT_UNLIMITED } GtLimits;

static bool gt_limit(const GridTrack *t, GtSize which, GtLimits mode, CssPx *out)
{
    bool fit = t->max == CSS_GRID_BREADTH_FIT_CONTENT;

    if (mode == GT_UNLIMITED) return false;
    if (mode == GT_BEYOND_LIMITS || (which == GT_GROWTH && (t->growth_inf || t->growable))) {
        if (fit) *out = t->max_fixed;
        return fit;
    }
    if (which == GT_GROWTH) {
        *out = t->growth;
        return true;
    }
    if (t->growth_inf) {
        if (fit) *out = t->max_fixed;
        return fit;
    }
    *out = fit ? css_px_min(t->growth, t->max_fixed) : t->growth;
    return true;
}

/* §11.5.1's "distributing the space equally among these tracks, freezing a track's item-incurred increase as
   its affected size + item-incurred increase reaches its limit (and continuing to grow the unfrozen tracks as
   needed)" over the tracks `set`, into `inc`, with `mode`'s limits. Answers the space left. */
static CssPx gt_share(GridAxisSizing *g, const size_t *set, size_t n, GtSize which, GtLimits mode, CssPx *inc,
                      CssPx space)
{
    bool froze = true;
    size_t i;

    while (froze && space.px > 0.0) {
        size_t unfrozen = 0;
        CssPx share;

        froze = false;
        for (i = 0; i < n; i++) {
            const GridTrack *t = &g->tracks[set[i]];
            CssPx lim;

            if (!gt_limit(t, which, mode, &lim) || css_px_add(gt_affected_size(t, which), inc[set[i]]).px < lim.px)
                unfrozen++;
        }
        if (unfrozen == 0) break;
        share = css_px_scale(space, 1.0 / (double)unfrozen);
        for (i = 0; i < n; i++) {
            const GridTrack *t = &g->tracks[set[i]];
            CssPx lim, d = share;

            if (gt_limit(t, which, mode, &lim)) {
                CssPx room = css_px_sub(lim, css_px_add(gt_affected_size(t, which), inc[set[i]]));

                if (room.px <= 0.0) continue;
                if (room.px < share.px) { d = room; froze = true; }
            }
            inc[set[i]] = css_px_add(inc[set[i]], d);
            space = css_px_sub(space, d);
        }
    }
    return space;
}

/* §11.5.1's "Distribute space beyond limits" set: "when accommodating minimum contributions or accommodating
   min-content contributions into base sizes: any affected track that happens to also have an intrinsic max track
   sizing function ...; when accommodating max-content contributions into base sizes: any affected track that
   happens to also have a max-content max track sizing function ...; when accommodating any contribution into
   growth limits: any affected track that has an intrinsic max track sizing function". */
static bool gt_beyond(const GridTrack *t, GtSize which, GtKind kind)
{
    if (which == GT_GROWTH || kind == GT_MINIMUM || kind == GT_MIN_CONTENT) return gt_max_intrinsic(t);
    return gt_max_max_content(t);
}

/* §11.5.1 "Distributing Extra Space Across Spanned Tracks" for one sub-step of §11.5 over the items `group`
   selects: span `span` among those crossing no flexible track, or (`span` 0) every item crossing one, in which
   case only flexible tracks are affected and the space goes "according to the ratios of their flexible sizing
   functions rather than distributing space equally; and if the sum is less than one, distributing that
   proportion of space according to the ratios of their flexible sizing functions and the rest equally". */
static void gt_distribute(GridAxisSizing *g, size_t span, GtAffect affect, GtSize which, GtKind kind, bool mark)
{
    size_t cap = g->ntracks ? g->ntracks : 1;
    CssPx *planned = layout_job_scratch_calloc(cap, sizeof *planned), *inc = layout_job_scratch_calloc(cap, sizeof *inc);
    bool *touched = layout_job_scratch_calloc(cap, sizeof *touched);
    size_t *aff = layout_job_scratch_calloc(cap, sizeof *aff), *rest = layout_job_scratch_calloc(cap, sizeof *rest);
    size_t *over = layout_job_scratch_calloc(cap, sizeof *over);
    size_t i, t;

    CHECK(planned && inc && touched && aff && rest && over,
          "css-grid-1 §11.5.1: out of memory distributing extra space");
    for (i = 0; i < g->ncontribs; i++) {
        const GridContribution *c = &g->contribs[i];
        bool flex = gt_crosses_flex(g, c);
        size_t na = 0, nr = 0, no = 0, end = c->start + c->span;
        CssPx space = css_px_sub(gt_contribution(g, c, kind), gt_gutters(g, c->start, c->span));

        if (span == 0 ? !flex : (flex || c->span != span)) continue;
        for (t = c->start; t < end; t++) {
            const GridTrack *tr = &g->tracks[t];

            /* "Subtract the affected size of every spanned track (not just the affected tracks) from the item's
               size contribution, flooring it at zero." */
            space = css_px_sub(space, gt_affected_size(tr, which));
            inc[t] = css_px(0.0);
            if (gt_affected(tr, affect, span == 0)) {
                aff[na++] = t;
                if (gt_beyond(tr, which, kind)) over[no++] = t;
            } else {
                rest[nr++] = t;
            }
        }
        space = css_px_max(space, css_px(0.0));
        if (na == 0) continue;
        if (span == 0) {
            double sum = 0.0;

            for (t = 0; t < na; t++) sum += g->tracks[aff[t]].flex;
            if (sum > 0.0) {
                double portion = sum < 1.0 ? sum : 1.0;

                for (t = 0; t < na; t++)
                    inc[aff[t]] = css_px_scale(space, portion * g->tracks[aff[t]].flex / sum);
                space = css_px_scale(space, 1.0 - portion);
            }
            space = gt_share(g, aff, na, which, GT_UNLIMITED, inc, space);
        } else {
            space = gt_share(g, aff, na, which, GT_UP_TO_LIMITS, inc, space);
            /* "If extra space remains at this point, and the item spans both affected tracks and non-affected
               tracks, distribute space as for the previous step, but into the non-affected tracks instead." */
            if (space.px > 0.0 && nr > 0) space = gt_share(g, rest, nr, which, GT_UP_TO_LIMITS, inc, space);
            /* "Distribute space beyond limits" into the set above; for a base size, "if there are no such tracks,
               then all affected tracks". */
            if (space.px > 0.0 && no > 0) space = gt_share(g, over, no, which, GT_BEYOND_LIMITS, inc, space);
            if (space.px > 0.0 && which == GT_BASE) space = gt_share(g, aff, na, which, GT_UNLIMITED, inc, space);
        }
        /* "For each affected track, if the track's item-incurred increase is larger than the track's planned
           increase set the track's planned increase to that value." */
        for (t = 0; t < na; t++) {
            if (!touched[aff[t]] || inc[aff[t]].px > planned[aff[t]].px) planned[aff[t]] = inc[aff[t]];
            touched[aff[t]] = true;
        }
    }
    /* "Update the tracks' affected sizes by adding in the planned increase … (If the affected size is an
       infinite growth limit, set it to the track's base size plus the planned increase.)" */
    for (t = 0; t < g->ntracks; t++) {
        GridTrack *tr = &g->tracks[t];

        if (!touched[t]) continue;
        if (which == GT_BASE) {
            tr->base = css_px_add(tr->base, planned[t]);
        } else if (tr->growth_inf) {
            tr->growth = css_px_add(tr->base, planned[t]);
            tr->growth_inf = false;
            /* "Mark any tracks whose growth limit changed from infinite to finite in this step as infinitely
               growable for the next step." */
            if (mark) tr->growable = true;
        } else {
            tr->growth = css_px_add(tr->growth, planned[t]);
        }
    }
    layout_job_scratch_free(planned);
    layout_job_scratch_free(inc);
    layout_job_scratch_free(touched);
    layout_job_scratch_free(aff);
    layout_job_scratch_free(rest);
    layout_job_scratch_free(over);
}

/* "If the track's growth limit is now less than its base size, increase the growth limit to match." */
static void gt_growth_floor(GridAxisSizing *g)
{
    size_t t;

    for (t = 0; t < g->ntracks; t++)
        if (!g->tracks[t].growth_inf) g->tracks[t].growth = css_px_max(g->tracks[t].growth, g->tracks[t].base);
}

/* §11.5's four base-size sub-steps for one group: "For intrinsic minimums", "For content-based minimums", "For
   max-content minimums" (its constraint arm and its "In all cases" arm), then the growth-limit floor. */
static void gt_base_substeps(GridAxisSizing *g, size_t span)
{
    gt_distribute(g, span, GT_AFFECT_MIN_INTRINSIC, GT_BASE, GT_MINIMUM, false);
    gt_distribute(g, span, GT_AFFECT_MIN_CONTENT_BASED, GT_BASE, GT_MIN_CONTENT, false);
    /* Rows have no such constraint in Chrome 159.0.8154.112: an automatic height leaves the free space indefinite and no more
       (fixture/gridrowmin.h r16). */
    if (g->constraint == GRID_SIZING_MAX_CONTENT && !g->vertical)
        gt_distribute(g, span, GT_AFFECT_MIN_AUTO_OR_MAX_CONTENT, GT_BASE, GT_LIMITED_MAX_CONTENT, false);
    gt_distribute(g, span, GT_AFFECT_MIN_MAX_CONTENT, GT_BASE, GT_MAX_CONTENT, false);
    gt_growth_floor(g);
}

/* §11.5 "Resolve Intrinsic Track Sizes" over the recorded contributions. */
static void gt_resolve_intrinsic(GridAxisSizing *g)
{
    size_t i, span, max_span = 1, t;

    /* "Size tracks to fit non-spanning items: For each track with an intrinsic track sizing function and not a
       flexible sizing function, consider the items in it with a span of 1", each sizing function by its own
       sentence; "floored at zero" for a base size. */
    for (i = 0; i < g->ncontribs; i++) {
        const GridContribution *c = &g->contribs[i];
        GridTrack *tr;
        CssPx b = css_px(0.0), lim = css_px(0.0);
        bool grows = true;

        if (c->span > max_span) max_span = c->span;
        if (c->span != 1) continue;
        tr = &g->tracks[c->start];
        if (gt_flexible(tr) || (!gt_min_intrinsic(tr) && !gt_max_intrinsic(tr))) continue;
        switch (tr->min) {
        case CSS_GRID_BREADTH_MIN_CONTENT: b = c->min_content; break;
        case CSS_GRID_BREADTH_MAX_CONTENT: b = c->max_content; break;
        case CSS_GRID_BREADTH_AUTO: b = gt_contribution(g, c, GT_MINIMUM); break;
        default: b = tr->base; break;
        }
        tr->base = css_px_max(tr->base, css_px_max(b, css_px(0.0)));
        switch (tr->max) {
        case CSS_GRID_BREADTH_MIN_CONTENT: lim = c->min_content; break;
        case CSS_GRID_BREADTH_MAX_CONTENT:
        case CSS_GRID_BREADTH_AUTO: lim = c->max_content; break;
        /* "For fit-content() maximums, furthermore clamp this growth limit by the fit-content() argument." */
        case CSS_GRID_BREADTH_FIT_CONTENT: lim = css_px_min(c->max_content, tr->max_fixed); break;
        default: grows = false; break;
        }
        if (!grows) continue;
        tr->growth = tr->growth_inf ? lim : css_px_max(tr->growth, lim);
        tr->growth_inf = false;
    }
    gt_growth_floor(g);
    /* "Increase sizes to accommodate spanning items crossing content-sized tracks: Next, consider the items with a
       span of 2 that do not span a track with a flexible sizing function", then each greater span. */
    for (span = 2; span <= max_span; span++) {
        gt_base_substeps(g, span);
        gt_distribute(g, span, GT_AFFECT_MAX_INTRINSIC, GT_GROWTH, GT_MIN_CONTENT, true);
        gt_distribute(g, span, GT_AFFECT_MAX_MAX_CONTENT, GT_GROWTH, GT_MAX_CONTENT, false);
        for (t = 0; t < g->ntracks; t++) g->tracks[t].growable = false;
    }
    /* "Increase sizes to accommodate spanning items crossing flexible tracks: Next, repeat the previous step
       instead considering (together, rather than grouped by span size) all items that do span a track with a
       flexible sizing function while distributing space only to flexible tracks". A flexible track's max is
       neither intrinsic nor max-content, so only the base-size sub-steps affect one. */
    gt_base_substeps(g, 0);
}

/* §11.5's last sentence through §11.8, once every item is folded. */
static void gt_size(GridAxisSizing *g)
{
    CssPx free_space, fraction = css_px(0.0);
    bool any_flex = false;
    size_t i, nauto = 0;
    CssKeyword content;

    gt_resolve_intrinsic(g);
    for (i = 0; i < g->ntracks; i++) {
        GridTrack *t = &g->tracks[i];

        /* "If any track still has an infinite growth limit (because, for example, it had no items placed in it
           or it is a flexible track), set its growth limit to its base size." */
        if (t->growth_inf) { t->growth = t->base; t->growth_inf = false; }
        t->growth = css_px_max(t->growth, t->base);
        if (gt_flexible(t)) any_flex = true;
        if (t->max == CSS_GRID_BREADTH_AUTO) nauto++;
    }
    /* §11.6 "Maximize Tracks": "If the free space is positive, distribute it equally to the base sizes of all
       tracks, freezing tracks as they reach their growth limits (and continuing to grow the unfrozen tracks as
       needed). For the purpose of this step: if sizing the grid container under a max-content constraint, the
       free space is infinite; if sizing under a min-content constraint, the free space is zero." */
    if (g->constraint == GRID_SIZING_MAX_CONTENT) {
        /* The step's "If this would cause the grid to be larger than the grid container's inner size as limited by its
           max-width/height, then redo this step" is not Chrome 159.0.8154.112's, whose tracks reach their growth limits past a
           `max-height` (fixture/gridrowmin.h r31). */
        for (i = 0; i < g->ntracks; i++) g->tracks[i].base = g->tracks[i].growth;
    } else if (g->constraint == GRID_SIZING_AVAILABLE) {
        gt_maximize(g, g->avail);
    }
    /* §11.7 "Expand Flexible Tracks". */
    if (any_flex && g->constraint != GRID_SIZING_MIN_CONTENT) {
        if (g->constraint == GRID_SIZING_AVAILABLE) {
            /* "If the free space is zero …: The used flex fraction is zero. Otherwise, if the free space is a
               definite length: The used flex fraction is the result of finding the size of an fr using all of
               the grid tracks and a space to fill of the available grid space." */
            if (css_px_sub(g->avail, gt_sum(g)).px > 0.0) fraction = gt_find_fr(g, 0, g->ntracks, g->avail);
        } else {
            /* "Otherwise, if the free space is an indefinite length: The used flex fraction is the maximum of:
               For each flexible track, if the flexible track's flex factor is greater than one, the result of
               dividing the track's base size by its flex factor; otherwise, the track's base size. For each grid
               item that crosses a flexible track, the result of finding the size of an fr using all the grid
               tracks that the item crosses and a space to fill of the item's max-content contribution." */
            for (i = 0; i < g->ntracks; i++) {
                const GridTrack *t = &g->tracks[i];

                if (!gt_flexible(t)) continue;
                fraction = css_px_max(fraction, t->flex > 1.0 ? css_px_scale(t->base, 1.0 / t->flex) : t->base);
            }
            for (i = 0; i < g->ncontribs; i++) {
                const GridContribution *c = &g->contribs[i];

                if (gt_crosses_flex(g, c))
                    fraction = css_px_max(fraction, gt_find_fr(g, c->start, c->start + c->span, c->max_content));
            }
            /* "If using this flex fraction would cause the grid to be smaller than the grid container's min-width/height (or
               larger than the grid container's max-width/height), then redo this step, treating the free space as definite
               and the available grid space as equal to the grid container's inner size when it's sized to its min-width/height
               (max-width/height)." */
            if (g->min_definite && gt_sum_at_fraction(g, fraction).px < g->min_avail.px)
                fraction = css_px_sub(g->min_avail, gt_sum(g)).px > 0.0
                               ? gt_find_fr(g, 0, g->ntracks, g->min_avail)
                               : css_px(0.0);
            else if (g->max_definite && gt_sum_at_fraction(g, fraction).px > g->max_avail.px)
                fraction = css_px_sub(g->max_avail, gt_sum(g)).px > 0.0
                               ? gt_find_fr(g, 0, g->ntracks, g->max_avail)
                               : css_px(0.0);
        }
        /* "For each flexible track, if the product of the used flex fraction and the track's flex factor is
           greater than the track's base size, set its base size to that product." */
        for (i = 0; i < g->ntracks; i++) {
            GridTrack *t = &g->tracks[i];

            if (gt_flexible(t) && fraction.px * t->flex > t->base.px)
                t->base = css_px_scale(fraction, t->flex);
        }
    }
    /* §11.8 "Stretch auto Tracks": "When the content-distribution property of the grid container is normal or
       stretch in this axis, this step expands tracks that have an auto max track sizing function by dividing any
       remaining positive, definite free space equally amongst them. If the free space is indefinite, but the grid
       container has a definite min-width/height, use that size to calculate the free space for this step
       instead." */
    content = css_computed_align(g->container, g->vertical ? "align-content" : "justify-content").value;
    if ((g->constraint == GRID_SIZING_AVAILABLE || g->min_definite) && nauto > 0 &&
        (content == CSS_KEYWORD_NORMAL || content == CSS_KEYWORD_STRETCH)) {
        free_space = css_px_sub(g->min_definite ? g->min_avail : g->avail, gt_sum(g));
        if (free_space.px > 0.0) {
            CssPx share = css_px_scale(free_space, 1.0 / (double)nauto);

            for (i = 0; i < g->ntracks; i++)
                if (g->tracks[i].max == CSS_GRID_BREADTH_AUTO)
                    g->tracks[i].base = css_px_add(g->tracks[i].base, share);
        }
    }
    g->sized = true;
}

static void gt_contrib_push(GridAxisSizing *g, GridContribution c)
{
    if (g->ncontribs == g->contribs_cap) {
        size_t cap = g->contribs_cap ? 2 * g->contribs_cap : 8;
        GridContribution *grown = layout_job_scratch_realloc(g->contribs, cap * sizeof *grown);

        CHECK(grown != NULL, "css-grid-1 §11.5: out of memory recording item contributions");
        g->contribs = grown;
        g->contribs_cap = cap;
    }
    g->contribs[g->ncontribs++] = c;
}

bool grid_axis_sizing_step(GridAxisSizing *g)
{
    lxb_dom_node_t *item, *next;
    GridAxisFrame *f;

    DCHECK(g != NULL && g->container != NULL && !g->sized, "css-grid-1 §11.3 was stepped after it ended");
    if (g->items_done) {
        gt_size(g);
        return true;
    }
    f = &g->frames[g->nframes - 1];
    next = f->cursor;
    item = grid_item_next(f->container, &next);
    if (item == NULL) {
        if (g->nframes == 1) g->items_done = true;
        else gt_frame_pop(g);
        return true;
    }
    {
        lxb_dom_element_t *el = grid_item_element(f->container, item);
        GridCell cell;
        GridContribution rec;
        CssPx before, after;
        bool sized_by_items = false;

        DCHECK(f->items < f->placement.n, "a grid axis met more items than its placement placed");
        cell = f->placement.cells[f->items];
        rec.start = f->at + (g->vertical ? cell.row : cell.col);
        rec.span = g->vertical ? cell.rows : cell.cols;
        DCHECK(rec.span >= 1 && rec.start + rec.span <= f->at + f->span,
               "a grid item was placed across tracks the axis does not have");
        before = rec.start == f->at ? f->edge[0] : f->inner;
        after = rec.start + rec.span == f->at + f->span ? f->edge[1] : f->inner;
        if (el != NULL && grid_subgrid_parent(el, g->vertical) != NULL) {
            const size_t at = g->nframes - 1;

            if (!gt_subgrid_enter(g, el, rec.start, rec.span, before, after)) return false;
            g->frames[at].items++;
            g->frames[at].cursor = next;
            return true;
        }
        for (size_t t = rec.start; t < rec.start + rec.span; t++)
            if (!gt_fixed(&g->tracks[t])) sized_by_items = true;
        /* A fixed track takes nothing from its items, so an item spanning only fixed tracks is not measured. */
        if (sized_by_items) {
            /* The one step that can stop: the item's measurement under a resting drive. The cursor stays. */
            if (!gt_contributions_ask(g, f->container, item, &rec)) return false;
            if (g->nframes > 1) {
                const CssPx around = css_px_add(before, after);

                rec.minimum = css_px_add(rec.minimum, around);
                rec.min_content = css_px_add(rec.min_content, around);
                rec.max_content = css_px_add(rec.max_content, around);
            }
            gt_contrib_push(g, rec);
        }
        f->items++;
        f->cursor = next;
    }
    return true;
}

bool grid_axis_sizing_done(const GridAxisSizing *g)
{
    DCHECK(g != NULL, "css-grid-1 §11.3 was asked about with no state");
    return g->sized;
}

void grid_axis_sizing_end(GridAxisSizing *g)
{
    DCHECK(g != NULL, "css-grid-1 §11.3's tracks were released with no state");
    while (g->nframes > 1) gt_frame_pop(g);
    layout_job_scratch_free(g->frames);
    g->frames = NULL;
    g->nframes = g->frames_cap = 0;
    if (g->vertical) sizing_context_leave(g->container, g->outer_ctx);
    layout_job_scratch_free(g->tracks);
    g->tracks = NULL;
    g->ntracks = g->capacity = 0;
    layout_job_scratch_free(g->contribs);
    g->contribs = NULL;
    g->ncontribs = g->contribs_cap = 0;
    grid_placement_free(&g->placement);
}

/* css-grid-1 §10.5 "Aligning the Grid: the justify-content and align-content properties" over the free space
   left after §11.8: the offset of the first track (`*lead`) and the extra space in each gutter (`*between`),
   which "is part of the gutter, and collapses with it" at a collapsed track. css-align-3 §4.3 "Distributed
   Alignment" spreads the space "between", "around" or "evenly" over the tracks that are not collapsed, and falls
   back to its default ("safe flow-start" for space-between, "safe center" for the other two) where it cannot;
   §4.4's `safe` aligns an overflowing grid "as if the alignment mode were flow-start", and with neither keyword
   the value is honoured. `normal` and `stretch` have stretched the `auto` tracks in §11.8 and keep the rest at
   the start. A content box this axis is not sized in (a min-/max-content constraint) has no free space. */
static void gt_alignment(const GridAxisSizing *g, CssPx *lead, CssPx *between)
{
    const char *name = g->vertical ? "align-content" : "justify-content";
    CssAlign a = css_computed_align(g->container, name);
    CssKeyword k = a.value;
    CssPx free_space;
    size_t t, kept = 0;
    char buf[160];

    *lead = *between = css_px(0.0);
    if (g->constraint != GRID_SIZING_AVAILABLE) return;
    free_space = css_px_sub(g->avail, gt_sum(g));
    for (t = 0; t < g->ntracks; t++)
        if (!g->tracks[t].collapsed) kept++;
    if (k == CSS_KEYWORD_LEFT || k == CSS_KEYWORD_RIGHT) {
        DCHECKF(!g->vertical, "`align-content: %s` is outside css-align-3 §5.2's grammar",
                k == CSS_KEYWORD_LEFT ? "left" : "right");
        if (!css_computed_keyword_is(g->container, "direction", CSS_KEYWORD_LTR))
            DFAILF("%s is a right-to-left grid container with `justify-content: left/right`, which css-align-3 "
                   "§4.2 maps onto its line-right or line-left edge. BUILD the right-to-left grid",
                   box_subject(g->container, buf, sizeof buf));
        k = k == CSS_KEYWORD_LEFT ? CSS_KEYWORD_START : CSS_KEYWORD_END;
    }
    if (k == CSS_KEYWORD_SPACE_BETWEEN) {
        if (kept > 1 && free_space.px > 0.0) { *between = css_px_scale(free_space, 1.0 / (double)(kept - 1)); return; }
        k = CSS_KEYWORD_START;
        a.overflow = CSS_KEYWORD_SAFE;
    } else if (k == CSS_KEYWORD_SPACE_AROUND || k == CSS_KEYWORD_SPACE_EVENLY) {
        if (kept > 0 && free_space.px > 0.0) {
            *between = css_px_scale(free_space, 1.0 / (double)(k == CSS_KEYWORD_SPACE_AROUND ? kept : kept + 1));
            *lead = k == CSS_KEYWORD_SPACE_AROUND ? css_px_scale(*between, 0.5) : *between;
            return;
        }
        k = CSS_KEYWORD_CENTER;
        a.overflow = CSS_KEYWORD_SAFE;
    }
    if (free_space.px < 0.0 && a.overflow == CSS_KEYWORD_SAFE) return;
    switch (k) {
    case CSS_KEYWORD_NORMAL:
    case CSS_KEYWORD_STRETCH:
    case CSS_KEYWORD_START:
    case CSS_KEYWORD_FLEX_START:
        return;
    case CSS_KEYWORD_END:
    case CSS_KEYWORD_FLEX_END:
        *lead = free_space;
        return;
    case CSS_KEYWORD_CENTER:
        *lead = css_px_scale(free_space, 0.5);
        return;
    default:
        DFAILF("%s is a grid container whose `%s` is a css-align-3 value §10.5 does not place here (a baseline "
               "content alignment). BUILD it", box_subject(g->container, buf, sizeof buf), name);
        return;
    }
}


/* ---- the axis as a layout question ---------------------------------------------------------------------- */

/* What LAYOUT_Q_GRID_AXIS answers (core/layout/layout_job.h): one axis of a container sized, as its readers
   take it. `offset[t]` is track `t`'s start from the grid's start, with §10.5's leading space and the widened
   gutters before it; `base[t]` its used size; `sum` §5.2's tracks and gutters. `items` are the grid items' nodes
   (core/layout/grid_placement.h) as grid_item_next answers them, each spanning `span[k]` tracks from `start[k]`. One block of the job's answer
   storage, laid out in the order the fields name. */
struct GridAxisAnswer {
    size_t                    ntracks, nitems;
    CssPx                     sum, gap;   /* `gap` the used gutter, a subgrid's own */
    const CssPx              *base, *offset;
    lxb_dom_node_t *const    *items;
    const size_t             *start, *span;
};

bool grid_axis_answer_same(const struct GridAxisAnswer *a, const struct GridAxisAnswer *b)
{
    size_t i;

    if (a->ntracks != b->ntracks || a->nitems != b->nitems || !layout_example_same(a->sum, b->sum)) return false;
    for (i = 0; i < a->ntracks; i++)
        if (!layout_example_same(a->base[i], b->base[i]) || !layout_example_same(a->offset[i], b->offset[i])) return false;
    for (i = 0; i < a->nitems; i++)
        if (!layout_node_same(a->items[i], b->items[i]) || a->start[i] != b->start[i] || a->span[i] != b->span[i]) return false;
    return true;
}

uint64_t grid_axis_answer_digest(uint64_t h, const struct GridAxisAnswer *a)
{
    size_t i;

    h = layout_digest_px(layout_digest_u64(layout_digest_u64(h, a->ntracks), a->nitems), a->sum);
    for (i = 0; i < a->ntracks; i++) h = layout_digest_px(layout_digest_px(h, a->base[i]), a->offset[i]);
    for (i = 0; i < a->nitems; i++)
        h = layout_digest_u64(layout_digest_u64(layout_digest_u64(h, (uintptr_t)a->items[i]), a->start[i]), a->span[i]);
    return h;
}

/* The question's parameter: the axis, the constraint and whether the grid is sized as if empty, never zero. */
static unsigned gt_code(bool vertical, GridSizingConstraint constraint, bool as_if_empty)
{
    return 1u + (as_if_empty ? 6u : 0u) + (vertical ? 3u : 0u) + (unsigned)constraint;
}

/* An answer of `ntracks` tracks, whose sizes the caller writes, and of `placement`'s items, in the current job's answer storage. */
static struct GridAxisAnswer *gt_answer_new(lxb_dom_element_t *container, bool vertical, bool as_if_empty, size_t ntracks,
                                            const GridPlacement *placement, CssPx **base, CssPx **offset)
{
    size_t bytes = sizeof(struct GridAxisAnswer) + 2 * ntracks * sizeof(CssPx) +
                   placement->n * (sizeof(lxb_dom_node_t *) + 2 * sizeof(size_t));
    struct GridAxisAnswer *a = layout_job_answer_storage(bytes);
    lxb_dom_node_t **items, *it, *c;
    size_t *start, *span, k = 0;

    *base = (CssPx *)(a + 1);
    *offset = *base + ntracks;
    items = (lxb_dom_node_t **)(*offset + ntracks);
    start = (size_t *)(items + placement->n);
    span = start + placement->n;
    /* The steps' own walk, so item `k` is placement cell `k`; an empty run placed none and reads no sequence. */
    c = as_if_empty ? NULL : flex_container_first_child(container);
    while ((it = grid_item_next(container, &c)) != NULL) {
        const GridCell *cell;

        DCHECKF(k < placement->n, "a grid axis met more items than its placement placed (%zu)", placement->n);
        cell = &placement->cells[k];
        items[k] = it;
        start[k] = vertical ? cell->row : cell->col;
        span[k] = vertical ? cell->rows : cell->cols;
        DCHECK(span[k] >= 1 && start[k] + span[k] <= ntracks, "a grid item was placed across tracks the axis does not have");
        k++;
    }
    DCHECKF(k == placement->n, "a grid axis placed %zu items and its walk met %zu", placement->n, k);
    a->ntracks = ntracks;
    a->nitems = k;
    a->base = *base;
    a->offset = *offset;
    a->items = items;
    a->start = start;
    a->span = span;
    return a;
}

/* The finished run `g`, copied into the current job's answer storage. */
static const struct GridAxisAnswer *gt_answer_of(const GridAxisSizing *g)
{
    CssPx *base, *offset, lead, between, o;
    struct GridAxisAnswer *a = gt_answer_new(g->container, g->vertical, g->as_if_empty, g->ntracks, &g->placement, &base, &offset);

    DCHECK(g->sized, "a grid axis was memoized before its tracks were sized");
    gt_alignment(g, &lead, &between);
    o = lead;
    for (size_t t = 0; t < g->ntracks; t++) {
        base[t] = g->tracks[t].base;
        offset[t] = o;
        o = css_px_add(o, g->tracks[t].base);
        if (!g->tracks[t].collapsed) o = css_px_add(o, css_px_add(g->gap, between));
    }
    a->sum = gt_sum(g);
    a->gap = g->gap;
    return a;
}

static bool gt_axis_ask(lxb_dom_element_t *container, bool vertical, GridSizingConstraint constraint, bool as_if_empty,
                        const struct GridAxisAnswer **out);
static size_t gt_answer_item(const struct GridAxisAnswer *a, const lxb_dom_node_t *item);

/* css-grid-2 §9's tracks of `container`, a subgrid of `parent` on the axis: those of the parent's answer it spans, from its own
   content box, with the difference of the two gutters taken from both sides of each. */
static bool gt_subgrid_answer_ask(lxb_dom_element_t *container, lxb_dom_element_t *parent, bool vertical,
                                  const struct GridAxisAnswer **out)
{
    const struct GridAxisAnswer *up;
    struct GridAxisAnswer *a;
    GridPlacement placement;
    CssPx *base, *offset, edge[2], inner, gap;
    size_t k, n, at;

    if (!gt_axis_ask(parent, vertical, GRID_SIZING_AVAILABLE, false, &up) || !item_edges_ask(container)) return false;
    k = gt_answer_item(up, lxb_dom_interface_node(container));
    at = up->start[k];
    n = up->span[k];
    grid_subgrid_edges(container, vertical, false, edge);
    gap = gt_subgrid_gap(container, vertical, true, up->gap);
    inner = css_px_scale(css_px_sub(gap, up->gap), 0.5);
    grid_placement_run(container, false, false, &placement);
    a = gt_answer_new(container, vertical, false, n, &placement, &base, &offset);
    for (size_t t = 0; t < n; t++) {
        const CssPx before = t == 0 ? edge[0] : inner, after = t == n - 1 ? edge[1] : inner;

        base[t] = css_px_max(css_px_sub(up->base[at + t], css_px_add(before, after)), css_px(0.0));
        offset[t] = css_px_sub(css_px_add(css_px_sub(up->offset[at + t], up->offset[at]), before), edge[0]);
    }
    a->sum = css_px_add(offset[n - 1], base[n - 1]);
    a->gap = gap;
    grid_placement_free(&placement);
    *out = a;
    return true;
}

/* Named residual. Not covered: css-grid-1 §11.1 "Grid Sizing Algorithm" step 3, the columns resolved a second time where
   an item's min-content contribution changed over the sized rows, as one with a preferred aspect ratio does. Next: a
   second rows context in core/layout/layout_job.h holding the first round's row sizes, under which the columns are
   asked again, with step 4's rows after them. Absence shows as an item with an `aspect-ratio` beside a taller sibling
   as wide as its column's first round and not its row's height through the ratio. */
bool grid_track_question_run(LayoutQuestion q, LayoutAnswer *a)
{
    GridAxisSizing g;
    bool vertical, as_if_empty;
    GridSizingConstraint constraint;
    CssPx avail;

    DCHECKF(q.kind == LAYOUT_Q_GRID_AXIS && q.element != NULL && q.code >= 1 && q.code <= 12,
            "a grid axis body was handed a question of kind %d with parameter %u", (int)q.kind, q.code);
    as_if_empty = q.code > 6;
    vertical = (q.code - 1) % 6 >= 3;
    constraint = (GridSizingConstraint)((q.code - 1) % 3);
    if (!as_if_empty && constraint == GRID_SIZING_AVAILABLE && grid_subgrid_parent(q.element, vertical) != NULL)
        return box_tree_children_style_ask(q.element) &&
               gt_subgrid_answer_ask(q.element, grid_subgrid_parent(q.element, vertical), vertical, &a->grid);
    /* css-grid-1 §8's placement, which the run begins with, reads every item's style, and §11.2's available
       grid space is the container's content box where it is definite (`grid_axis_sizing_begin`), whose width
       can be a shrink-to-fit over this grid's own intrinsic sizes; an indefinite height's percentage gap
       resolves against the max-content height (`gt_used_gap`). */
    if ((as_if_empty || box_tree_children_style_ask(q.element)) &&
        (constraint != GRID_SIZING_AVAILABLE ||
         (vertical && grid_explicit_tracks_height_is_indefinite(q.element)
              ? !gt_gap_has_percentage(q.element, true) ||
                    grid_container_max_content_block_size_ask(q.element, false, &avail)
              : used_value_content_ask(q.element, vertical, &avail)))) {
        grid_axis_sizing_begin(&g, q.element, vertical, constraint, as_if_empty);
        /* §11 sizes the columns before the rows, whose items are laid out at their used column widths; they are
           asked inside the row context, where those items' layout reads them. An empty run has no items. */
        if (!vertical || as_if_empty || grid_track_columns_ask(q.element))
            while (!grid_axis_sizing_done(&g))
                if (!grid_axis_sizing_step(&g)) break;
        if (grid_axis_sizing_done(&g)) {
            a->grid = gt_answer_of(&g);
            grid_axis_sizing_end(&g);
            return true;
        }
        grid_axis_sizing_end(&g);
    }
    return false;
}

/* The axis asked of the job: true with `*out` the memoized answer, or false ("not yet") with the question
   suspended for the caller's drive. */
static bool gt_axis_ask(lxb_dom_element_t *container, bool vertical, GridSizingConstraint constraint,
                        bool as_if_empty, const struct GridAxisAnswer **out)
{
    LayoutQuestion q = layout_question(LAYOUT_Q_GRID_AXIS, container,
                                       gt_code(vertical, constraint, as_if_empty));
    static const struct GridAxisAnswer NONE;
    LayoutAnswer a;

    LAYOUT_QUESTION_REPEAT_CHECK(q,
        "A grid axis's sizing asked for its own tracks: an item's contribution read a size only the tracks "
        "being sized answer. css-sizing-3 §5.2.1 makes such a percentage behave as auto in the contribution; "
        "fix it at the rule that re-enters, never by a limit.");
    if (!layout_job_ask(q, &a)) return false;
    /* A cycle's zero answer is a grid with no tracks (layout_job_ask). */
    *out = a.grid != NULL ? a.grid : &NONE;
    return true;
}

/* The axis read. The answer is the memo's and outlives the read. */
static const struct GridAxisAnswer *gt_axis(lxb_dom_element_t *container, bool vertical)
{
    const struct GridAxisAnswer *a;

    LAYOUT_READ(gt_axis_ask(container, vertical, GRID_SIZING_AVAILABLE, false, &a));
    return a;
}

/* `item`'s number among the answer's items. */
static size_t gt_answer_item(const struct GridAxisAnswer *a, const lxb_dom_node_t *item)
{
    size_t k;

    for (k = 0; k < a->nitems; k++)
        if (a->items[k] == item) return k;
    CHECK_FAIL("a grid area was read for a node that names none of the grid container's items");
    return 0;
}

/* `item`'s area's start, and its extent from its first track's start to its last track's end, so the gutters
   between them carry §10.5's distributed space ("the spanning item's grid area is increased to accommodate
   the extra space assigned to the gutters due to alignment"). Both are zero in a grid with no tracks. */
static CssPx gt_area_start(const struct GridAxisAnswer *a, const lxb_dom_node_t *item)
{
    return a->nitems == 0 ? css_px(0.0) : a->offset[a->start[gt_answer_item(a, item)]];
}

static CssPx gt_area_extent(const struct GridAxisAnswer *a, const lxb_dom_node_t *item)
{
    size_t k, last;

    if (a->nitems == 0) return css_px(0.0);
    k = gt_answer_item(a, item);
    last = a->start[k] + a->span[k] - 1;
    return css_px_sub(css_px_add(a->offset[last], a->base[last]), a->offset[a->start[k]]);
}

void grid_track_placement(lxb_dom_element_t *container, GridPlacement *out)
{
    DCHECK(container != NULL && out != NULL, "a grid's placement was asked for with no container or no out");
    grid_placement_run(container, false, false, out);
}

void grid_item_tracks(lxb_dom_element_t *container, lxb_dom_element_t *item, bool vertical, bool *intrinsic, size_t *at,
                      size_t *span)
{
    LayoutAnswer a;

    if (layout_job_peek(layout_question(LAYOUT_Q_GRID_AXIS, container, gt_code(vertical, GRID_SIZING_AVAILABLE, false)), &a) &&
        a.grid != NULL) {
        const size_t k = gt_answer_item(a.grid, lxb_dom_interface_node(item));

        *intrinsic = false;
        *at = a.grid->start[k];
        *span = a.grid->span[k];
    } else {
        const size_t k = gt_item_index(container, item);
        GridPlacement p;

        grid_placement_run(container, *intrinsic, false, &p);
        DCHECK(k < p.n, "a grid item's tracks were asked for an item its container's placement did not place");
        *at = vertical ? p.cells[k].row : p.cells[k].col;
        *span = vertical ? p.cells[k].rows : p.cells[k].cols;
        grid_placement_free(&p);
    }
}

bool grid_track_columns_ask(lxb_dom_element_t *container)
{
    const struct GridAxisAnswer *a;

    return gt_axis_ask(container, false, GRID_SIZING_AVAILABLE, false, &a);
}

CssPx grid_item_area_inline_size(lxb_dom_element_t *container, lxb_dom_node_t *item)
{
    DCHECK(item != NULL, "a grid area's inline size was asked for no item");
    return gt_area_extent(gt_axis(container, false), item);
}

CssPx grid_item_area_block_size(lxb_dom_element_t *container, lxb_dom_node_t *item)
{
    char buf[160], cbuf[160];

    DCHECK(item != NULL, "a grid area's block size was asked for no item");
    DCHECKF(!sizing_context_has(container),
            "%s's grid area block size was asked while %s's rows are being sized, which is the size those rows "
            "compute; css-sizing-3 §5.2.1 makes a percentage cyclic through it behave as auto there, which "
            "used_value.c's grid area arms answer before asking",
            box_subject_node(item, buf, sizeof buf), box_subject(container, cbuf, sizeof cbuf));
    return gt_area_extent(gt_axis(container, true), item);
}

bool grid_item_area_origin_ask(lxb_dom_element_t *container, lxb_dom_node_t *item, CssPx *x, CssPx *y)
{
    const struct GridAxisAnswer *c, *r;

    DCHECK(item != NULL && x != NULL && y != NULL, "a grid area's origin was asked for with nowhere to put it");
    if (!gt_axis_ask(container, false, GRID_SIZING_AVAILABLE, false, &c)) return false;
    if (!gt_axis_ask(container, true, GRID_SIZING_AVAILABLE, false, &r)) return false;
    *x = gt_area_start(c, item);
    *y = gt_area_start(r, item);
    return true;
}

bool grid_item_area_extents_ask(lxb_dom_element_t *container, lxb_dom_node_t *item, CssPx *w, CssPx *h)
{
    const struct GridAxisAnswer *c, *r;

    DCHECK(item != NULL && w != NULL && h != NULL, "a grid area's extents were asked for with nowhere to put them");
    DCHECK(!sizing_context_has(container),
           "a grid area's block extent was asked while its container's rows are being sized, which is the size "
           "those rows compute");
    if (!gt_axis_ask(container, false, GRID_SIZING_AVAILABLE, false, &c)) return false;
    if (!gt_axis_ask(container, true, GRID_SIZING_AVAILABLE, false, &r)) return false;
    *w = gt_area_extent(c, item);
    *h = gt_area_extent(r, item);
    return true;
}

bool grid_track_sizes_ask(lxb_dom_element_t *container, bool vertical, const CssPx **sizes, size_t *n)
{
    const struct GridAxisAnswer *a;

    DCHECK(sizes != NULL && n != NULL, "a grid's track sizes were asked for with nowhere to put them");
    if (!gt_axis_ask(container, vertical, GRID_SIZING_AVAILABLE, false, &a)) return false;
    *sizes = a->base;
    *n = a->ntracks;
    return true;
}

void grid_track_sizes(lxb_dom_element_t *container, bool vertical, const CssPx **sizes, size_t *n)
{
    LAYOUT_READ(grid_track_sizes_ask(container, vertical, sizes, n));
}

bool grid_container_tracks_ask(lxb_dom_element_t *container, bool vertical, CssPx *lo, CssPx *hi)
{
    const struct GridAxisAnswer *a;

    if (!gt_axis_ask(container, vertical, GRID_SIZING_AVAILABLE, false, &a)) return false;
    *lo = *hi = css_px(0.0);
    for (size_t k = 0; k < a->ntracks; k++) {
        const CssPx end = css_px_add(a->offset[k], a->base[k]);

        *lo = k == 0 ? a->offset[k] : css_px_min(*lo, a->offset[k]);
        *hi = k == 0 ? end : css_px_max(*hi, end);
    }
    return true;
}

bool grid_container_max_content_block_size_ask(lxb_dom_element_t *container, bool as_if_empty, CssPx *out)
{
    const struct GridAxisAnswer *a;

    DCHECK(out != NULL, "a grid container's max-content block size was asked for with nowhere to put it");
    if (!gt_axis_ask(container, true, GRID_SIZING_MAX_CONTENT, as_if_empty, &a)) return false;
    *out = a->sum;
    return true;
}

bool grid_container_inline_sizes_ask(lxb_dom_element_t *container, bool as_if_empty, CssPx *min_content,
                                     CssPx *max_content)
{
    const struct GridAxisAnswer *mn, *mx;

    DCHECK(min_content != NULL && max_content != NULL,
           "a grid container's intrinsic inline sizes were asked for with nowhere to put them");
    if (!gt_axis_ask(container, false, GRID_SIZING_MIN_CONTENT, as_if_empty, &mn)) return false;
    if (!gt_axis_ask(container, false, GRID_SIZING_MAX_CONTENT, as_if_empty, &mx)) return false;
    *min_content = mn->sum;
    *max_content = mx->sum;
    return true;
}

bool grid_item_track_min_is_auto(lxb_dom_element_t *container, lxb_dom_element_t *item, bool vertical)
{
    GridExplicitTracks ex;
    CssGridTrackList auto_list;
    GridPlacement p;
    size_t k = gt_item_index(container, item), start, span, t;
    bool autoish = false, flex = false;

    grid_track_placement(container, &p);
    DCHECK(k < p.n, "a grid item's tracks were asked for an item its container's placement did not place");
    start = vertical ? p.cells[k].row : p.cells[k].col;
    span = vertical ? p.cells[k].rows : p.cells[k].cols;
    grid_placement_free(&p);
    (void)grid_explicit_tracks(container, vertical, false, &ex);
    css_computed_grid_auto_tracks(container, vertical ? "grid-auto-rows" : "grid-auto-columns", &auto_list);
    for (t = start; t < start + span; t++) {
        const CssGridTrackSize *size = grid_track_size_at(&ex, &auto_list, t);

        if (size->min.kind == CSS_GRID_BREADTH_AUTO) autoish = true;
        if (size->max.kind == CSS_GRID_BREADTH_FLEX) flex = true;
    }
    grid_explicit_tracks_free(&ex);
    css_grid_track_list_free(&auto_list);
    return autoish && !(span > 1 && flex);
}

/* `len`, of a track's maximum or a gutter, against the container's size on the axis at layout; false for a percentage of
   an indefinite height, which "must be treated as auto" (§7.2.1). */
static bool gt_length_at_layout(lxb_dom_element_t *container, bool vertical, CssLength len, CssPx *out)
{
    if (len.kind == CSS_LENGTH_ABSOLUTE) {
        *out = len.px;
        return true;
    }
    if (vertical && grid_explicit_tracks_height_is_indefinite(container)) return false;
    *out = css_px_max(css_length_resolve_pct(len, used_value_content_px(container, vertical)), css_px(0.0));
    return true;
}

bool grid_item_area_fixed_max(lxb_dom_element_t *container, lxb_dom_element_t *item, bool vertical, CssPx *out)
{
    GridExplicitTracks ex;
    CssGridTrackList auto_list;
    GridPlacement p;
    CssLength gap;
    CssPx sum = css_px(0.0), px;
    size_t k = gt_item_index(container, item), start, span, t;
    bool fixed = true;

    grid_track_placement(container, &p);
    DCHECK(k < p.n, "a grid item's tracks were asked for an item its container's placement did not place");
    start = vertical ? p.cells[k].row : p.cells[k].col;
    span = vertical ? p.cells[k].rows : p.cells[k].cols;
    grid_placement_free(&p);
    (void)grid_explicit_tracks(container, vertical, false, &ex);
    css_computed_grid_auto_tracks(container, vertical ? "grid-auto-rows" : "grid-auto-columns", &auto_list);
    for (t = start; fixed && t < start + span; t++) {
        const CssGridTrackSize *size = grid_track_size_at(&ex, &auto_list, t);

        fixed = size->max.kind == CSS_GRID_BREADTH_LENGTH && gt_length_at_layout(container, vertical, size->max.length, &px);
        if (fixed) sum = css_px_add(sum, px);
    }
    grid_explicit_tracks_free(&ex);
    css_grid_track_list_free(&auto_list);
    if (!fixed) return false;
    if (span > 1 && css_computed_gap(container, vertical, &gap) && gt_length_at_layout(container, vertical, gap, &px))
        sum = css_px_add(sum, css_px_scale(px, (double)(span - 1)));
    *out = sum;
    return true;
}

CssPx grid_item_content_size_suggestion_inline(lxb_dom_element_t *container, lxb_dom_element_t *item)
{
    CssPx area_max;

    DCHECK(item != NULL && box_tree_parent(box_tree_child_of_node(lxb_dom_interface_node(item))) == container,
           "a content size suggestion was asked for an element that is not a box-tree child of the grid "
           "container named");
    DCHECK(!scroll_container_is(item), "css-grid-1 §6.6 gives a scroll container no content-based minimum");
    return gt_content_size_suggestion(item, grid_item_area_fixed_max(container, item, false, &area_max) ? &area_max : NULL);
}
