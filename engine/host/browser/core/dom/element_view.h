/* CSSOM VIEW §6 — EXTENSIONS TO THE ELEMENT INTERFACE, which is how a page reads an element's geometry, and
 * the file that has to say what geometry this engine HAS.
 *
 * THE BOX MODEL THIS ENGINE ACTUALLY HAS, stated once here because every member below is a branch over it and
 * because two of this engine's components had already answered it in opposite directions:
 *
 *   A BOX EXISTS wherever a user agent would generate one. HTML §15.1 Introduction defines it: "An element
 *   is being rendered if it has any associated CSS layout boxes", so §6's "associated box" and HTML's "being
 *   rendered" are ONE predicate under two names, and `element_view_has_box` below is that one predicate. It
 *   is decided from the element's connectedness, from whether its node document is some navigable's ACTIVE
 *   document and is being presented (viewport.h's `viewport_exists`), and from the COMPUTED `display` of the
 *   element and of its ancestors (core/css/css_computed_value.h) — `none` on any of them, or `contents` on
 *   the element itself, and there is no box. §15.3.1's UA-stylesheet rule for the `hidden` content attribute
 *   is one input to that value and is applied where every other UA rule is, in the cascade, rather than a
 *   second time here.
 *
 *   AN EXTENT AND A POSITION ARE TWO ANSWERS AND THEY COME FROM TWO COMPONENTS, and that split is what decides
 *   which §6 member below answers and which one crashes. It is not this component's distinction; it is the
 *   spec's own. An EXTENT is a distance between two parallel edges of ONE box, and core/layout/used_value.h
 *   computes those: CSS 2 §10's used value of every box-model length, over §10.1's containing block, and over
 *   them css-sizing §5's border box and CSS 2 §8.1's PADDING and BORDER EDGES. A POSITION is a coordinate in
 *   another box's space, so it needs §9.4.1's flow layout to PLACE a box inside the containing block §10.1
 *   gives it — the extent chain answers a rectangle's width and says nothing about where anything sits — and
 *   core/layout/flow_position.h is the component that owns it. WHAT STOOD HERE SAID THAT COMPONENT "ANSWERS
 *   EXACTLY ONE BOX TODAY, THE ROOT ELEMENT", and that has been false since the in-flow child walk landed: the
 *   root is §10.1's first case (its containing block is the initial containing block, "anchored at the canvas
 *   origin", reduced by §9.4.1's two placement rules and §8.3.1's "margins of the root element's box do not
 *   collapse" to the root's own two used margins) and it is the BASE CASE of an induction that now runs —
 *   every in-flow block-level box is placed at its containing block's origin plus §8.1's leading border and
 *   padding plus core/layout/block_flow.h's stack of the preceding siblings' used heights with §8.3.1's
 *   collapsing between them. That was the one subproblem §10.6.3's content-based height was waiting on too,
 *   and building it built both. What still crashes there is named per box and not per component: a float is
 *   §9.5's own positioning, a table-internal box
 *   is §17.5 "Visual layout of table contents"' grid, and an atomic `inline-table`/`inline-flex`/`inline-grid`
 *   waits on a number its own module owns. AN OUT-OF-FLOW BOX WAS IN THAT LIST TOO and its retired entry read
 *   "§9.3.2's offsets over a static position" — which was never a missing piece but a composition, and it is
 *   built: CSS 2.1 §10.3.7 and §10.6.4 solve the offsets (core/layout/used_value.h) over the would-be position
 *   §9.4.1's own walk reads out for a child §10.6.3 skips (core/layout/block_flow.h).
 *   AN INLINE BOX WAS IN THAT LIST AND IS NOT ANY MORE, and the retired reason is kept because it is the one a
 *   reader re-derives: §9.4.2 "Inline formatting contexts" IS a different positioning scheme from §9.4.1's
 *   stacking, so an inline box genuinely could not be placed by the induction above — and it is placed by that
 *   other section now, through core/layout/line_box.h, with flow_position.h composing the coordinate out of the
 *   FIRST fragment for a `display: inline` box, for a replaced element and for both halves of `inline-block`.
 *   Following the retired sentence would build a placement this engine has.
 *   SO §6 SPLITS EXACTLY THERE, and each member's own text says which side it is on. `clientTop`/`clientLeft`
 *   are neither — §6 defines them as a COMPUTED VALUE, core/css/css_computed_value.h's `border-*-width`, and
 *   not as a geometry at all. `clientWidth`/`clientHeight` ask for "the unscaled width of the PADDING EDGE",
 *   which is an extent, and are answered. `scrollWidth`/`scrollHeight` and the `scrollTop`/`scrollLeft` setter
 *   reach for the element's SCROLLING AREA, which §2 defines by four edges over this box AND every
 *   descendant's — a rectangle over a whole SUBTREE, which is core/layout/scrolling_area.h and is why
 *   `scrollWidth` is a member of this section that reaches a different component from `clientWidth`'s.
 *   `getClientRects()` asks for a
 *   BORDER AREA, which is one box's extent at one box's position, and is now written as exactly that: both
 *   operands are asked for, in that order, and whichever is unbuilt is the crash. An extent cannot stand in for
 *   a position, which is the one way this component could go wrong now that it has one.
 *   THE EXTENTS ARE NO LONGER BLOCKED ON THE SAME THING THE POSITIONS ARE, and that is what separated the two
 *   queues: a `width: auto` box is CSS 2.1 §10.3.3's constraint equation, which used_value.c now solves against
 *   §10.1's containing block down to the ICB at its base, so `clientWidth` answers for an ordinary box. THE
 *   POSITIONS HAVE SINCE CAUGHT UP for the ordinary box as well (§9.4.1's stacking, above), and the rectangle
 *   over a SUBTREE has followed them: §2's scrolling area is derived, so `scrollWidth` answers and the setter's
 *   step 10 decides its own overflow disjunct out of it. What still crashes here names a term the cascade never
 *   carried or an algorithm outside this section rather than "there is no layout": `getClientRects()` wants
 *   step 3's transforms APPLIED, and §6's own last step — the setter's, the three scroll members' and
 *   `scrollIntoView`'s, one site — RUNS: §6.1 Element Scrolling Members' SCROLL AN ELEMENT (where "to scroll an
 *   element … to x,y" is stated) clamps into §2's scrolling area and terminates at §6.1's own resolved-Promise
 *   exit whenever the clamped position is the one the element already has, which is every element whose
 *   scrolling area equals its padding box. What is left is a scroll position held as PER-FLOW STATE and §3.1
 *   Scrolling's PERFORM A SCROLL over it, and that pair is one crash in core/dom/element_scrolling.c rather
 *   than a member's. CSSOM VIEW §7's offset family is the measure of
 *   how far that is: core/html/html_element_view.c reports `offsetWidth` and `offsetTop` for an ordinary box
 *   out of these same two components, because §7's own text says UNSCALED and IGNORING TRANSFORMS where §6's
 *   step 3 says apply them.
 *
 * THOSE ARE TWO DIFFERENT ANSWERS AND THE SPEC ASKS THEM SEPARATELY, which is the whole reason this component
 * can answer anything at all. §6's algorithms use box EXISTENCE as a gate and then, in several branches, route
 * around the box entirely to the VIEWPORT: `clientWidth` on the root element returns the viewport width and
 * never looks at the root's box; `scrollWidth` on the root returns max(the viewport's scrolling area, the
 * viewport) and never looks at a descendant. Those branches are answered here, for real. A branch that reaches
 * the element's own box is answered when what it wants is an EXTENT — `clientWidth` on an ordinary box is CSS
 * 2.1 §8's padding edge over §10's used values — and DFAILs when what it wants is a POSITION, naming the layout
 * it needs. Neither ever answers a zero standing in for a number this engine does not have, which is the stub
 * §NO STUBS is about.
 *
 * WHAT WAS SAID HERE BEFORE, AND WHICH HALF OF IT WAS WRONG. viewport.c's §2 derivation said "this engine
 * generates no boxes — there is no layout", and core/html/focus.c's §6.6.2 row 1 said a connected element that
 * is not `hidden` IS being rendered. Both cannot be true. The second is the correct one — a UA generates a box
 * for the root element of a document it is presenting, and this engine presents every document it holds
 * (page_visibility.c and focus.c both already commit to that) — so it is the one that survives, and it is now
 * ONE function rather than a private static in the focus model. What survives of the first is the part that was
 * really about GEOMETRY and not about existence: no box in this model had a margin edge, so nothing extended the
 * ICB, and viewport.c's scrolling area was exactly the ICB.
 * THAT SECOND HALF IS GONE, AND THE TWO STEPS THAT REMOVED IT ARE NAMED HERE RATHER THAN LEFT TO BE
 * RE-DERIVED. core/layout/flow_position.h places the ROOT ELEMENT's border box and core/layout/used_value.h
 * measures it, so a box in this model has a margin edge — and `html { height: 2000px }` puts that edge below
 * the ICB's bottom, which is exactly CSSOM VIEW §2's condition for the viewport's SCROLLING AREA to be taller
 * than the ICB ("the bottom-most edge of the bottom edge of the initial containing block and the bottom margin
 * edge of all of the viewport's descendants' boxes"). §2's viewport row is built over that placement, so
 * viewport.c no longer derives the two as equal; and THE SENTENCE THAT FOLLOWED FROM IT — THE VIEWPORT'S ONE
 * VALID SCROLL POSITION THAT EVERY SCROLL MEMBER HERE READS — WENT WITH IT.
 *
 * Both kinds of scroll position are per-flow state that CSSOM VIEW §3.1 "Scrolling"'s perform a scroll writes:
 * the viewport's in core/frame/viewport.h, an element's in core/dom/element_scroll_position.h. The members here
 * that route to the window (the `scrollTop` getter's steps 5 and 6, the setter's steps 8 and 9) read and move
 * the first; every element member (the `scrollTop`/`scrollLeft` setter, `scroll()`/`scrollTo()`/`scrollBy()`,
 * `scrollIntoView()`) converges on §6.1's one perform-a-scroll step for the second.
 *
 * THE CONCOLIC POLICY IS INHERITED, NOT RE-DECIDED. A member that reports the viewport's size reports a UA
 * CHOICE, so it carries the modelled geometry as the EXAMPLE of a concolic minted through viewport.h's one seam
 * — `document.documentElement.clientWidth` is the most common way a bundle asks how wide the viewport is, and a
 * bare number there deletes a responsive bundle's mobile world exactly as a bare `innerWidth` would. It is a
 * length less the scroll bars layout found (core/layout/scroll_bars.h), so it derives from the initial containing
 * block's fact as every box in the window does. A member whose answer the model DERIVES otherwise —
 * every scroll position here — stays concrete, for the reason viewport.h gives: a fact with a writer is per-flow
 * state in the COW delta, not an environment source. Nothing in this file branches in C on a concolic.
 *
 * AND A RECTANGLE IS THE SAME SPLIT AGAIN, WHICH IS WHY `getClientRects` AND `getBoundingClientRect` ARE HERE
 * RATHER THAN ON THE ABSENT LIST. getClientRects' STEP 1 — "if the element does not have an associated box
 * return an empty DOMRectList" — is decided by the predicate above and by nothing else, and get-the-bounding-box
 * then answers an empty list with "a DOMRect object whose x, y, width and height members are zero". That is a value
 * the SPEC computes, identically in every user agent, for every element that generates no box; it is not a zero
 * standing in for a number this engine does not have, and it is CONCRETE for viewport.h's reason — a domain of
 * one point has no arm to explore. That branch is most of what a lazy-loading bundle measures before it
 * inserts anything.
 * STEP 3 IS WRITTEN AS ITS OWN THREE OPERANDS AND CRASHES ON WHICHEVER IS UNBUILT, which is the difference
 * between naming a missing capability and shrugging at "there is no layout". The fragment COUNT is decided
 * first (an inline box is one fragment per line box, a `table` is step 3's own table-plus-caption pair, and
 * nothing else in this model is more than one); then the border area's two EXTENTS, which crash inside
 * used_value.h for a box §10 does not size; then its POSITION, which flow_position.h answers for an in-flow box
 * — block-level through §9.4.1's stacking, inline-level through §9.4.2's line boxes — and refuses for a float,
 * an out-of-flow box, a table-internal box, an atomic `inline-table`/`inline-flex`/`inline-grid` and a vertical
 * writing mode, each naming its own section. THE INLINE TERM STOOD IN THAT REFUSAL LIST AND IS FALSE: a
 * `display: inline` box and both halves of `inline-block` are PLACED, so what that clause named as the last
 * blocker for every member reaching a position — and it is most of what a page clicks — had already been built.
 * Then step 3's FIRST CONSTRAINT, "apply the
 * transforms that apply to the element and its ancestors", which has no computed `transform` to apply and
 * crashes naming the computed-value rule css_computed_value.c's own transform crash already asks for. A
 * rectangle reported without that last one would be a WRONG rectangle rather than an absent one — an author's
 * declaration silently dropped — which is why it is a crash.
 *
 * A BOX'S GEOMETRY IS NOT A UA CHOICE, so it is not the kind of thing a concolic answers, and the padding edge
 * is now the case that DEMONSTRATES that rather than the case that postponed it. viewport.h states the test: a
 * member is an environment SOURCE when the model PICKED one point out of a range the environment leaves free
 * (the viewport's size, the device pixel ratio, the refresh rate), and CONCRETE when it DERIVED the only value
 * the rest of the model permits. A box's size and position are neither — they are what a LAYOUT determines from
 * this tree and this cascade — so `clientWidth` on a `width: 100px; padding: 10px` box reports 120 CONCRETELY,
 * a number computed from the author's own declarations through used_value.h and not one picked out of a range.
 * Where that layout is still unbuilt the member CRASHES, and the same reasoning is why: a concolic there would
 * put an engine's own missing component under the vocabulary reserved for what the environment does not tell
 * us, invent an example for `rect.top` that nothing computed, and silence the crash that is the only thing
 * asking for the layout to be built.
 * THAT EDGE IS CROSSED NOW, AND IT IS USED_VALUE.H'S CROSSING AND NOT THIS FILE'S. A `width: auto` box resolves
 * through CSS 2.1 §10.3.3's constraint equation against §10.1's containing block, whose chain bottoms out in
 * the ICB — so an ordinary `div`'s padding edge carries the viewport's domain and `clientWidth` reports a
 * concolic for it, while the `width: 100px; padding: 10px` box above still reports a concrete 120. Neither is a
 * decision made here: the used value carries the fact it derives from (css_length.h), `ev_length_long` rounds
 * the EXAMPLE and hands the pair to viewport.h's one seam, and a box whose size the author pinned arrives with
 * no fact to mint. Propagation from the operand, never a second policy.
 *
 * WHAT IS HONESTLY ABSENT: `checkVisibility` and `currentCSSZoom`. `checkVisibility` needs a flat-tree walk
 * over computed `content-visibility`, `visibility` and `opacity`, and this engine's cascade carries none of the
 * first; `currentCSSZoom` needs css-viewport's effective zoom.
 *
 * `scrollIntoView` WAS ON THAT LIST AND THE REASON GIVEN WAS THE RIGHT ONE — §6.1 gives it two algorithms of
 * its own, and neither is expressible while an element has no ASSOCIATED SCROLLING BOX. That absence is now
 * FILLED rather than worked around: CSSOM VIEW never defines "scrolling box", the definition it reaches for is
 * css-overflow-3 §3.1 "Managing Overflow: the overflow-x, overflow-y, and overflow properties"' SCROLL
 * CONTAINER, and core/layout/scroll_container.h is that one sentence with its `Applies to:` line asked. With it
 * the ancestor walk has a predicate to select on, DETERMINE THE SCROLL-INTO-VIEW POSITION has a rectangle to
 * align against (css-overflow-3 §2.3 "Scrolling Overflow" makes a scroll container's scrollport its PADDING
 * BOX), and both live in core/dom/element_scrolling.h. `scrollTop`'s own step 10 gained the same answer, so the
 * disjunct it used to reach past — "the element has no associated scrolling box" — is decided rather than
 * folded into the crash beside it.
 *
 * WHAT WAS ON THAT LIST AND SHOULD NOT HAVE BEEN: `scroll`, `scrollTo` and `scrollBy`, which stood here as
 * "§6's Promise-returning form of the setter below" that "arrive with the Promise the perform-a-scroll steps
 * return". The first half is right and the second was over-broad by nine of §6's eleven steps. Only step 11
 * performs a scroll. Steps 3 through 9 are the four questions this component already answers plus the two
 * VIEWPORT routes the setter beside them was already taking — a root element scrolls the window, and so does a
 * quirks-mode body that is not potentially scrollable — and §6's own steps 4, 5, 7 and 10 RETURN A RESOLVED
 * PROMISE with no scroll at all. A member is absent when its ALGORITHM cannot run, never when its last step
 * cannot; the ones that reach step 11 crash there exactly as the setter does, and that crash is now one site
 * for both. Reading a member's hardest step as the member is how a buildable one stays on an absent list. */
#ifndef ENGINE_HOST_BROWSER_CORE_DOM_ELEMENT_VIEW_H
#define ENGINE_HOST_BROWSER_CORE_DOM_ELEMENT_VIEW_H

#include <stdbool.h>
#include <stdint.h>
#include <lexbor/dom/dom.h>
#include "quickjs.h"
#include "core/css/css_length.h"

/* Declared once per AGENT — the two settable attributes' setter ids. Called from element_init, so no host has a
   line to remember. */
void element_view_init(JSContext *ctx);
/* §6's `partial interface Element`, for ONE realm — installed on the prototype element.c has just built, the
   way §4.9's other partial interfaces are. It is per realm because its answers are: a child navigable's
   viewport is 300 CSS pixels wide and the top-level traversable's is 1280, and a C member runs in the realm
   that DEFINED it. */
void element_view_install(JSContext *ctx, JSValueConst proto);
void element_view_free(void);

/* HTML'S "BEING RENDERED" AND CSSOM VIEW'S "HAS AN ASSOCIATED BOX" — one predicate, one answer, for every
   standard in this engine that asks it. See the header above for what decides it. It reads the COMPUTED
   `display` of the element and of every ancestor, so an author rule, an inline style and the UA sheet all
   participate through the one cascade; what it still cannot see is a box that a LAYOUT would decline to
   generate for a reason other than `display` — which is the same narrowing this whole component states, never
   a wider answer than a laying-out browser's. `n` must be an element. */
bool element_view_has_box(const lxb_dom_node_t *n);

/* The author matches element_view_has_box reads for `n` (an element), asked under the caller's resting drive
   on its entered layout job: false when a build parked or a query container's extent left a question
   suspended, which the drive's end computes, and the caller's step rests and asks again; true once
   element_view_has_box answers on that job without matching anything. */
bool element_view_box_tests_ask(const lxb_dom_node_t *n);

/* Whether the body element `body` is potentially scrollable (CSSOM View §2 "Terminology") in some axis, its parent's
   `overflow: clip` read as `hidden`, which is §5's scrollingElement question alone. Asked on a layout job on which
   element_view_box_tests_ask(body) answered true. */
bool element_view_body_scrollable(lxb_dom_node_t *body);

/* css-display-3 §2.5 "Box Generation: the none and contents keywords"' OTHER HALF — whether ANY box is
   generated anywhere in `n`'s subtree, `n`'s own included. §2.5 states its two keywords apart and the
   difference is exactly a subtree: `none` is "the element and its descendants generate no boxes or text
   sequences", while `contents` is "the element itself does not generate any boxes, but its children and
   pseudo-elements still generate boxes and text sequences as normal". The predicate above answers `false` for
   BOTH, because it is asked about one element's own box; a WALK over a subtree needs them apart, because one
   of them is a reason to stop descending and the other is a reason to keep going.
   IT IS EXPORTED BECAUSE READING `element_view_has_box` AS THE SUBTREE ANSWER IS A SILENT WRONG ONE, and it
   has been made: a walk that guarded its per-ELEMENT step with the predicate above and descended
   unconditionally reached the TEXT inside every `<script>`, `<style>`, `<title>` and `<head>` in every
   document — HTML §15.3.1 Hidden elements puts `display: none` on all fourteen — and asked the layout where
   that run's boxes were. §2.5 says there are none, and the run is not the crash's subject: a run whose
   SUBTREE generates no boxes and a run whose formatting context this engine cannot name are two different
   facts, and a walk that cannot tell them apart reports the second for the first.
   IT ANSWERS THE SAME THREE PRELIMINARIES the predicate above does — connected, in a document some navigable
   is presenting, and no `display: none` on the element or on any ancestor — and `element_view_has_box` is now
   written as this plus §2.5's `contents` test on the element itself, so the two cannot come apart. `n` must be
   an element. */
bool element_view_subtree_has_boxes(const lxb_dom_node_t *n);

/* §6's `scrollTop`/`scrollLeft` GETTER AS THE INTERNAL ALGORITHM — §2 Terminology's own rule that a member
   "said to call another method or attribute" invokes the INTERNAL API and never the page-visible one, so a page
   that overwrites `Element.prototype.scrollTop`'s getter cannot change what §6.1's algorithms measure. `vertical`
   selects `scrollTop`. It answers a `double` rather than a JSValue for the reason element_view.c states at its
   own pair: the callers need the NUMBER, and reading a JSValue back out of the member is the shape that lets a
   page decide what an engine algorithm measures. `el` must be an element. */
double element_view_scroll_position(lxb_dom_element_t *el, bool vertical);

/* §6's `getClientRects()` AS THE INTERNAL ALGORITHM, which §2 says a caller "said to call another method"
   invokes, so a page that overwrites `Element.prototype.getClientRects` cannot change what its callers measure.
   §6's own members and §9's Range members are its callers, each a step machine owning a layout job:
   - `ask` runs the box tests and step 3's layout under the caller's resting drive `d` on its entered job. False
     ("not yet") when the activation must rest, with its questions suspended on the job.
   - `px`, after `ask` answered true in the same activation and inside the job, stores a newly allocated array of
     client rectangles (x, y, width, height) at `*out`, which the caller frees, and answers its count.
   - `rect_mint` mints one such rectangle as a DOMRect in `rctx`; a list member's realm is the element's
     relevant realm (its node document's), so a child navigable's rectangles are the child's DOMRects. */
struct LayoutJobDrive;
bool element_view_client_rects_ask(lxb_dom_element_t *el, struct LayoutJobDrive *d);
size_t element_view_client_rects_px(lxb_dom_element_t *el, CssPx (**out)[4]);
JSValue element_view_rect_mint(JSContext *rctx, const CssPx r[4]);

/* CSSOM View §9 "Extensions to the Range Interface"'s rectangles for Text node `text` over its code units
   `[start, end)` (core/layout/line_box.h's `line_box_text_fragments_ask`), with `ask` and `px` used as the two
   entries above are; the count may be zero. */
bool element_view_text_rects_ask(const lxb_dom_node_t *text, uint32_t start, uint32_t end,
                                 struct LayoutJobDrive *d);
size_t element_view_text_rects_px(const lxb_dom_node_t *text, uint32_t start, uint32_t end, CssPx (**out)[4]);
/* The rectangle, without a width and as tall as its line, of a caret at `offset` in `n`, a Text node, or before `n`, a `br`,
   used the same way: `px` answers false where `n` is in no line. */
bool element_view_caret_rect_ask(const lxb_dom_node_t *n, uint32_t offset, struct LayoutJobDrive *d);
bool element_view_caret_rect_px(const lxb_dom_node_t *n, uint32_t offset, CssPx out[4]);

/* §6's get the bounding box, steps 3 and 4, over `n` > 0 client rectangles (each x, y, width, height), into
   `out` in the same order. §9's Range getBoundingClientRect() writes the same two steps out again over its own
   list, so it reduces through this. */
void element_view_bounding_box_of(const CssPx (*r)[4], size_t n, CssPx out[4]);

/* §6's GET THE BOUNDING BOX AS THE INTERNAL ALGORITHM, answering in css_length.h's vocabulary rather than as a
 * DOMRect — `out` is filled with x, y, width and height in CLIENT COORDINATES, in that order.
 *
 * IT IS A SECOND ENTRY AND NOT A SECOND ANSWER, and the reason it exists is the reason `CssPx` exists. A caller
 * that must COMPARE two rectangles has to do it on the EXAMPLES, in C, with the environment facts still
 * attached: Intersection Observer §3.2.10 takes a rectangle's area (step 9), intersects two of them (its step 8
 * calls §3.2.7) and divides one area by another (step 12), and every one of those is a C comparison that must
 * not fork and must not lose the domain either. A rectangle handed over as a DOMRect has already crossed
 * viewport.h's seam — its numbers are the page's, and asking C for `rect.width` back would either branch on
 * unknown external input or throw the fact set away. So the rectangle stops here for an engine-internal caller
 * and is minted only where it becomes an entry's `boundingClientRect`.
 *
 * The FOUR NUMBERS are the same derivation `getBoundingClientRect` reports: one client-rect list in this
 * vocabulary and one reduction of it (element_view.c). `el` must be an element. */
void element_view_bounding_box_px(lxb_dom_element_t *el, CssPx out[4]);
/* Named residual. Not covered: this entry's caller Intersection Observer lays out to completion in a drive of
   its own, so it does not rest where the page's own `getBoundingClientRect` does (paint and scrollIntoView ask
   first, and read through the served entry below). Next diff builds: `element_view_client_rects_ask` above,
   asked by its step machine before it reads.
   Absence shows as: a REST_UNIT_LAYOUT_WORK unit over the quantum inside it. */
/* The plane an element's transform lays it and its content on, for the painter: the element, and what is added to a place in
   the layout it is the root of, its own scroll position taken off, and where its border box's corner then is. NULL in place of
   one is the client coordinates. The element is one css_transform_paints_apart answers for. */
typedef struct {
    lxb_dom_element_t *root;
    CssPx x, y;
    double corner[2];
} ElementViewFrame;

/* The frame of `root`, one css_transform_paints_apart answers for, into `out`, and where client point (x, y) is on its plane into
   `at`, for a caller that tests the point against rectangles read in the frame. False where the plane has no such point: it is
   seen edge on, or the point is past its horizon. The caller has asked element_view_layout_point_ask(root). */
bool element_view_frame_point(lxb_dom_element_t *root, double x, double y, ElementViewFrame *out, double at[2]);
/* element_view_client_rects_px in `frame`, NULL for the client coordinates. */
size_t element_view_client_rects_in_px(const ElementViewFrame *frame, lxb_dom_element_t *el, CssPx (**out)[4]);

/* The frame of `el` into `out`, and into `m`, row by row, the 3x3 matrix from a point of it to one of `outer`, the frame `el`
   is painted in, with the facts it was read from in `*env`. The matrix of a scale by one factor, a mirroring or a quarter
   turn has no translation, which is the frame's own offset: it then takes whole pixels to whole pixels. The corner under any
   other affine map is at a whole device pixel, and its matrix has the rest. `asker` asked `el`'s client rectangles first in this
   job. */
void element_view_frame_enter(const ElementViewFrame *outer, lxb_dom_element_t *el, ElementViewFrame *out, double m[9],
                              CssEnvSet *env, const char *asker);

/* The same read in `frame`, for a caller whose `asker` asked `el`'s client rectangles first in this job: asserted served
   (core/layout/layout_job.h's LayoutJobServed). */
void element_view_bounding_box_served_px(const ElementViewFrame *frame, lxb_dom_element_t *el, CssPx out[4], const char *asker);

/* The rectangle `el`'s background and borders are painted in, served the same way: its bounding box, and for a table
   the table box alone, which CSS 2.1 §17.4 gives both and the bounding box holds with the captions. */
void element_view_border_box_served_px(const ElementViewFrame *frame, lxb_dom_element_t *el, CssPx out[4], const char *asker);

/* The client point (x, y) in the space `el` is laid out in, the initial containing block's with no scroll position and
   no transform: the inverse of what maps `el`'s client rectangles. It is the point itself where a transform on the way
   has no inverse, and the answer is false. `ask` asks the layout it reads, as element_view_client_rects_ask does. */
bool element_view_layout_point_ask(lxb_dom_element_t *el);
bool element_view_layout_point_px(lxb_dom_element_t *el, CssPx x, CssPx y, CssPx out[2]);

/* The rectangle `el`'s content clip clips to (CSSOM View's content clip, css-overflow-3 §3.1), in client
   coordinates as the entry above answers, x, y, width and height into `out`: the padding box, which
   Intersection Observer §2.2 names the padding area. A table's is Chrome 155's (element_view.c).
   Precondition, asserted: `el` generates a box that is not an inline box. */
void element_view_overflow_clip_rect_px(lxb_dom_element_t *el, CssPx out[4]);
/* The same read, for a caller whose `asker` asked `el`'s client rectangles first in this job, as
   element_view_bounding_box_served_px is of the bounding box. */
void element_view_overflow_clip_rect_served_px(const ElementViewFrame *frame, lxb_dom_element_t *el, CssPx out[4],
                                               const char *asker);

/* The smallest rectangle enclosing all `n` > 0 rectangles of `r` (each x, y, width, height), into `out` in the
   same order. Each rectangle's edges are Geometry Interfaces §3's derived ones, the minimum and maximum of its
   origin and origin plus extent, so a negative extent encloses correctly. The extremes are chosen on the
   examples and carry both operands' facts (`css_px_min`/`css_px_max`). It is the union §6's get the bounding
   box step 4 and §7's "axis-aligned bounding box of the border boxes of all fragments" both take. */
void element_view_enclosing_box_px(const CssPx (*r)[4], size_t n, CssPx out[4]);

/* §6's CONVERSION OF A REAL LENGTH TO THE `long` ITS IDL DECLARES — the rounding derived in element_view.c and
   the mint through viewport.h's one seam, in one function because CSSOM VIEW §7's `offsetTop`, `offsetLeft`,
   `offsetWidth` and `offsetHeight` report the same kind of value through the same type. The rule is
   ROUND-TO-NEAREST with ties going UP (`floor(px + 0.5)`), for the reason element_view.c derives at length: the
   members are MEASUREMENTS, and nearest is the only one of the three conversions whose error is bounded by half
   a CSS pixel in both directions.
   THE TIE-BREAK IS OBSERVABLE HERE AND IS NOT IN §6, which is why it is stated rather than asserted away. §6's
   six extents are distances between parallel edges and cannot be negative, so round-half-up and
   round-half-away-from-zero are the same function on every value they can take — `ev_length_long` asserts
   exactly that. §7's `offsetTop` CAN be negative (a box above its offsetParent's top padding edge, which a
   negative margin puts there), so the two separate at −2.5 and one of them has to be chosen: it is this one,
   because it is the rule this engine already had and a second rounding rule for the same question is the
   defect §per-realm names — one fact answered from two places.
   `px` carries the environment fact it derives from (css_length.h) and the domain rides the answer. */
JSValue element_view_length_long(JSContext *ctx, CssPx px);
/* `px` of `el`'s own box as a `long` member reports it: css-viewport-1 §4.1 "DOM and CSSOM interaction"'s unscaled length, by
   `el`'s effective zoom, through the conversion above. */
JSValue element_view_unscaled_long(JSContext *ctx, lxb_dom_element_t *el, CssPx px);

/* §6's step-3 FRAGMENT COUNT — how many box fragments an element's principal box generates, which is one
   question and two crashes. §6's `getClientRects()` returns one DOMRect per fragment; §7's `offsetWidth` and
   `offsetHeight` return "the unscaled width of the axis-aligned bounding box of the border boxes of ALL
   FRAGMENTS generated by the element's principal box". Both are blocked by the same two absences and each
   names its own section's text, so the DERIVATION is stated once here and the DFAILs stay with their callers. */
typedef enum {
    ELEMENT_VIEW_FRAGMENTS_ONE = 0,   /* the principal box is not split: one border box, one rectangle */
    ELEMENT_VIEW_FRAGMENTS_LINE_BOXES,/* an inline box: one fragment per line box of §9.4.2's inline context */
    ELEMENT_VIEW_FRAGMENTS_TABLE      /* `table`/`inline-table`: one rectangle, the wrapper with its captions */
} ElementViewFragments;
ElementViewFragments element_view_fragment_kind(lxb_dom_element_t *el);

/* `Element.prototype.scrollIntoView` as a function of this realm's own, whatever the page did to that one. Called with no
   argument it scrolls by "auto" to a "start" block and "nearest" inline position. OWNED. */
JSValue element_view_scroll_into_view_function(JSContext *ctx);

#endif
