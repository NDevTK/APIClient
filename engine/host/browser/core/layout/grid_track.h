/* css-grid-1 §11.3 "Track Sizing Algorithm" over a grid container's columns and rows, and the grid area each
 * item is placed in, which css-grid-1 §3.3 "Grid Areas" makes the item's containing block: "A grid item's grid
 * area forms the containing block into which it is laid out."
 *
 * Each axis is a step machine in the line fill's shape (core/layout/text_run.h's TextRunFill): one step folds
 * one grid item's contribution into its track, and the item's step asks its measurement first, so a resting
 * drive can stop at any item and the next activation continues at the same one with the measurement held.
 * The track arithmetic after the last item is a constant step. Columns are sized before rows (css-grid-1 §11
 * "Grid Layout Algorithm"), so a row's item contributes at its used column width. A sized axis is a layout job
 * question (core/layout/layout_job.h's LAYOUT_Q_GRID_AXIS), keyed by the container, the axis, the constraint
 * and css-contain-2's sizing as if empty: the job's drive runs the steps once and memoizes the tracks, and
 * every reader asks the memo. An `_ask` reader returns "not yet" with the question suspended; the other readers are drives over the ask. */
/* Named residual. Not covered: a percentage gutter without a definite available grid space, content alignment that
 * moves a track, and every grid property but `display`, the two track lists (core/css/css_grid_track_list.h's
 * residual covers their grammar), `grid-template-areas`, `grid-auto-rows` and `grid-auto-columns`, the gaps,
 * `grid-auto-flow` and the placement properties (core/layout/grid_placement.h's covers them). Next diff builds: a
 * percentage gutter under an intrinsic size, resolved against zero for the contributions and against the content
 * box for the layout (CSS Gaps 1 §2.3). How its absence would show: a page's grid aborting at grid_track.c's
 * refusal of a percentage gap. */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_GRID_TRACK_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_GRID_TRACK_H

#include <stdbool.h>
#include <stddef.h>

#include <lexbor/dom/dom.h>

#include "core/css/css_grid_track_list.h"
#include "core/css/css_length.h"
#include "core/layout/sizing_context.h"
#include "core/layout/box_tree.h"
#include "core/layout/grid_placement.h"
#include "core/layout/layout_question.h"

/* What an axis is sized under: the available grid space (§11.2), or a min-content or max-content constraint
   (css-sizing-3 §2.1 "Auto Box Sizes"), under which §11.6's free space is zero or infinite. */
typedef enum {
    GRID_SIZING_AVAILABLE = 0,
    GRID_SIZING_MIN_CONTENT,
    GRID_SIZING_MAX_CONTENT
} GridSizingConstraint;

/* One track. `min` and `max` are its sizing functions (css_grid_track_list.h) with each percentage resolved
   against the available grid space or, with none, treated as `auto` (§7.2.1 "Track Sizes"): a
   `CSS_GRID_BREADTH_LENGTH` min or max is the length in `min_fixed` or `max_fixed`, and a `fit-content()` max's
   limit is in `max_fixed`. `flex` is a flexible max's factor. `base` and `growth` are §11.4's base size and
   growth limit, `growth_inf` while the limit is infinite; `growable` is §11.5's "infinitely growable" mark,
   held between two of its steps. */
typedef struct {
    CssGridBreadthKind min, max;
    CssPx              min_fixed, max_fixed;
    double             flex;
    CssPx              base, growth;
    bool               growth_inf, growable;
    bool               collapsed;   /* an empty `auto-fit` track (§7.2.3.2), sized 0px with its gutters collapsed */
} GridTrack;

/* One item's §11.5 contributions on the axis, over the `span` tracks from `start`: its minimum contribution,
   and its min-content and max-content contributions. Under a min-/max-content constraint the minimum
   contribution is measured only where §11.5's limited contributions read it (every spanned track has a fixed
   max), and is the min-content contribution elsewhere. */
typedef struct {
    size_t start, span;
    CssPx  minimum, min_content, max_content;
} GridContribution;

/* A container whose items a run is folding: its own, or a subgrid's in it, which lies over the tracks from `at`. An item at the
   subgrid's start or end edge has `edge` around it more, and `inner` elsewhere: half of what the subgrid's gutters are wider than
   the run's (css-grid-2 §9). */
typedef struct {
    lxb_dom_element_t *container;
    lxb_dom_node_t    *cursor;      /* the child asked next (flex_item.h); NULL past the last */
    GridPlacement      placement;   /* a subgrid's; the run's own for the first */
    size_t             items, at, span;
    CssPx              edge[2], inner, gap;
    SizingContext      outer_ctx;
} GridAxisFrame;

/* One run of §11.3 over one axis of `container`. `placement` is §8.5's area for every item. `tracks` holds the
   explicit tracks then the implicit ones, `contribs` the items that span a track with an intrinsic or flexible
   sizing function, those of the subgrids on the axis among them. All three are owned and released by `grid_axis_sizing_end`. A row run holds the layout
   job's sizing context of `container` (core/layout/sizing_context.h) from begin to end; `outer_ctx` is the
   context it restores. */
typedef struct {
    lxb_dom_element_t   *container;
    bool                 vertical;
    GridSizingConstraint constraint;
    bool                 as_if_empty;   /* css-contain-2 §3.1's sizing as if empty: no item is placed */
    bool                 items_done, sized;
    GridPlacement        placement;
    GridAxisFrame       *frames;        /* the subgrids the walk is in, below the container's own; owned */
    size_t               nframes, frames_cap;
    GridTrack           *tracks;
    size_t               ntracks, capacity;
    GridContribution    *contribs;
    size_t               ncontribs, contribs_cap;
    CssPx                avail;
    /* A row run of an indefinite height with a definite `min-height` or `max-height`: the inner height at that limit, which
       css-grid-1 §11.7 and §11.8 size against where the free space is indefinite. */
    bool                 min_definite, max_definite;
    CssPx                min_avail, max_avail;
    CssPx                gap;   /* the used gutter between two adjacent tracks (css-grid-1 §10.1) */
    SizingContext        outer_ctx;
} GridAxisSizing;

/* Begin §11.3 over `container`'s columns (`vertical` false) or rows. `container` must generate a grid
   container box. A row run whose container's
   height is indefinite is sized under a max-content constraint whatever `constraint` says. `as_if_empty` sizes
   the explicit grid with no items, under a min- or max-content constraint only (asserted). */
void grid_axis_sizing_begin(GridAxisSizing *g, lxb_dom_element_t *container, bool vertical,
                            GridSizingConstraint constraint, bool as_if_empty);
/* One step: fold the next grid item, or, after the last, size the tracks. False is "not yet": the item's
   measurement is not ready under a resting drive, and the same step is retried. */
bool grid_axis_sizing_step(GridAxisSizing *g);
bool grid_axis_sizing_done(const GridAxisSizing *g);
void grid_axis_sizing_end(GridAxisSizing *g);

/* The body of LAYOUT_Q_GRID_AXIS (core/layout/layout_job.h's LayoutBody): every step of §11.3 from the first, its
   items' finished measurements served. */
bool grid_track_question_run(LayoutQuestion q, LayoutAnswer *a);

/* The tracks `item` of `container` spans on one axis: `*span` from `*at`. `*intrinsic` is the run's that asks
   (grid_explicit_tracks), and false where the container's tracks were laid out before it. */
void grid_item_tracks(lxb_dom_element_t *container, lxb_dom_element_t *item, bool vertical, bool *intrinsic, size_t *at,
                      size_t *span);

/* §8.5's placement of `container`'s items over its explicit grid (core/layout/grid_placement.h), owned by the
   caller and released with `grid_placement_free`. */
void grid_track_placement(lxb_dom_element_t *container, GridPlacement *out);
/* Whether `container`'s columns are sized: true when the job's memo holds them, else false ("not yet") with
   the question suspended. */
bool grid_track_columns_ask(lxb_dom_element_t *container);
/* The inline size of `item`'s grid area in `container`, a content-box extent in CSS pixels: the sum of the
   used sizes of the columns it spans. `item` must name a grid item of `container` (grid_placement.h, checked). A drive over the
   columns' ask: under a resting job the ask must have been answered first, since its drive may take no body. */
CssPx grid_item_area_inline_size(lxb_dom_element_t *container, lxb_dom_node_t *item);
/* The block size of `item`'s grid area: the sum of the rows it spans. Same contract. */
CssPx grid_item_area_block_size(lxb_dom_element_t *container, lxb_dom_node_t *item);
/* The offset of `item`'s grid area from `container`'s content-box origin, in CSS pixels on each axis. False
   is "not yet". Refuses, by name, a content alignment (css-grid-1 §10.5 "Aligning the Grid") that would move
   a track. */
bool grid_item_area_origin_ask(lxb_dom_element_t *container, lxb_dom_node_t *item, CssPx *x, CssPx *y);
/* The two area extents above, asked under a step machine's resting drive: false is "not yet". */
bool grid_item_area_extents_ask(lxb_dom_element_t *container, lxb_dom_node_t *item, CssPx *w, CssPx *h);
/* Every track's used size on the axis, `*n` of them at `*sizes` in line order, a collapsed one 0px: the job's memo's, so
   they outlive the read. The ask is false for "not yet". */
bool grid_track_sizes_ask(lxb_dom_element_t *container, bool vertical, const CssPx **sizes, size_t *n);
void grid_track_sizes(lxb_dom_element_t *container, bool vertical, const CssPx **sizes, size_t *n);
/* The two edges of all the tracks together on the axis, from `container`'s content-box origin; both zero without tracks. False
   is "not yet". */
bool grid_container_tracks_ask(lxb_dom_element_t *container, bool vertical, CssPx *lo, CssPx *hi);
/* css-grid-1 §5.2 "Sizing Grid Containers"' max-content block size of `container`, a content-box extent: the
   sum of its row sizes under a max-content constraint. False is "not yet". `as_if_empty` is css-contain-2 §3.1
   "Size Containment"'s sizing as if empty: the explicit rows and gutters, no items. */
bool grid_container_max_content_block_size_ask(lxb_dom_element_t *container, bool as_if_empty, CssPx *out);
/* §5.2's min-content and max-content inline sizes of `container`: "the sum of the grid container's track sizes
   (including gutters) in the appropriate axis, when the grid is sized under a max-content constraint
   (min-content constraint)". Content-box extents. False is "not yet". `as_if_empty` is css-contain-2 §3.2
   "Inline-Size Containment"'s "as if the element had no content": the explicit tracks and gutters, no items. */
bool grid_container_inline_sizes_ask(lxb_dom_element_t *container, bool as_if_empty, CssPx *min_content,
                                     CssPx *max_content);

/* §6.6 "Automatic Minimum Size of Grid Items"' track conditions for `item` on one axis: it "spans at least one
   track in that axis whose min track sizing function is auto" (`auto` and a bare `<flex>`, not a length), and
   "if it spans more than one track in that axis, none of those tracks are flexible". */
bool grid_item_track_min_is_auto(lxb_dom_element_t *container, lxb_dom_element_t *item, bool vertical);
/* §6.6's grid area maximum size for `item` at layout, the fixed maxima of the tracks it spans on the axis and the gutters
   between them; false where one of them has none. */
bool grid_item_area_fixed_max(lxb_dom_element_t *container, lxb_dom_element_t *item, bool vertical, CssPx *out);
/* css-grid-1 §6.6's content size suggestion for `item`'s width: its min-content size, clamped by a definite
   `max-width` and, where every column it spans has a fixed max, by the stretch fit into their sum, as a
   content-box extent in CSS pixels. `item` must be a grid item of `container` and not a
   scroll container (§6.6's first condition, which is the caller's). A replaced item, whose suggestion is
   §6.6's transferred one, is refused by name. */
CssPx grid_item_content_size_suggestion_inline(lxb_dom_element_t *container, lxb_dom_element_t *item);

struct GridAxisAnswer;
/* Whether two answers of LAYOUT_Q_GRID_AXIS are one (core/layout/layout_question.h's layout_answer_same). */
bool grid_axis_answer_same(const struct GridAxisAnswer *a, const struct GridAxisAnswer *b);
uint64_t grid_axis_answer_digest(uint64_t h, const struct GridAxisAnswer *a);

#endif
