/* CSSOM VIEW §2 "Terminology"'s SCROLLING AREA, for an element. See scrolling_area.h for why the term is a
   component, for the shape §2's four-row table shares, and for why an extent cannot stand in for it. */
#include <math.h>
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/dom/dom.h>

#include "check.h"
#include "core/display_lock/display_lock.h"
#include "core/dom/flat_tree.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_length.h"
#include "core/css/css_style_declaration.h"
#include "core/css/css_transform.h"
#include "core/css/css_transform_matrix.h"
#include "core/dom/document.h"
#include "core/dom/element_view.h"
#include "core/layout/block_flow.h"
#include "core/layout/box_subject.h"
#include "core/layout/box_tree.h"
#include "core/layout/containment.h"
#include "core/layout/flex_item.h"
#include "core/layout/flex_line.h"
#include "core/layout/flex_position.h"
#include "core/layout/flow_position.h"
#include "core/layout/grid_anonymous_item.h"
#include "core/layout/grid_placement.h"
#include "core/layout/grid_track.h"
#include "core/layout/line_box.h"
#include "core/layout/replaced_element.h"
#include "core/layout/scroll_container.h"
#include "core/layout/scrolling_area.h"
#include "core/frame/viewport.h"
#include "core/layout/used_value.h"
#include "core/layout/layout_cost.h"
#include "core/layout/layout_job.h"
#include "core/layout/scroll_bars.h"
#include "core/layout/sticky_position.h"
#include "core/timing/thread_work.h"

/* The subject of a crash in this file is the box being folded, never the element asked about: one scrollWidth measures every box
   of a subtree, for the viewport's every box in the document, and a frame list names only the member that asked. Its spelling is
   core/layout/box_subject.h's. `replaced_element_of` is reached from no message here: it refuses an `embed`, a `video` and
   others by name, which would report that component's gap for this one's. */

/* CSS 2.1 §9.2.1 "Block-level elements and block boxes"' BLOCK CONTAINER BOX, for this file's one caller of it
   — core/layout/block_flow.h owns the list and is asked, so the two cannot disagree about whether an
   `inline-block` is one. It is a separate question from `block_flow_establishes_inline_context`, which is that
   list AND §9.4.2's own condition over the child list: a MIXED container answers FALSE there and TRUE here,
   and telling those apart is exactly what the text-run check below needs. */
static bool sa_is_block_container(lxb_dom_element_t *el)
{
    return block_flow_display_is_block_container(css_computed_display(el));
}

/* §2's OVERFLOW DIRECTIONS, reduced to the one bit each axis needs: does the ENDING edge of the scrolling area
   sit at the larger coordinate on this axis. "A scrolling box of a viewport or element has two overflow
   directions, which are the block-end and inline-end directions for that viewport or element", and
   css-writing-modes-4 §6.2 "Flow-relative Directions" derives those: block-end is "the side opposite
   block-start", which in `horizontal-tb` mode is the physical bottom, and inline-end is "the side opposite
   start" — the line-right side for a used `direction` of `ltr` and the line-left side for `rtl`.
   ONE PROPERTY DECIDES EACH AXIS HERE, and that is a fact about `horizontal-tb` rather than a general rule:
   the block axis is the vertical one and the inline axis the horizontal one only in a horizontal writing mode,
   which is why the assertion below is what lets this function take the axis rather than the abstract
   dimension. §6.2 states the split in so many words — "while determining the block-start and block-end sides
   of a box depends only on the writing-mode property, determining the inline-start and inline-end sides of a
   box depends not only on the writing-mode property but also the direction property". */
bool scrolling_area_ending_edge_at_higher_coordinate(lxb_dom_element_t *el, bool vertical)
{
    bool horizontal_tb = css_computed_keyword_is(el, "writing-mode", CSS_KEYWORD_HORIZONTAL_TB);
    char nbuf[160], vbuf[64];

    DCHECKF(horizontal_tb,
           "%s, computed `writing-mode` `%s`: "
           "CSSOM VIEW §2's overflow directions were mapped onto the physical axes for a box whose computed "
           "`writing-mode` is not `horizontal-tb`, where the block axis is not the vertical one. The element's "
           "own box was placed by core/layout/flow_position.c, which crashes for exactly that value before any "
           "coordinate exists to measure — so this element has a position and a writing mode that disagree, and "
           "the two tests have come apart",
           box_subject(el, nbuf, sizeof nbuf), box_subject_computed(el, "writing-mode", vbuf, sizeof vbuf));
    if (vertical) return true;   /* block-end is downward in every horizontal writing mode */
    /* inline-end is the line-right side for a used `direction` of `ltr` and the line-left side for `rtl`, the
       row's two keywords. */
    return css_computed_keyword_is(el, "direction", CSS_KEYWORD_LTR);
}

/* Whether `d` is out of flow by its `position`, and so may be placed against a box above the walk root. */
static bool sa_is_out_of_flow(lxb_dom_element_t *d)
{
    return css_computed_keyword_is(d, "position", CSS_KEYWORD_ABSOLUTE) || css_computed_keyword_is(d, "position", CSS_KEYWORD_FIXED);
}

/* §2's "excluding boxes that have an ancestor of the element as their containing block". A box laid out
   against a rectangle that belongs to an ANCESTOR of this element does not move when this element scrolls, so
   it is not in this element's scrolling area however deep in the tree it sits — an absolutely positioned
   descendant whose nearest positioned ancestor is above `el` is the case the sentence is written for. CSS 2.1
   §10.1's four cases are core/layout/used_value.h's and are asked, never re-derived here.
   The viewport has no ancestor and no such clause. */
static bool sa_excluded(lxb_dom_element_t *el, lxb_dom_element_t *descendant)
{
    lxb_dom_element_t *cb;
    const lxb_dom_node_t *cbn, *a;

    /* A box the viewport holds does not move when this element scrolls. */
    if (used_value_fixed_to_viewport(descendant)) return true;
    if (!sa_is_out_of_flow(descendant)) return false;
    cb = used_value_containing_block_link(descendant).element;
    /* §10.1's initial containing block, the root element's and that of an absolutely positioned box with no
       positioned ancestor, is no element's box, so §2's clause neither includes nor excludes a box laid out
       against it in its own words. §2's table does: the viewport's scrolling area is built out of "the initial
       containing block" itself, so such a box does not move when this element scrolls and is in the viewport's
       area instead. It is excluded here, as user agents exclude it. */
    if (cb == NULL) return true;
    cbn = lxb_dom_interface_node(cb);
    /* An ANCESTOR of the element, which is strictly above it: a box whose containing block is the ELEMENT
       ITSELF is in the scrolling area, so the walk starts at the element's parent. */
    for (a = flat_tree_parent(lxb_dom_interface_node(el)); a != NULL; a = flat_tree_parent(a))
        if (a == cbn) return true;
    return false;
}

/* Whether `el` is CSS 2.2 §10.3.1's and §10.6.1's non-replaced inline box, which has no width and height and is a set of border
   boxes, one a line, where every other box is one placed rectangle. */
static bool sa_is_non_replaced_inline(lxb_dom_element_t *el)
{
    return css_computed_display_is(el, CSS_KEYWORD_INLINE) && !replaced_element_of(el).replaced;
}

static bool sa_is_grid_container(lxb_dom_element_t *el)
{
    return css_computed_display_is(el, CSS_KEYWORD_GRID) || css_computed_display_is(el, CSS_KEYWORD_INLINE_GRID);
}

/* A coordinate folded into the extreme on the ending side: §3.3's scrollable overflow, and with `in_flow` what the scroll
   container's own padding follows (sa_walk_extent). */
static void sa_fold_edge(ScrollingAreaWalk *w, CssPx lo, CssPx hi, bool in_flow)
{
    if (!w->has) w->best = w->ending_at_hi ? hi : lo;
    else         w->best = w->ending_at_hi ? css_px_max(w->best, hi) : css_px_min(w->best, lo);
    w->has = true;
    if (in_flow && w->pads) w->inner = w->ending_at_hi ? css_px_max(w->inner, hi) : css_px_min(w->inner, lo);
}

/* A box with no area reaches nowhere, but where its container's own padding follows it. */
static void sa_fold_rect(ScrollingAreaWalk *w, const CssPx r[4], bool in_flow)
{
    if (r[2].px <= 0.0 || r[3].px <= 0.0) {
        const CssPx best = w->best;
        const bool has = w->has;

        if (in_flow) sa_fold_edge(w, r[w->vertical], css_px_add(r[w->vertical], r[2 + w->vertical]), true);
        w->best = best;
        w->has = has;
        return;
    }
    sa_fold_edge(w, r[w->vertical], css_px_add(r[w->vertical], r[2 + w->vertical]), in_flow);
}

/* The box whose corner the walk's coordinates are from: the element, or for the viewport the initial containing block. */
static lxb_dom_element_t *sa_frame(const ScrollingAreaWalk *w) { return w->viewport ? NULL : w->root; }

/* The border box of `d`, a table's with its captions, as x, y, width and height. */
static bool sa_border_box_ask(const ScrollingAreaWalk *w, lxb_dom_element_t *d, CssPx r[4])
{
    FlowPoint o;
    CssPx captions, px;

    if (!flow_origin_within_ask(d, sa_frame(w), &o) || !used_value_border_edge_ask(d, false, &px) ||
        !used_value_border_edge_ask(d, true, &px) || !block_flow_table_captions_height_ask(d, &captions))
        return false;
    r[0] = o.x;
    r[1] = o.y;
    r[2] = used_value_border_edge_px(d, false);
    r[3] = css_px_add(used_value_border_edge_px(d, true), captions);
    return true;
}

bool scrolling_area_reach_ask(lxb_dom_element_t *d, bool vertical, bool hi, ScrollingAreaReach *out)
{
    const LayoutQuestion q = layout_question(LAYOUT_Q_OVERFLOW_REACH, d, 1u + (vertical ? 1u : 0u) + (hi ? 2u : 0u));
    LayoutAnswer a;

    LAYOUT_QUESTION_REPEAT_CHECK(q,
        "How far a box's content reaches was asked in that content: a box is in what holds it once, by its containing block "
        "(CSS 2.1 §10.1). Fix it at the walk that listed one twice.");
    if (!layout_job_ask(q, &a)) return false;
    *out = a.reach;
    return true;
}

/* A transformed box and everything that reaches out of it, folded in where its transform puts the rectangle they make: §3.3's
   "accounting for transforms by projecting each box onto the plane of the element that establishes its 3D rendering context",
   over the scrollable overflow rectangle, which is one "in its box's own coordinate system". It is the containing block of all
   that is inside it, so nothing in it is left for the walk around it. */
static bool sa_transformed_fold(ScrollingAreaWalk *w, lxb_dom_element_t *d)
{
    CssPx r[4], lo, hi;
    CssTransformMatrix m;
    ScrollingAreaReach reach;

    if (!sa_border_box_ask(w, d, r) || !css_transform_matrix_own_ask(d, sa_frame(w), &m)) return false;
    for (int a = 0; a < 2; a++) {
        if (replaced_element_is(d) || containment_layout(d) || scroll_container_content_clip_axis_is(d, a == 1)) continue;
        if (!scrolling_area_reach_ask(d, a == 1, false, &reach)) return false;
        w->apart = w->apart || reach.apart;
        lo = reach.has ? css_px_min(css_px(0.0), reach.at) : css_px(0.0);
        if (!scrolling_area_reach_ask(d, a == 1, true, &reach)) return false;
        hi = reach.has ? css_px_max(r[2 + a], reach.at) : r[2 + a];
        r[a] = css_px_add(r[a], lo);
        r[2 + a] = css_px_sub(hi, lo);
    }
    css_transform_matrix_map_rect(m, r);
    sa_fold_rect(w, r, false);
    return true;
}

static bool sa_is_transformed(lxb_dom_element_t *d)
{
    return css_transform_is_transformed(d) && css_transform_is_transformable(d);
}

/* Whether `d` is laid out in normal flow, or floated, directly in the walk root, a scroll container: a box whose margin edge
   the container's end padding follows. A box on a line is there with its line, and sa_seed_in_flow has the rest. */
static bool sa_in_flow_child(const ScrollingAreaWalk *w, lxb_dom_element_t *d)
{
    CssDisplay disp = css_computed_display(d);

    return w->pads && box_tree_parent(box_tree_child_of_node(lxb_dom_interface_node(d))) == w->root &&
           !css_computed_keyword_is(d, "position", CSS_KEYWORD_ABSOLUTE) &&
           !css_computed_keyword_is(d, "position", CSS_KEYWORD_FIXED) &&
           (disp.kind != CSS_DISPLAY_PAIR || disp.outer == CSS_KEYWORD_BLOCK) && !sa_is_grid_container(w->root) &&
           !(w->vertical && sa_is_block_container(w->root));
}

/* One descendant that has an origin and an extent: its border box, and in the walk root's own flow its margin edge too, where
   it stands before CSS 2.2 §9.4.3 moves it. css-overflow-3 §3.3: "Border boxes with zero area do not affect the scrollable
   overflow area"; a margin edge does, as in Chrome 159.0.8154.112. That section lets a margin area be folded for any box, which
   Chrome does for none beyond that flow. */
static bool sa_descendant_fold(ScrollingAreaWalk *w, lxb_dom_element_t *d)
{
    CssPx r[4], px;

    if (!sa_border_box_ask(w, d, r)) return false;
    if (sa_is_transformed(d)) {
        if (!sa_transformed_fold(w, d)) return false;
    } else if (r[2].px > 0.0 && r[3].px > 0.0) {
        sa_fold_rect(w, r, false);
    }
    if (sa_in_flow_child(w, d)) {
        CssPx lo = r[w->vertical], margin[2];

        if (!used_value_declared_margins_ask(d, w->vertical, margin)) return false;
        if (css_computed_keyword_is(d, "position", CSS_KEYWORD_RELATIVE)) {
            if (!used_value_insets_ask(d, w->vertical, false)) return false;
            lo = css_px_sub(lo, used_value_rel_offset_px(d, w->vertical));
        }
        px = css_px_add(css_px_add(lo, r[2 + w->vertical]), margin[1]);
        lo = css_px_sub(lo, margin[0]);
        w->inner = w->ending_at_hi ? css_px_max(w->inner, px) : css_px_min(w->inner, lo);
    }
    return true;
}

/* Where `b`'s in-flow content starts on one axis (core/layout/flow_position.h's content origin).
   It is the rectangle CSS 2.2 §9.4.2 gives a block container's LINE BOXES ("the width of a line box is
   determined by a containing block", and §10.1's second case makes that the CONTENT edge), so it is the origin
   core/layout/line_box.h's span is measured from and the one place the two components have to agree. */
static bool sa_content_origin(const ScrollingAreaWalk *w, lxb_dom_element_t *b, CssPx out[2])
{
    FlowPoint o;

    if (!flow_content_origin_within_ask(b, sa_frame(w), &o)) return false;
    out[0] = o.x;
    out[1] = o.y;
    return true;
}

/* Whether inline box `d` is not among those folded with the lines it is on (sa_fold_span): it is moved from its place there, or the
   walk root is an inline box and the lines are another's. */
static bool sa_inline_box_is_apart(const ScrollingAreaWalk *w, lxb_dom_element_t *d)
{
    for (; d != NULL && sa_is_non_replaced_inline(d); d = box_tree_parent(box_tree_child_of_node(lxb_dom_interface_node(d))))
        if (d == w->root || line_box_inline_is_moved(d)) return true;
    return false;
}

/* One non-replaced inline descendant's border boxes, one on each line it is split across (CSS 2.2 §9.4.2). */
static bool sa_inline_box_fold(ScrollingAreaWalk *w, lxb_dom_element_t *d)
{
    FlowRect *v = NULL;
    size_t n = 0;
    bool ready = flow_inline_box_rects_within_ask(d, sa_frame(w), &v, &n);

    for (size_t i = 0; i < n; i++) {
        const CssPx r[4] = { v[i].x, v[i].y, v[i].width, v[i].height };

        if (r[2].px > 0.0 && r[3].px > 0.0) sa_fold_rect(w, r, false);
    }
    layout_job_scratch_free(v);
    return ready;
}

/* ONE BLOCK CONTAINER'S INLINE FORMATTING CONTEXT folded into the running extreme — the boxes CSS 2.2 §9.2.2.1
   "Anonymous inline boxes" generates for its text runs, which are §2's "descendants' boxes" with no element of
   their own to be placed through.
   IT IS ASKED OF THE ELEMENT THAT ESTABLISHES THE CONTEXT AND NOT OF EACH TEXT NODE, because §9.4.2's
   distribution is a fact about the WHOLE context — "when several inline-level boxes cannot fit horizontally
   within a single line box, they are distributed among two or more vertically-stacked line boxes" — so which
   line a run's fragments land on is a function of every character before them, and a per-node question could
   not be answered at all. core/layout/block_flow.h owns which elements those are.
   BOTH EDGES ARE ASKED FOR AND THE RIGHT ONE IS TAKEN, because the context's own `direction` decides which end
   of its lines the content grows from and `el`'s decides which end of the SCROLLING AREA is the ending one:
   a `rtl` block inside a `ltr` scroller overflows toward the LOWER coordinate, which is `el`'s BEGINNING edge.
   §2's two rows are then one expression rather than a case per combination. */
static bool sa_fold_span(ScrollingAreaWalk *w, lxb_dom_element_t *style, BlockFlowRun run, LineBoxAvailableWidth avail,
                         const CssPx origin[2])
{
    char sbuf[160], fbuf[160], ebuf[160];
    CssPx lo, hi;
    bool any;

    /* The span reads every line's extent, which reads the atomic inlines' heights and baselines. */
    if (!line_box_atomics_ask(style, run, avail)) return false;
    if (!line_box_extents_ask(style, run, avail)) return false;
    if (!line_box_inline_areas_ask(style, run, avail, w->vertical, &any, &lo, &hi)) return false;
    if (any) sa_fold_edge(w, css_px_add(origin[w->vertical], lo), css_px_add(origin[w->vertical], hi), false);
    if (!line_box_content_span_ask(style, run, avail, w->vertical, &lo, &hi)) return false;
    DCHECKF(css_px_sub(hi, lo).px >= 0.0,
            "establishing box %s, run after %s and before %s, %s axis, span [%g, %g]: CSS 2.2 §9.4.2's line boxes reported a "
            "span whose ending edge is before its beginning edge, so the two were derived from different lines",
            box_subject(style, sbuf, sizeof sbuf),
            run.after == NULL ? "the start of the content" : box_subject_node(run.after, fbuf, sizeof fbuf),
            run.end == NULL ? "the end of the content" : box_subject_node(run.end, ebuf, sizeof ebuf),
            w->vertical ? "block" : "inline", lo.px, hi.px);
    sa_fold_edge(w, css_px_add(origin[w->vertical], lo), css_px_add(origin[w->vertical], hi), style == w->root);
    return true;
}

static bool sa_inline_context_fold(ScrollingAreaWalk *w, lxb_dom_element_t *b)
{
    const BlockFlowRun whole = { NULL, NULL };
    CssPx origin[2];
    bool ifc;

    if (!block_flow_establishes_inline_context_ask(b, &ifc)) return false;
    if (!ifc) return true;
    return sa_content_origin(w, b, origin) && sa_fold_span(w, b, whole, line_box_available_width_derived(), origin);
}

/* One of §9.2.1.1's anonymous block boxes of block container `b`, the `i`th in core/layout/block_flow.h's
   enumeration, folded in: the other shape of §9.4.2's context, with no element to ask. The enumeration is
   block_flow.h's, not runs delimited here, because a run's bounds and its box's position down §9.4.1's stack
   are one derivation and a second copy could disagree about where a margin collapsed. `*last` reports that no
   box follows; it is set with nothing folded for a container that generates none.
   The box's own block-axis edges are folded beside its content's: §2's extreme is over "the … margin
   edge of all of the element's descendants' boxes" and an anonymous block box is one (unlike §10.8's strut,
   which line_box.h excludes), so its lines can reach past their content. §9.2.1.1's initial values (no margin,
   border or padding) make its content, border and margin boxes one rectangle. Its inline-axis edges are not
   operands: `width: auto` with zero margins puts them on the container's content edges, inside the padding
   edge the caller has already seeded the extreme with. */
static bool sa_anon_block_box_fold(ScrollingAreaWalk *w, lxb_dom_element_t *b, size_t i, bool *last)
{
    BlockFlowAnonBox *v = NULL;
    size_t n = 0;
    CssPx at[2];
    bool ready;

    if (!block_flow_anonymous_boxes_ask(b, &v, &n)) return false;
    /* A container with none of these boxes is asked for no origin, which flow_position.h refuses for some. */
    if (i >= n) {
        DCHECK(i == 0, "an anonymous block box past the end of the enumeration was folded");
        layout_job_scratch_free(v);
        *last = true;
        return true;
    }
    ready = sa_content_origin(w, b, at);
    if (ready) {
        at[0] = css_px_add(at[0], v[i].content_x);
        at[1] = css_px_add(at[1], v[i].content_y);
        ready = sa_fold_span(w, b, v[i].run, line_box_available_width_derived(), at);
    }
    if (ready && w->vertical) sa_fold_edge(w, at[1], css_px_add(at[1], v[i].height), b == w->root);
    *last = i + 1 == n;
    layout_job_scratch_free(v);
    return ready;
}

static bool sa_is_table_part(lxb_dom_element_t *el)
{
    return table_box_kind_is_tabular_container(table_box_kind(css_computed_display(el)));
}

/* The line boxes and anonymous block boxes of each anonymous cell of table part `part` (CSS 2.1 §17.2.1) folded in, as a
   block container's own are. */
static bool sa_anon_cells_fold(ScrollingAreaWalk *w, lxb_dom_element_t *part)
{
    lxb_dom_element_t **cells;
    size_t n, i, k;
    bool ready = box_tree_children_style_ask(part), context, last;

    if (!ready) return false;
    n = table_box_anonymous_cells(part, &cells);
    for (i = 0; i < n && ready; i++) {
        ready = block_flow_establishes_inline_context_ask(cells[i], &context) && (!context || sa_inline_context_fold(w, cells[i]));
        for (k = 0, last = context; ready && !last; k++) ready = sa_anon_block_box_fold(w, cells[i], k, &last);
    }
    layout_job_scratch_free(cells);
    return ready;
}

/* The box and the lines of an anonymous item of `c`, a flex or grid container: `x`, `y`, `width` and `height` from its content
   box, and the text sequence starting at `first`. */
static bool sa_anon_item_fold(ScrollingAreaWalk *w, lxb_dom_element_t *c, lxb_dom_node_t *first, const CssPx box[4])
{
    CssPx at[2], r[4];

    if (!sa_content_origin(w, c, at)) return false;
    r[0] = at[0] = css_px_add(at[0], box[0]);
    r[1] = at[1] = css_px_add(at[1], box[1]);
    r[2] = box[2];
    r[3] = box[3];
    sa_fold_rect(w, r, c == w->root);
    return sa_fold_span(w, c, flex_item_text_sequence_run(c, first), line_box_available_width_stated(box[2]), at);
}

/* css-flexbox-1 §4's anonymous flex items of flex container `c` folded in: "each child text sequence is
   wrapped in an anonymous block container flex item", a descendant's box with no element to place. Each one's
   border box is folded (its margins, border and padding are zero, so it is its margin box), then the line boxes
   of the inline formatting context it establishes, which can reach past it. The lines are filled at the item's
   used main size, and measured from its own content box, which is its border box. */
static bool sa_anon_flex_items_fold(ScrollingAreaWalk *w, lxb_dom_element_t *c)
{
    FlexLineMember *m = NULL;
    size_t n, i;
    bool ready = true;

    /* The placement's operands, every member's included: an anonymous item's place on its line reads its
       siblings' main sizes and margins, and in a multi-line container every line's cross size. */
    if (!flex_position_operands_ask(c) || !flex_line_members_ask(c, &m, &n)) return false;
    for (i = 0; ready && i < n; i++) {
        CssPx box[4];

        if (!m[i].anonymous) continue;
        flex_position_anonymous_box(c, m[i].first, &box[0], &box[1], &box[2], &box[3]);
        ready = sa_anon_item_fold(w, c, m[i].first, box);
    }
    layout_job_scratch_free(m);
    return ready;
}

/* css-grid-1 §6's anonymous grid items of `c` folded in, the same way. */
static bool sa_anon_grid_items_fold(ScrollingAreaWalk *w, lxb_dom_element_t *c)
{
    lxb_dom_node_t *at, *item;
    CssPx box[4];

    if (!box_tree_children_style_ask(c)) return false;
    at = flex_container_first_child(c);
    while ((item = grid_item_next(c, &at)) != NULL) {
        if (grid_item_element(c, item) != NULL) continue;
        if (!grid_anonymous_item_box_ask(c, item, &box[0], &box[1], &box[2], &box[3]) || !sa_anon_item_fold(w, c, item, box))
            return false;
    }
    return true;
}

/* THE EXTREME OVER EVERY DESCENDANT'S BOX, in tree order. WHICH NODES HAVE A BOX IS TWO QUESTIONS AND NOT ONE,
   which is css-display-3 §2.5 "Box Generation: the none and contents keywords"' own split and is what decides
   where this walk stops. `none` is stated over a SUBTREE — "the element and its descendants generate no boxes
   or text sequences" — so the walk does not descend under one. `contents` is stated over ONE BOX — "the
   element itself does not generate any boxes, but its children and pseudo-elements still generate boxes and
   text sequences as normal" — so the walk folds nothing for the element and descends anyway, because those
   children are descendants of `el` exactly as any other box is. core/dom/element_view.h answers both, and both
   are ASKED: reading its per-element predicate as the subtree answer is what put this walk inside every
   `<script>` and `<style>` in every document (HTML §15.3.1 Hidden elements gives all fourteen `display: none`)
   and made it ask the layout where a run that generates no box at all had been placed.
   A TEXT RUN IS A DESCENDANT BOX TOO, and it is the one this walk could silently miss. §2 says "all of the
   element's descendants' boxes" and an anonymous inline box holding a text run is one of them, so a
   `<div style="width:50px">verylongword</div>` has a scrolling area WIDER than its padding box in every user
   agent — and a walk over ELEMENTS alone would report the padding box and be wrong in the one direction that
   matters, because `scrollWidth > clientWidth` is precisely what a page asks this to decide.
   THOSE BOXES ARE FOLDED PER FORMATTING CONTEXT AND NOT PER TEXT NODE, which CSS 2.2 §9.4.2 forces: its
   distribution is stated over the whole context, so which line box a run's fragments land on is a function of
   every character before them and a per-node question has no answer at all. The walk therefore asks
   core/layout/line_box.h once per CONTEXT, and CSS 2.2 §9.2.1 gives a block container exactly TWO ways to hold
   one — "either contains only block-level boxes or establishes an inline formatting context" — so the walk
   asks both at every element and there is no third: the element's own context where it establishes one (`el`
   included, since the anonymous inline boxes in `el`'s own context hold `el`'s descendant TEXT NODES and are
   their boxes), and §9.2.1.1's ANONYMOUS BLOCK BOXES where the container is mixed, each of which is a real box
   in the box tree with a run of its own and a position of its own down §9.4.1's stack. §9.2.2.1's rule is then
   asked about each text node only to CHECK that one of the two has already covered it, and the crash below
   names which box is missing rather than restating that one is.
   THIS IS NOT THE HEIGHT WALK ASKED TWICE — that walk never sees the contents of a box with a declared height
   (core/layout/block_flow.c's `bf_height_needs_content`), and a text run overflowing a declared-height box is
   exactly the case this member exists for. */

/* A box that holds others is not walked into: what is in it reaches out of it as LAYOUT_Q_OVERFLOW_REACH says, from its own corner,
   so a change in it is measured again there and in the boxes around it alone (css-overflow-3 §3.3's "the scrollable overflow areas
   of all of the above boxes"). The boxes in it that are placed against one above it are listed with the answer, and are the walk's
   where they are placed against the root or a box in it. The walk goes on into what has no box to ask: an inline box, a table's
   rows and columns, and an element with none. */

/* The folds of one node, in order: its own box, its inline formatting context, then each of its anonymous
   block boxes. A step folds one of them, so the rest unit counts boxes, not nodes with their whole content. The
   walk's first step is the seed (`sa_walk_seed`), which the root takes before its own folds. */
enum { SA_STAGE_EDGE = 0, SA_STAGE_CONTEXT, SA_STAGE_ANON, SA_STAGE_SEED };

/* Open the walk over `root`'s descendants. The cursor starts at `root` itself, whose own margin edge is the caller's while its two
   shapes of §9.4.2's context are folded by the walk's steps: the anonymous inline boxes around its descendant text nodes are
   descendants' boxes. */
static void sa_walk_open(ScrollingAreaWalk *w, lxb_dom_element_t *root)
{
    w->root = root;
    w->n = lxb_dom_interface_node(root);
    w->stage = SA_STAGE_SEED;
}

/* `el` at the end of `l`, whose members are in the answer's storage. A step that is taken back leaves a longer list than its
   cursor's count, which the step taken again writes over. */
static void sa_list_add(ScrollingAreaList *l, lxb_dom_element_t *el)
{
    if (l->n == l->cap) {
        const uint32_t cap = l->cap != 0 ? l->cap * 2 : 8;
        lxb_dom_element_t **v = layout_job_answer_storage(cap * sizeof *v);

        if (l->n != 0) memcpy(v, l->v, l->n * sizeof *v);
        l->v = v;
        l->cap = cap;
    }
    l->v[l->n++] = el;
}

bool scrolling_area_holds(lxb_dom_element_t *d)
{
    const TableBoxKind kind = table_box_kind(css_computed_display(d));

    return !sa_is_non_replaced_inline(d) && (kind == TABLE_BOX_CELL || !table_box_kind_is_internal(kind));
}

/* `d`, which the walk meets, is shown elsewhere than it is folded (scrolling_area.h's `apart`). */
static void sa_note_apart(ScrollingAreaWalk *w, lxb_dom_element_t *d)
{
    if (w->reach && (sticky_position_is(d) || css_transform_style_used_preserve_3d(d))) w->apart = true;
}

/* One box below the root that is asked what it holds, with that. */
static bool sa_held_fold(ScrollingAreaWalk *w, lxb_dom_element_t *d)
{
    ScrollingAreaReach reach = { 0 };
    FlowPoint o;

    if (!w->closed && !sa_descendant_fold(w, d)) return false;
    sa_note_apart(w, d);
    /* Nothing in a transformed box is left for the walk around it (sa_transformed_fold). Layout and paint containment make a box
       the containing block of all in it, which is clipped or ink overflow (css-contain-2 §3.3 "Layout Containment"); and a replaced
       element's content is "outside the scope of the CSS formatting model" (CSS 2.2 §3.1 "Definitions"). */
    if (sa_is_transformed(d) || replaced_element_is(d) || containment_layout(d) || containment_paint(d)) {
        if (!containment_paint(d) && (replaced_element_is(d) || containment_layout(d))) w->apart = true;
        return true;
    }
    if (!box_tree_next_in_ask(lxb_dom_interface_node(d), lxb_dom_interface_node(d), true)) return false;
    if (box_tree_next_in(lxb_dom_interface_node(d), lxb_dom_interface_node(d), true) == NULL) return true;
    if (!scrolling_area_reach_ask(d, w->vertical, w->ending_at_hi, &reach)) return false;
    if (!w->closed && reach.has) {
        CssPx at;

        if (!flow_origin_within_ask(d, sa_frame(w), &o)) return false;
        at = css_px_add(w->vertical ? o.y : o.x, reach.at);
        sa_fold_edge(w, at, at, false);
    }
    w->apart = w->apart || reach.apart;
    for (uint32_t i = 0; i < reach.n; i++) sa_list_add(&w->found, reach.v[i]);
    return true;
}

/* A box placed against one above the box it was found in: the walk's, or listed for the boxes around the root. */
static bool sa_placed_fold(ScrollingAreaWalk *w, lxb_dom_element_t *d)
{
    if (!cssom_style_ask(d)) return false;
    if (w->viewport || !sa_excluded(w->root, d)) return sa_held_fold(w, d);
    if (w->reach) sa_list_add(&w->above, d);
    return true;
}

/* Whether the in-flow content of the walk root has no extent across the axis, where no padding follows it (Chrome 159.0.8154.112):
   it is as wide as its container and, in a block container, as high as it is laid out. */
static bool sa_no_extent_across_ask(const ScrollingAreaWalk *w, bool *out)
{
    CssPx across, laid = css_px(0.0);

    *out = false;
    if (!w->vertical && used_value_height_behaves_as_auto(w->root)) return true;
    if (!used_value_padding_edge_ask(w->root, !w->vertical, &across)) return false;
    if (across.px <= 0.0 && !w->vertical && sa_is_block_container(w->root) && !block_flow_laid_out_height_ask(w->root, &laid))
        return false;
    *out = across.px <= 0.0 && laid.px <= 0.0;
    return true;
}

/* Where the in-flow content of the walk root, a scroll container, ends before its children are folded: on the block axis of a
   block container CSS 2.1 §10.6.7's height over all of it, a margin at its end included; in a grid container, the last track;
   and otherwise its content box's own start. The end padding follows it (sa_walk_extent). */
static bool sa_seed_in_flow(ScrollingAreaWalk *w)
{
    CssPx at[2], lo, hi, size;
    bool none;

    if (!sa_no_extent_across_ask(w, &none)) return false;
    if (none) return true;
    if (!sa_content_origin(w, w->root, at)) return false;
    lo = hi = at[w->vertical];
    if (display_lock_skips(w->root)) {
        /* What is skipped is not in it.
           Named residual. Not covered: a scroll bar that skipped contents bring once a page asks for a box among them, for which
           Chrome lays them out and keeps the bar. Next diff builds: the bars of a container that skips its contents found with
           them for a question from inside it. Absence shows as: a box in one wider than Chrome's by the bar. */
    } else if (sa_is_grid_container(w->root)) {
        if (!grid_container_tracks_ask(w->root, w->vertical, &lo, &hi)) return false;
        lo = css_px_add(at[w->vertical], lo);
        hi = css_px_add(at[w->vertical], hi);
    } else if (w->vertical && sa_is_block_container(w->root)) {
        if (!block_flow_laid_out_height_ask(w->root, &size)) return false;
        hi = css_px_add(hi, size);
    } else if (!w->ending_at_hi) {
        if (!used_value_content_ask(w->root, w->vertical, &size)) return false;
        lo = css_px_add(lo, size);
    }
    w->pads = true;
    w->pad = used_value_px(w->root, w->vertical ? "padding-bottom" : w->ending_at_hi ? "padding-right" : "padding-left");
    w->inner = w->ending_at_hi ? hi : lo;
    return true;
}

/* css-overflow-3 §3.3: "Additional padding added to the scrollable overflow rectangle as necessary to enable scroll positions
   that satisfy the requirements of both place-content: start and place-content: end alignment", which its Note states as the
   box's own padding between "the edge of its in-flow (or floated) content" and its border edge. Before the walk is complete it is that of
   what is folded so far. */
static CssPx sa_walk_extent(const ScrollingAreaWalk *w)
{
    CssPx lo = w->lo, hi = w->hi;
    char nbuf[160];

    if (w->ending_at_hi) hi = w->best;
    else                 lo = w->best;
    if (w->pads) {
        if (w->ending_at_hi) hi = css_px_max(hi, css_px_add(w->inner, w->pad));
        else                 lo = css_px_min(lo, css_px_sub(w->inner, w->pad));
    }
    /* §2's table takes the ending edge as an extreme over the box's own edge on that side (the element's
       padding edge, the viewport's initial containing block), so the extent cannot be below it; a smaller
       answer is the two edges having been derived from different boxes. CSSOM VIEW §6's `scrollWidth` max()
       and §4's `scroll()` clamp rest on this. */
    DCHECKF(css_px_sub(hi, lo).px >= w->floor.px,
            "%s %s, %s axis, beginning edge %g, ending edge %g, own extent %g: a scrolling area came out "
            "smaller than the box it is the scrolling area of",
            w->viewport ? "the viewport over" : "element", box_subject(w->root, nbuf, sizeof nbuf),
            w->vertical ? "block" : "inline", lo.px, hi.px, w->floor.px);
    return css_px_sub(hi, lo);
}

/* An extent in whole device pixels, as Chrome compares the area and its box. */
static double sa_device_px(CssPx extent, double ratio) { return floor(extent.px * ratio + 0.5); }

/* Whether what is folded so far is past the box's edge. */
static bool sa_walk_overflows(const ScrollingAreaWalk *w)
{
    return w->stage != SA_STAGE_SEED && sa_device_px(sa_walk_extent(w), w->ratio) > w->room;
}

static bool sa_walk_complete(const ScrollingAreaWalk *w)
{
    return (w->n == NULL && w->taken == w->found.n) || (w->tells && sa_walk_overflows(w));
}

/* The walk's first step, under the caller's resting drive like every other: the element row's own padding box
   (§2's two beginning edges, and the padding edge folded into the ending extreme), or the viewport row's
   document element's own margin edge beside the initial containing block's. False ("not yet") with the
   question suspended and nothing written. */
static bool sa_walk_seed(ScrollingAreaWalk *w)
{
    FlowPoint o;
    CssPx padding, own, captions, margin[2];

    if (w->reach) {
        w->closed = scroll_container_content_clip_axis_is(w->root, w->vertical);
        w->apart = css_transform_style_used_preserve_3d(w->root);
    } else if (!w->viewport) {
        if (!flow_padding_box_origin_within_ask(w->root, w->root, &o)) return false;
        if (!used_value_padding_edge_ask(w->root, w->vertical, &padding)) return false;
        if (w->vertical) {
            if (!block_flow_table_captions_height_ask(w->root, &captions)) return false;
            padding = css_px_add(padding, captions);
        }
        w->lo = w->vertical ? o.y : o.x;
        w->hi = css_px_add(w->lo, padding);
        w->floor = padding;
        w->best = w->ending_at_hi ? w->hi : w->lo;
        w->has = true;
        if (scroll_container_is(w->root) && !replaced_element_is(w->root) && !sa_seed_in_flow(w)) return false;
    } else {
        if (!flow_border_box_origin_ask(w->root, &o)) return false;
        if (!used_value_padding_edge_ask(w->root, w->vertical, &padding)) return false;
        if (!used_value_declared_margins_ask(w->root, w->vertical, margin)) return false;
        w->best = w->ending_at_hi ? w->hi : w->lo;
        w->has = true;
        own = w->vertical ? o.y : o.x;
        if (sa_is_transformed(w->root)) {
            if (!sa_transformed_fold(w, w->root)) return false;
            w->n = NULL;
            return true;
        }
        sa_fold_edge(w, css_px_sub(own, margin[0]),
                     css_px_add(css_px_add(own, used_value_border_edge_px(w->root, w->vertical)), margin[1]), false);
    }
    w->stage = SA_STAGE_EDGE;
    return true;
}

/* Fold the next box the held ones listed, or the cursor node's next, advancing the cursor past the node after its last one.
   Answers false ("not yet") when a question that box asked was deferred: the cursor stays on it, and folding is
   idempotent, so the retry folds it again to the same extreme. */
static bool sa_walk_fold(ScrollingAreaWalk *w)
{
    lxb_dom_node_t *root = lxb_dom_interface_node(w->root), *n = w->n;
    char wbuf[160], pbuf[160];
    bool descend;

    DCHECK(!sa_walk_complete(w), "a scrolling area's descendant walk was stepped after it was complete");
    if (w->taken < w->found.n) {
        if (!sa_placed_fold(w, w->found.v[w->taken])) return false;
        w->taken++;
        return true;
    }
    if (w->stage == SA_STAGE_SEED) return sa_walk_seed(w);
    /* The node's own style, read below; its ancestors' were asked at their own steps, or by the caller above
       the walk root. */
    if (n->type == LXB_DOM_NODE_TYPE_ELEMENT && !cssom_style_ask(lxb_dom_interface_element(n))) return false;
    /* css-display-3 §2.5's `none` is the one answer that reaches past this node — see the banner. */
    descend = n->type != LXB_DOM_NODE_TYPE_ELEMENT || element_view_subtree_has_boxes(n);

    if (n->type == LXB_DOM_NODE_TYPE_ELEMENT && descend) {
        lxb_dom_element_t *d = lxb_dom_interface_element(n);

        if (element_view_has_box(n) && n != root && sa_is_out_of_flow(d)) {
            /* A box the viewport holds is in neither column: CSSOM VIEW §2's row for a viewport names every descendant's box, and
               Chrome 159.0.8154.112 leaves out one placed past the document's end, which no scroll brings into view. */
            if (used_value_fixed_to_viewport(d)) w->apart = true;
            else if (!sa_placed_fold(w, d)) return false;
            descend = false;
        } else if (element_view_has_box(n) && n != root && scrolling_area_holds(d)) {
            if (!sa_held_fold(w, d)) return false;
            descend = false;
        } else if (element_view_has_box(n)) {
            bool last = false;

            /* The walk root's own margin edge is its caller's. */
            if (w->stage == SA_STAGE_EDGE && n != root) {
                const bool line = sa_is_non_replaced_inline(d);

                sa_note_apart(w, d);
                /* An inline box is folded with the lines it is on. One that is not is a set of border areas (§9.4.2), and a table's
                   row or column one, placed by its own rule. */
                if (!w->closed && (!line || sa_inline_box_is_apart(w, d)) &&
                    !(line ? sa_inline_box_fold(w, d) : sa_descendant_fold(w, d)))
                    return false;
                w->stage = SA_STAGE_CONTEXT;
                return true;
            }
            if (w->stage == SA_STAGE_EDGE) w->stage = SA_STAGE_CONTEXT;
            /* css-overflow-3 §3.3 "Calculating the Scrollable Overflow Area" takes a box's own scrollable overflow "clipped to
               their overflow clip edge if overflow is not visible": its lines and anonymous boxes are clipped content, and the
               boxes in it are asked one by one for one placed outside the clip. What a box skips is no part of it. */
            if (replaced_element_is(d) || display_lock_skips(d)) {
                descend = false;
            } else if (!w->closed) {
                if (w->stage == SA_STAGE_CONTEXT) {
                    bool context;

                    if (!block_flow_establishes_inline_context_ask(d, &context)) return false;
                    if (context && !sa_inline_context_fold(w, d)) return false;
                    if (flex_item_display_is_flex_container(css_computed_display(d)) && !sa_anon_flex_items_fold(w, d))
                        return false;
                    if (sa_is_table_part(d) && !sa_anon_cells_fold(w, d)) return false;
                    if (sa_is_grid_container(d) && !sa_anon_grid_items_fold(w, d)) return false;
                    w->stage = SA_STAGE_ANON;
                    w->anon = 0;
                    if (context) return true;
                }
                if (!sa_anon_block_box_fold(w, d, w->anon, &last))
                    return false;
                if (!last) {
                    w->anon++;
                    return true;
                }
            }
        }
    } else if (n->type == LXB_DOM_NODE_TYPE_TEXT) {
        lxb_dom_element_t *parent;

        DCHECKF(flat_tree_parent(n) != NULL && flat_tree_parent(n)->type == LXB_DOM_NODE_TYPE_ELEMENT,
               "walk root %s, the text node's parent is %s: "
               "a TEXT node inside an element's subtree has no element parent — the walk started at an "
               "element and descends only through its children, so a text node here belongs to one",
               box_subject(w->root, wbuf, sizeof wbuf), box_subject_node(flat_tree_parent(n), pbuf, sizeof pbuf));
        parent = lxb_dom_interface_element(flat_tree_parent(n));
        /* css-display-3 §2.5 "Box Generation": the box parent of what is in a `contents` element is that element's. */
        while (css_computed_display_is(parent, CSS_KEYWORD_CONTENTS) && flat_tree_parent(lxb_dom_interface_node(parent)) != NULL &&
               flat_tree_parent(lxb_dom_interface_node(parent))->type == LXB_DOM_NODE_TYPE_ELEMENT)
            parent = lxb_dom_interface_element(flat_tree_parent(lxb_dom_interface_node(parent)));
        /* §9.2.2.1's rule answers whether the run is a box at all; collapsible white space is not and
           contributes nothing. A run that IS a box is on a line box of ONE of the two contexts folded
           above, and CSS 2.2 §9.2.1 is what makes that exhaustive for a BLOCK CONTAINER: it "either
           contains only block-level boxes or establishes an inline formatting context", and §9.2.1.1's
           forcing is what makes the sentence true of a container holding both, by wrapping each maximal
           run of inline-level children in a box of its own. So the parent being a block container IS the
           guarantee — the run is either on the element's own context or inside one of its anonymous block
           boxes, and both were folded when the walk reached it. A flex or grid container's run is in one of
           its anonymous items, and a table part's in one of its anonymous cells, folded at the container
           (sa_anon_flex_items_fold, sa_anon_grid_items_fold, sa_anon_cells_fold). */
        if (block_flow_text_child_generates_box(n) && !sa_is_block_container(parent) &&
            !sa_is_non_replaced_inline(parent) && !sa_is_grid_container(parent) && !sa_is_table_part(parent) &&
            !flex_item_display_is_flex_container(css_computed_display(parent)))
            DFAILF("text run's parent %s, walk root %s: CSSOM View §2's scrolling area takes the extreme over \"all of "
                   "the element's descendants' boxes\", and this run's box is on the line boxes of a context not folded. "
                   "BUILD the fold of that context where the walk reaches the box that establishes it",
                  box_subject(parent, pbuf, sizeof pbuf), box_subject(w->root, wbuf, sizeof wbuf));
    }
    /* The box tree's pre-order, so a ::before or ::after box folds in where css-pseudo-4 §4.1 generates it. Its
       generated boxes' styles are asked before the cursor moves, and the retry folds this node again. */
    if (!box_tree_next_in_ask(n, root, descend)) return false;
    w->stage = SA_STAGE_EDGE;
    w->anon = 0;
    w->n = box_tree_next_in(n, root, descend);
    return true;
}

static void sa_walk_element(ScrollingAreaWalk *w, lxb_dom_element_t *el, bool vertical)
{
    char nbuf[160];

    DCHECK(el != NULL, "a scrolling area was asked for with no element");
    /* §2's ELEMENT ROW IS WRITTEN OVER ONE PADDING EDGE, AND A NON-REPLACED INLINE BOX HAS ONE PER FRAGMENT —
       so the row has no answer for it and this crashes HERE rather than three files down. §2's beginning edges
       are "the element's top padding edge" and "the element's left padding edge", each a single coordinate,
       while CSS 2.2 §9.4.2 "Inline formatting contexts" splits this box across lines ("when an inline box
       exceeds the width of a line box, it is SPLIT into several boxes and these boxes are distributed across
       several line boxes") and §10.3.1 and §10.6.1 leave it no `width` and no `height` to make one rectangle
       out of. It is REACHABLE and not a corner: CSSOM VIEW §6's `scrollWidth` terminates early only for an
       element with no associated box — its `clientWidth` neighbour is the member whose step 1 also terminates
       when "the box is inline" — so `document.querySelector("span").scrollWidth` arrives here.
       WHAT IT USED TO DO IS THE REASON THIS IS A CRASH AND NOT A COMMENT: the padding-edge read below asks
       core/layout/used_value.h for an extent, which asserts §10.3.1's and §10.6.1's applicability and aborts
       naming CSSOM §9 and core/css/css_property_applies.c — a correct assert, in a shared helper, reporting a
       contract that had not come apart, for a question asked in this file. */
    if (sa_is_non_replaced_inline(el))
        DFAILF("%s: "
              "CSSOM VIEW §2 \"Terminology\"'s SCROLLING AREA was asked for a NON-REPLACED INLINE box. §2's "
              "element row seeds both of its beginning edges with \"the element's top padding edge\" and "
              "\"the element's left padding edge\" and folds the same padding edge into each ending extreme, "
              "and CSS 2.2 §9.4.2 gives this box one padding edge PER FRAGMENT rather than one — §10.3.1 "
              "\"Inline, non-replaced elements\" (\"the 'width' property does not apply\") and §10.6.1 "
              "\"Inline, non-replaced elements\" (\"the 'height' property does not apply\") are what leave it "
              "no single rectangle. So §2 does not define this element's scrolling area and no user agent "
              "reads it off one box. WHAT TO BUILD IS THE SEED, not the walk: `line_box_inline_margin_span_ask` "
              "(core/layout/line_box.h) already answers the extreme over this box's fragments on one axis, and "
              "the same entry over its PADDING edges is what §2's row wants in place of the one padding box "
              "below — everything after the seed is unchanged, because the descendant walk is over `el`'s "
              "subtree and does not read `el`'s own extent again. Take that to the CSSOM View editors as well: "
              "§2's row states a single padding edge for a box the CSS 2.2 sections above give several",
              box_subject(el, nbuf, sizeof nbuf));
    /* THE ELEMENT'S OWN PADDING BOX FIRST, because its two edges are §2's table's own BEGINNING edges and
       because the placement inside it is where a box type this engine cannot lay out crashes by its own name.
       core/layout/flow_position.h owns the border-to-padding step, so the read of `border-top-width` that used
       to sit in this file is gone rather than duplicated — css-overflow-3 §2.3 "Scrolling Overflow"'s scrollport
       is the same rectangle and would have been the second copy. */
    /* §2's beginning edges are the element's own padding edges and its ending ones the extreme over the same and what is in it, so
       the area is never smaller than the padding box, whose layout the walk's first step asks (`sa_walk_seed`). */
    w->vertical = vertical;
    w->ending_at_hi = scrolling_area_ending_edge_at_higher_coordinate(el, vertical);
    w->viewport = false;
    sa_walk_open(w, el);
}

/* css-writing-modes-4 §8 "The Principal Writing Mode"' ELEMENT — the one whose used `writing-mode` and
 * `direction` the VIEWPORT's overflow directions are those of. §8: "The principal writing mode of the document
 * is determined by the used writing-mode, direction, and text-orientation values of the root element. This
 * writing mode is used, for example, to determine the direction of scrolling"; §8.1 "Propagation to the Initial
 * Containing Block": "The principal writing mode is propagated to the initial containing block and to the
 * viewport, thereby affecting … the scrolling direction of the viewport."
 * AND ITS HTML SPECIAL CASE IS THE WHOLE REASON THIS IS A FUNCTION RATHER THAN A READ OF THE ROOT. §8: "As a
 * special case for handling HTML documents, if the root element has a body child element whose display value is
 * not none, the used value of the of writing-mode and direction properties on root element are taken from the
 * computed writing-mode and direction of the first such child element instead of from the root element's own
 * values." So `<html><body dir=rtl>` gives the VIEWPORT a leftward inline-end overflow direction while the root
 * element's own computed `direction` is still `ltr` — the propagation is on USED values and §8 says in so many
 * words that it "does not affect the computed values … of the root element itself". Reading the root's computed
 * value would answer the wrong direction for the single most common way an author writes a right-to-left page.
 * IT LIVES IN THIS FILE BECAUSE §2's VIEWPORT ROW IS ONE OF ITS TWO READERS. It used to be a static in
 * core/dom/element_scrolling.c, whose comment gave as the reason that §2's overflow directions were all anyone
 * asked of it "so it is answered here rather than in core/frame/viewport.h, whose §2 column is the viewport's
 * SCROLLING AREA — a rectangle this file does not touch and which that component derives as the initial
 * containing block on both axes, WITH NO DIRECTION IN IT". That last clause was the argument, and building §2's
 * viewport row below retires it: the scrolling area now has a direction in it, so the fact has two readers and
 * belongs beside the table that is the reason both of them ask. */
lxb_dom_element_t *scrolling_area_principal_writing_mode_element(lxb_dom_node_t *doc)
{
    lxb_dom_node_t *root = document_document_element_of(doc);
    lxb_dom_node_t *body = document_body_of(doc);
    char rbuf[160];

    /* THE COMPOUND CONDITION MERGES TWO STATES AND THE SUBJECT IS WHAT TELLS THEM APART — a document with NO
       document element at all, and one whose document element is not an element node. `box_subject_node` answers
       both from the one operand, which is why this is the subject rather than a second assert. */
    DCHECKF(root != NULL && root->type == LXB_DOM_NODE_TYPE_ELEMENT,
           "the document's document element is %s: "
           "css-writing-modes-4 §8's principal writing mode was asked of a document with no ROOT ELEMENT. "
           "`scrolling_area_viewport_ending_edge_at_higher_coordinate`, the one caller, answers that document "
           "before it asks",
           box_subject_node(root, rbuf, sizeof rbuf));
    /* "…a body child element whose display value is not none". `document_body_of` is HTML §3.1.7's body
       element, which is already the FIRST `body` or `frameset` child of the root; the display half is
       core/dom/element_view.h's one predicate, which reads the computed `display` of the element and of its
       ancestors and is the same question §8's clause asks. */
    /* css-contain-2 §2 disables the body's propagation "to the initial containing block, the viewport, or the
       canvas background" when containment is active on `html` or `body`. */
    if (body != NULL && element_view_has_box(body) && !containment_disables_body_propagation(doc))
        return lxb_dom_interface_element(body);
    return lxb_dom_interface_element(root);
}

bool scrolling_area_viewport_ending_edge_ask(lxb_dom_node_t *doc)
{
    lxb_dom_node_t *root, *body;

    DCHECK(doc != NULL && doc->type == LXB_DOM_NODE_TYPE_DOCUMENT,
           "a viewport's overflow directions were asked of a node that is not a Document");
    root = document_document_element_of(doc);
    body = document_body_of(doc);
    if (root == NULL) return true;
    if (root->type == LXB_DOM_NODE_TYPE_ELEMENT && !cssom_style_ask(lxb_dom_interface_element(root))) return false;
    return body == NULL || element_view_box_tests_ask(body);
}

bool scrolling_area_viewport_ending_edge_at_higher_coordinate(lxb_dom_node_t *doc, bool vertical)
{
    char nbuf[160];

    DCHECKF(doc != NULL && doc->type == LXB_DOM_NODE_TYPE_DOCUMENT,
           "the node asked was %s: "
           "CSSOM VIEW §2's overflow directions for a VIEWPORT were asked of a node that is not a Document. The "
           "directions are css-writing-modes-4 §8's principal writing mode, which §8 states over THE DOCUMENT's "
           "root element, so there is no other node this question has an answer for",
           box_subject_node(doc, nbuf, sizeof nbuf));
    /* With no document element (DOM §4.2.1 lets a page remove it) §8 names no element, and the viewport keeps
       `writing-mode` and `direction`'s initial values, horizontal-tb and ltr: both ending edges are at the
       higher coordinate. */
    if (document_document_element_of(doc) == NULL) return true;
    /* §2 gives "a scrolling box of a viewport or element" ONE definition of its two overflow directions, so
       once §8 has named the element whose used values the viewport's are, this is the element form and not a
       second derivation of the same bit. */
    return scrolling_area_ending_edge_at_higher_coordinate(scrolling_area_principal_writing_mode_element(doc),
                                                            vertical);
}

static void sa_walk_viewport(ScrollingAreaWalk *w, lxb_dom_node_t *doc, CssPx icb_extent, bool vertical)
{
    lxb_dom_node_t *rootn;
    bool ending_at_hi;
    char nbuf[160];
    CssPx lo, hi;

    DCHECKF(doc != NULL && doc->type == LXB_DOM_NODE_TYPE_DOCUMENT,
           "the node asked was %s: "
           "CSSOM VIEW §2's scrolling area of a VIEWPORT was asked of a node that is not a Document — the row "
           "is stated over the initial containing block and \"all of the viewport's descendants' boxes\", and "
           "both of those are facts about the document a viewport is presenting",
           box_subject_node(doc, nbuf, sizeof nbuf));
    DCHECKF(icb_extent.px >= 0.0,
           "%s axis, ICB extent %g: "
           "CSS 2.2 §10.1 \"Definition of 'containing block'\" gives the initial containing block \"the "
           "dimensions of the viewport\", and a viewport has no negative dimension — so this is the ICB extent "
           "and its viewport having come apart, not a layout result",
           vertical ? "block" : "inline", icb_extent.px);
    /* A page can leave its document with no document element (DOM §4.2.1 "Document tree":
       `document.removeChild(document.documentElement)`); the viewport then has no descendant box, the extreme
       is over the empty set, and the area is the initial containing block. */
    rootn = document_document_element_of(doc);
    ending_at_hi = scrolling_area_viewport_ending_edge_at_higher_coordinate(doc, vertical);
    /* The initial containing block's two edges on this axis: CSS 2.2 §10.1 "Definition of 'containing block'" anchors it
       "at the canvas origin", past the gutter of a bar at its leading edge, in the space flow_position.h places every box
       in. CSSOM View §2's viewport row begins at one of them and folds the other into the extreme. */
    lo = scroll_bars_window_leading_px(doc, vertical);
    hi = css_px_add(lo, icb_extent);
    /* "ALL OF THE VIEWPORT'S DESCENDANTS' BOXES" — every box in the document, so the walk is the document
       element's subtree with the DOCUMENT ELEMENT'S OWN margin edge folded in beside it. The root is one of the
       viewport's descendants and it is the one box a walk over its own subtree cannot contribute for itself;
       for an element the same box is the caller, which is why the element row has no such term.
       A ROOT WITH NO BOX contributes nothing and neither does anything under it — core/dom/element_view.h's one
       predicate is the same one the walk applies per descendant — so the extreme is over the empty set and the
       area is the ICB. That is §2's answer for a `display: none` root, not a shrug at one. */
    w->vertical = vertical;
    w->ending_at_hi = ending_at_hi;
    w->viewport = true;
    w->lo = lo;
    w->hi = hi;
    w->floor = icb_extent;
    w->root = rootn != NULL ? lxb_dom_interface_element(rootn) : NULL;
    w->n = NULL;
    w->best = ending_at_hi ? hi : lo;
    w->has = true;
    /* The document element's own margin edge is the walk's first step (`sa_walk_seed`). */
    if (rootn != NULL && element_view_has_box(rootn)) sa_walk_open(w, lxb_dom_interface_element(rootn));
}

/* The question's parameter: the axis, and which of §2's two columns. */
static unsigned sa_code(bool vertical, bool viewport) { return 1u + (vertical ? 1u : 0u) + (viewport ? 2u : 0u); }

static bool sa_ask(lxb_dom_element_t *el, unsigned code, CssPx *out)
{
    LayoutQuestion q = layout_question(LAYOUT_Q_SCROLLING_AREA, el, code);
    LayoutAnswer a;

    LAYOUT_QUESTION_REPEAT_CHECK(q,
        "No box is sized or placed by a scrolling area, so a rule of layout that asks for one has taken an extent of the "
        "content for the box's own. Fix it at that rule.");
    if (!layout_job_ask(q, &a)) return false;
    *out = a.px;
    return true;
}

bool scrolling_area_element_ask(lxb_dom_element_t *el, bool vertical, CssPx *out)
{
    DCHECK(el != NULL && out != NULL, "a scrolling area was asked for with no element or nowhere to put it");
    return sa_ask(el, sa_code(vertical, false), out);
}

bool scrolling_area_viewport_ask(lxb_dom_node_t *doc, bool vertical, CssPx *out)
{
    lxb_dom_node_t *root = document_document_element_of(doc);
    JSContext *dctx = document_active_realm_of(doc);

    DCHECK(out != NULL && dctx != NULL, "a viewport's scrolling area was asked for with nowhere to put it, or of a document "
                                        "no navigable presents");
    /* A document with no document element (DOM §4.2.1 lets a page remove it) has no descendant box: the area is the
       initial containing block. */
    if (root == NULL) {
        return scroll_bars_window_extent_ask(doc, vertical, out);
    }
    return sa_ask(lxb_dom_interface_element(root), sa_code(vertical, true), out);
}

/* Takes the walk of `q` to its end. Each step reads one node's box, charged as one read (core/timing/thread_work.h) once its fold is
   whole: which answers were held decides how often one is asked again. */
static bool sa_walk_run(LayoutQuestion q, LayoutWalkCursor *c)
{
    while (!sa_walk_complete(&c->area)) {
        lxb_dom_node_t *n = c->area.taken < c->area.found.n ? lxb_dom_interface_node(c->area.found.v[c->area.taken]) : c->area.n;

        if (!layout_job_walk_step() || !sa_walk_fold(&c->area)) return false;
        /* A box no fold asks a question of is still one whose style decides that. */
        if (n->type == LXB_DOM_NODE_TYPE_ELEMENT) layout_cost_from_style(lxb_dom_interface_element(n));
        thread_work_charge(THREAD_WORK_BOX_READ, 1);
        layout_job_walk_stage(q.kind, q.element, c);
    }
    return true;
}

bool scrolling_area_reach_question_run(LayoutQuestion q, LayoutAnswer *a)
{
    LayoutWalkCursor c;

    DCHECKF(q.kind == LAYOUT_Q_OVERFLOW_REACH && q.element != NULL && q.code >= 1u && q.code <= 4u,
            "a box's overflow was asked by a question of kind %d with parameter %u", (int)q.kind, q.code);
    if (!layout_job_walk_resume(q.kind, q.element, &c)) {
        memset(&c.area, 0, sizeof c.area);
        c.area.vertical = ((q.code - 1u) & 1u) != 0;
        c.area.ending_at_hi = ((q.code - 1u) & 2u) != 0;
        c.area.reach = true;
        sa_walk_open(&c.area, q.element);
    }
    if (!sa_walk_run(q, &c)) return false;
    a->reach = (ScrollingAreaReach){ .has = c.area.has, .closed = c.area.closed, .apart = c.area.apart, .at = c.area.best, .v = c.area.above.v, .n = c.area.above.n };
    return true;
}

bool scrolling_area_reach_same(const ScrollingAreaReach *a, const ScrollingAreaReach *b)
{
    if (a->has != b->has || a->closed != b->closed || a->apart != b->apart || (a->has && !layout_example_same(a->at, b->at)) || a->n != b->n) return false;
    for (uint32_t i = 0; i < a->n; i++)
        if (!layout_node_same(lxb_dom_interface_node(a->v[i]), lxb_dom_interface_node(b->v[i]))) return false;
    return true;
}

uint64_t scrolling_area_reach_digest(uint64_t h, const ScrollingAreaReach *a)
{
    h = layout_digest_u64(h, (a->has ? 1u : 0u) | (a->closed ? 2u : 0u) | (a->apart ? 4u : 0u));
    if (a->has) h = layout_digest_px(h, a->at);
    for (uint32_t i = 0; i < a->n; i++) h = layout_digest_u64(h, (uint64_t)(uintptr_t)a->v[i]);
    return h;
}

/* Opens the walk of one axis of `el`'s area, or of the viewport's over the document it is the root of. */
static bool sa_walk_open_ask(ScrollingAreaWalk *w, lxb_dom_element_t *el, bool vertical, bool viewport)
{
    memset(w, 0, sizeof *w);
    if (viewport) {
        lxb_dom_node_t *doc = lxb_dom_interface_node(lxb_dom_interface_node(el)->owner_document);
        CssPx extent;

        if (!scrolling_area_viewport_ending_edge_ask(doc) || !scroll_bars_window_extent_ask(doc, vertical, &extent)) return false;
        sa_walk_viewport(w, doc, extent, vertical);
    } else {
        sa_walk_element(w, el, vertical);
    }
    return true;
}

bool scrolling_area_question_run(LayoutQuestion q, LayoutAnswer *a)
{
    const bool vertical = ((q.code - 1u) & 1u) != 0, viewport = ((q.code - 1u) & 2u) != 0;
    LayoutWalkCursor c;

    DCHECKF(q.kind == LAYOUT_Q_SCROLLING_AREA && q.element != NULL && q.code == sa_code(vertical, viewport),
            "a scrolling area's body was handed a question of kind %d with parameter %u", (int)q.kind, q.code);
    if (!layout_job_walk_resume(q.kind, q.element, &c) && !sa_walk_open_ask(&c.area, q.element, vertical, viewport)) return false;
    if (!sa_walk_run(q, &c)) return false;
    a->px = sa_walk_extent(&c.area);
    return true;
}

/* The room of the box: its padding box, or the viewport's initial containing block, and with `whole` the bars and gutters too. */
static bool sa_room_ask(lxb_dom_element_t *el, bool vertical, bool viewport, bool whole, CssPx *out)
{
    CssPx bars;

    if (viewport) {
        lxb_dom_node_t *doc = lxb_dom_interface_node(lxb_dom_interface_node(el)->owner_document);

        if (!whole) return scroll_bars_window_extent_ask(doc, vertical, out);
        *out = vertical ? viewport_icb_height(document_active_realm_of(doc)) : viewport_icb_width(document_active_realm_of(doc));
        return true;
    }
    if (!used_value_padding_edge_ask(el, vertical, out)) return false;
    if (!whole) return true;
    if (!scroll_bars_room_ask(el, vertical, &bars)) return false;
    *out = css_px_add(*out, bars);
    return true;
}

bool scrolling_area_overflows_question_run(LayoutQuestion q, LayoutAnswer *a)
{
    const bool vertical = ((q.code - 1u) & 1u) != 0, viewport = ((q.code - 1u) & 2u) != 0, whole = ((q.code - 1u) & 4u) != 0;
    LayoutWalkCursor c;

    DCHECKF(q.kind == LAYOUT_Q_OVERFLOWS && q.element != NULL && q.code >= 1u && q.code <= 8u,
            "whether a box's content is past its edge was asked by a question of kind %d with parameter %u", (int)q.kind, q.code);
    if (!layout_job_walk_resume(q.kind, q.element, &c)) {
        CssPx room;

        if (!sa_room_ask(q.element, vertical, viewport, whole, &room) || !sa_walk_open_ask(&c.area, q.element, vertical, viewport))
            return false;
        c.area.tells = true;
        c.area.ratio = viewport_device_pixel_ratio(
            document_active_realm_of(lxb_dom_interface_node(lxb_dom_interface_node(q.element)->owner_document)));
        c.area.room = sa_device_px(room, c.area.ratio);
    }
    if (!sa_walk_run(q, &c)) return false;
    a->overflows = sa_walk_overflows(&c.area);
    return true;
}

bool scrolling_area_overflows_ask(lxb_dom_element_t *el, lxb_dom_node_t *doc, bool vertical, bool whole, bool *out)
{
    const LayoutQuestion q = layout_question(LAYOUT_Q_OVERFLOWS, el, sa_code(vertical, doc != NULL) + (whole ? 4u : 0u));
    LayoutAnswer a;

    LAYOUT_QUESTION_REPEAT_CHECK(q,
        "Whether a box's content is past its edge was asked in laying that content out with the same bars. Fix it at the rule that "
        "reads the bars: they are tried there, and not asked for.");
    if (!layout_job_ask(q, &a)) return false;
    *out = a.overflows;
    return true;
}
