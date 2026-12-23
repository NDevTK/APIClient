/* CSSOM VIEW §2 "Terminology" — THE SCROLLING AREA OF AN ELEMENT, which is the first geometry in this engine
 * that is a fact about a box AND ALL OF ITS DESCENDANTS rather than about one box.
 *
 * WHY IT IS A COMPONENT AND NOT ARITHMETIC INSIDE §6's `scrollWidth`. §2 states the scrolling area once and
 * three separate algorithms read it: §6's `scrollWidth`/`scrollHeight` step 7 returns its width and height,
 * §6's `scrollTop`/`scrollLeft` setter's last steps ask whether the element "has a scrolling box" and "has any
 * overflow", and §3.1's perform a scroll clamps a requested position into it. A second copy inside whichever
 * of those was written first is one rectangle with two derivations, free to disagree about which descendants
 * are in it.
 *
 * §2's TABLE IS FOUR ROWS AND ONE SHAPE. On each axis one side of the scrolling area is the element's OWN
 * padding edge and the other is the extreme over that padding edge and "the … margin edge of all of the
 * element's descendants' boxes, excluding boxes that have an ancestor of the element as their containing
 * block". Which side is which is the scrolling box's OVERFLOW DIRECTIONS, which §2 defines as "the block-end
 * and inline-end directions for that viewport or element" — css-writing-modes-4 §6.2 "Flow-relative
 * Directions" over the computed `writing-mode` and `direction`. So the WIDTH is a function of the inline-end
 * direction alone and the HEIGHT of the block-end direction alone, and the two never enter each other's
 * answer.
 *
 * What §2 calls each descendant's margin edge is measured as css-overflow-3 §3.3 "Calculating the Scrollable Overflow Area" states
 * it and Chrome 159.0.8154.112 does: the border box where transforms put it, and in a scroll container the margin edges of its
 * own in-flow content with the container's end padding after them.
 *
 * THE EXCLUSION IS §10.1's CONTAINING BLOCK AND NOT A DEPTH TEST. A descendant whose containing block is an
 * ANCESTOR of this element is laid out against a rectangle this element does not own — an absolutely
 * positioned box whose nearest positioned ancestor is above it — so scrolling this element would not move it
 * and §2 leaves it out. A descendant whose containing block is this element, or any box inside it, is in.
 * core/layout/used_value.h answers which, per element, and crashes for the cases it does not decide, so this
 * component states the test and owns none of it.
 *
 * A DESCENDANT'S BOX IS REACHED TWO WAYS, BECAUSE ONE OF THEM HAS NO ELEMENT. Most of "the element's
 * descendants' boxes" are an element's principal box and are placed by core/layout/flow_position.h, one per
 * node the walk passes. The box around a TEXT RUN is not: CSS 2.2 §9.2.2.1 "Anonymous inline boxes" generates
 * it, so no element names it and nothing can be asked where it is. It is reached instead through the block
 * container that establishes the inline formatting context it is flowed into (CSS 2.2 §9.4.2, classified by
 * core/layout/block_flow.h), which core/layout/line_box.h answers for the whole context at once — the only
 * shape the question has, since which line a run's fragments land on depends on every character before them.
 * A TEXT RUN IS THE COMMON CASE AND NOT AN EDGE ONE, which is why it is worth two routes: `verylongword` in a
 * narrow box is the overflow `scrollWidth > clientWidth` is usually asked about, and it contributes nothing to
 * §10.6.3's height, so nothing else in this engine would ever have measured it.
 *
 * WHY IT IS NOT THE PADDING EDGE'S EXTENT, which is the one wrong answer that would pass every presence test.
 * core/layout/used_value.h computes the distance between two parallel edges of ONE box and CSSOM VIEW §6's
 * `clientWidth` reports it. §2's right edge is a right-most POSITION over this box and every descendant's, so
 * it needs each of those boxes PLACED — core/layout/flow_position.h — and an extent locates nothing. A
 * `scrollWidth` that answered the padding extent would equal `clientWidth` for every element in every
 * document, which is exactly the state a page tests for when it asks whether its content overflows.
 *
 * IT IS BOTH OF §2's TABLE COLUMNS, WHICH DIFFER IN EXACTLY TWO PLACES AND SHARE EVERYTHING ELSE. This used to
 * be the element's column alone and said core/frame/viewport.h owned the other — "two columns, two derivations,
 * one term" — which is the shape §2 is written to avoid: the two columns are one table because one walk answers
 * them, and the second derivation is what let the viewport's answer sit at the initial containing block long
 * after this file could have extended it. The two differences, read off §2's own rows:
 *   (1) THE BEGINNING EDGE. An element's is "the element's top padding edge"; a viewport's is "the top edge of
 *       the initial containing block", and the extreme on the other side is taken over THAT edge rather than
 *       over a padding edge — "the bottom-most edge of the bottom edge of the initial containing block and the
 *       bottom margin edge of all of the viewport's descendants' boxes". CSS 2.2 §10.1 "Definition of
 *       'containing block'" anchors the ICB "at the canvas origin" and core/layout/flow_position.h places every
 *       box in the ICB's own coordinate space, so those two edges are the coordinate 0 and the ICB's own extent.
 *   (2) THE EXCLUSION. The element's column ends "excluding boxes that have an ancestor of the element as their
 *       containing block"; THE VIEWPORT'S COLUMN HAS NO SUCH CLAUSE, in any of §2's four rows. That is not an
 *       omission to be read as an oversight — a viewport has no ancestor for a box's containing block to be, so
 *       the clause has nothing to say and §2 does not write it. The walk below therefore takes the exclusion
 *       ANCHOR as its own parameter rather than a flag, so the viewport's row states the absence by having no
 *       anchor to exclude under.
 * WHOSE DESCENDANTS: a viewport's are every box in the document, so the walk is entered at the DOCUMENT ELEMENT
 * with the root's OWN margin edge folded in beside them — the root element is one of the viewport's descendants,
 * and it is the one box the subtree walk cannot contribute for itself.
 *
 * A `CssPx` FOR core/layout/used_value.h's REASON: every operand is a used value or a placed coordinate whose
 * chain bottoms out in the initial containing block, so the extent carries the viewport's environment fact and
 * `el.scrollWidth > el.clientWidth` is a comparison the environment can answer either way. */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_SCROLLING_AREA_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_SCROLLING_AREA_H

#include <stdbool.h>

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

/* The question's body (core/layout/layout_job.h's LayoutBody), and its walk between two runs. */
bool scrolling_area_question_run(LayoutQuestion q, LayoutAnswer *a);
typedef struct {
    lxb_dom_element_t *root;            /* the walk root: the element, or the viewport's document element */
    lxb_dom_element_t *exclude_under;   /* the element for its own row; NULL for the viewport's */
    lxb_dom_node_t    *n;               /* the node whose boxes fold next (the root first); NULL once complete */
    int                stage;           /* which of `n`'s folds is next (scrolling_area.c's SA_STAGE_*) */
    size_t             anon;            /* at that stage, the index of `n`'s next anonymous block box */
    CssPx lo, hi;                       /* the two edges before the walk */
    CssPx best;                         /* the extreme on the ending side so far */
    CssPx inner;                        /* where `pads`, that of the root's in-flow content alone */
    CssPx floor;                        /* the box's own extent the area cannot be below */
    bool  vertical, ending_at_hi, viewport;
    bool  pads;                         /* the root is a scroll container, whose padding follows its content */
    bool  overflow;                     /* the walk is for one edge of the root and all that reaches out of it */
} ScrollingAreaWalk;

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
