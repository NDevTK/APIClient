/* CSSOM VIEW §2 "Terminology"'s scrolling area, of an element or a viewport: a fact about a box and everything in it, which
 * scrollWidth and scrollHeight report and every scroll is clamped to.
 *
 * On each axis one edge is the box's own (an element's padding edge, for a viewport the initial containing block's) and the other is
 * the extreme over that box and what is in it, on the side the box's overflow direction names. A box whose containing block (CSS 2.1
 * §10.1) is above an element is not in its area, since scrolling the element does not move it; a viewport has no box above it.
 *
 * What §2 calls each descendant's margin edge is measured as css-overflow-3 §3.3 "Calculating the Scrollable Overflow Area" states it
 * and Chrome 159.0.8154.112 does: the border box where transforms put it, the lines of text that no element is the box of, and in a
 * scroll container the margin edges of its own in-flow content with the container's end padding after them.
 *
 * It carries the facts of the lengths it is made of (core/css/css_length.h): `scrollWidth > clientWidth` is a question the window's
 * size can answer either way. */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_SCROLLING_AREA_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_SCROLLING_AREA_H

#include <stdbool.h>
#include <stdint.h>

#include <lexbor/dom/dom.h>

#include "core/css/css_length.h"
#include "core/layout/layout_question.h"

/* §2's OVERFLOW DIRECTIONS for `el`'s scrolling box, reduced to the one bit every consumer needs: does the
   ENDING edge of the scrolling area sit at the LARGER coordinate on this axis. "A scrolling box of a viewport
   or element has two overflow directions, which are the block-end and inline-end directions for that viewport
   or element", derived through css-writing-modes-4 §6.2 "Flow-relative Directions" over the computed
   `writing-mode` and `direction`.
   IT IS EXPORTED BECAUSE §2's TABLE IS NOT ITS ONLY READER. CSSOM VIEW §6.1 "Element Scrolling Members"' scroll
   an element to x,y states its clamp as four rows over the same fact — "if box has rightward overflow
   direction … if box has leftward overflow direction" — and §6.1's determine the scroll-into-view position
   needs it to know which physical edge is a scrolling box's BEGINNING edge. A second derivation beside this one
   is one direction with two answers, free to disagree about `direction: rtl` in exactly the document where it
   matters. */
bool scrolling_area_ending_edge_at_higher_coordinate(lxb_dom_element_t *el, bool vertical);

/* The scrolling area's extent on one axis, a question of the current layout job (LAYOUT_Q_SCROLLING_AREA): the walk over
   the descendants runs once while the layout stands, however often the box scrolls or a script reads it. False is "not
   yet". The element's row needs an element with an associated box (core/dom/element_view.h's one predicate, §6's own step
   6). The viewport's is of `doc`, a navigable's active document, and is at least the initial containing block, whose edge
   is an operand of §2's extreme. Every box this component cannot place or measure crashes in the component that owns that
   half; there is no fallback extent. */
bool scrolling_area_element_ask(lxb_dom_element_t *el, bool vertical, CssPx *out);
bool scrolling_area_viewport_ask(lxb_dom_node_t *doc, bool vertical, CssPx *out);

/* Whether that area is larger than its box, by whole device pixels as Chrome tells it (LAYOUT_Q_OVERFLOWS): the padding box, or
   with `whole` what it is without its scroll bars and gutters. `doc` is the viewport's document and `el` its root, or NULL. The
   first box found past the edge ends the walk, and the box's own in-flow content goes before the boxes in it: a page that scrolls
   is told by the height it is laid out in alone. */
bool scrolling_area_overflows_ask(lxb_dom_element_t *el, lxb_dom_node_t *doc, bool vertical, bool whole, bool *out);
bool scrolling_area_overflows_question_run(LayoutQuestion q, LayoutAnswer *a);

/* The question's body (core/layout/layout_job.h's LayoutBody), and its walk between two runs. */
bool scrolling_area_question_run(LayoutQuestion q, LayoutAnswer *a);
/* Elements in an answer's storage. */
typedef struct {
    lxb_dom_element_t **v;
    uint32_t            n, cap;
} ScrollingAreaList;
typedef struct {
    lxb_dom_element_t *root;            /* the walk root: the element, or the viewport's document element */
    lxb_dom_node_t    *n;               /* the node whose boxes fold next (the root first); NULL once complete */
    int                stage;           /* which of `n`'s folds is next (scrolling_area.c's SA_STAGE_*) */
    size_t             anon;            /* at that stage, the index of `n`'s next anonymous block box */
    CssPx lo, hi;                       /* the two edges before the walk */
    CssPx best;                         /* the extreme on the ending side so far, where `has` */
    CssPx inner, pad;                   /* where `pads`, that of the root's in-flow content alone, and the padding after it */
    double room, ratio;                 /* where `tells`, the box's extent in device pixels, and how many are in a CSS pixel */
    CssPx floor;                        /* the box's own extent the area cannot be below */
    bool  vertical, ending_at_hi, viewport;
    bool  pads;                         /* the root is a scroll container, whose padding follows its content */
    bool  has;
    bool  reach;                        /* the walk answers LAYOUT_Q_OVERFLOW_REACH of the root */
    bool  closed, apart;                /* …ScrollingAreaReach's */
    bool  tells;                        /* the walk answers LAYOUT_Q_OVERFLOWS */
    ScrollingAreaList found;            /* the boxes the boxes in the root listed, */
    uint32_t taken;                     /* how many of them are folded, */
    ScrollingAreaList above;            /* and those of the root's that are placed against a box above it */
} ScrollingAreaWalk;

/* The boxes and lines in an element, the scrollable overflow of each with them (css-overflow-3 §3.3), reach `at` on one side of one
   axis from the corner of its border box, where any does; and `v` are the boxes in it whose containing block is above it, which are
   left out and which the walk that holds that block folds. `closed` is that it clips the axis, and so holds what it has. `apart`
   is that something in it may be shown outside both, as a hit test (core/layout/hit_test.h) meets it and a scrolling area does not:
   a box fixed to the viewport, one its `position: sticky` or a 3D rendering context places, and what leaves a box with layout
   containment or a replaced element. It is a function of what is in the element, and stands where the element moves. */
typedef struct {
    bool                      has, closed, apart;
    CssPx                     at;
    lxb_dom_element_t *const *v;
    uint32_t                  n;
} ScrollingAreaReach;
/* That of `el`, a box scrolling_area_holds, towards the higher coordinate of the axis with `hi` and else the lower. */
bool scrolling_area_reach_ask(lxb_dom_element_t *el, bool vertical, bool hi, ScrollingAreaReach *out);
/* Whether `el`, which generates a box, is asked how far what is in it reaches: any but a non-replaced inline box and a table's rows
   and columns, whose boxes are placed from the box around them and are in that one's answer with all they hold. */
bool scrolling_area_holds(lxb_dom_element_t *el);
bool scrolling_area_reach_question_run(LayoutQuestion q, LayoutAnswer *a);
bool scrolling_area_reach_same(const ScrollingAreaReach *a, const ScrollingAreaReach *b);
uint64_t scrolling_area_reach_digest(uint64_t h, const ScrollingAreaReach *a);

/* §2's OVERFLOW DIRECTIONS for the VIEWPORT's scrolling box, in the same one bit — does the ENDING edge sit at
   the LARGER coordinate on this axis. §2 gives "a scrolling box of a viewport or element" the same two
   directions, and css-writing-modes-4 §8 "The Principal Writing Mode" is what a VIEWPORT has them by: §8.1
   "Propagation to the Initial Containing Block" says the principal writing mode "is propagated to the initial
   containing block and to the viewport, thereby affecting … the scrolling direction of the viewport".
   IT IS EXPORTED BECAUSE §2's TABLE IS NOT ITS ONLY READER, exactly as the element form above is: §6.1's clamp
   and its scroll-into-view position ask a viewport's overflow directions with no scrolling area in hand. It
   lives here rather than in each of them because §8's HTML special case — a `body` child's COMPUTED values
   standing in for the root's USED ones — is the whole content of the answer, and a second copy is one direction
   with two answers, free to disagree about `<html><body dir=rtl>` in exactly the document where it matters. */
bool scrolling_area_viewport_ending_edge_at_higher_coordinate(lxb_dom_node_t *doc, bool vertical);

/* The computed styles the entry above reads, asked under the caller's resting drive (cssom_style_ask): the root's,
   and the body's with its ancestors' for §8's "display value is not none". False ("not yet") when a build parked
   or a question was left suspended; the caller's step rests and asks again. */
bool scrolling_area_viewport_ending_edge_ask(lxb_dom_node_t *doc);

/* css-writing-modes-4 §8 "The Principal Writing Mode"'s element: the root's first `body` child where it has a
   box, otherwise the root. Asserts `doc` has a document element. §8.1 "Propagation to the Initial Containing
   Block" makes its values the initial containing block's and the viewport's. */
lxb_dom_element_t *scrolling_area_principal_writing_mode_element(lxb_dom_node_t *doc);

#endif
