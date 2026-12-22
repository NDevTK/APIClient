/* CSSOM VIEW §6.1 "Element Scrolling Members": the three algorithms §6's members end in, split out of
 * core/dom/element_view.c because they are not members of anything.
 *
 *   Scroll an element (or pseudo-element) element to x,y: the clamp into §2's scrolling area and one perform
 *     a scroll; §6's setter's step 11 and its scroll members' step 11 end here.
 *   Determine the scroll-into-view position of a target against one scrolling box.
 *   Scroll a target into view: the walk over "each ancestor element or viewport that establishes a scrolling
 *     box, in order of innermost to outermost", running the algorithm above once per box.
 *
 * The two scroll-into-view algorithms reason about scrolling boxes that are not the receiver of the call:
 * they walk out of the element, out of its document and, for a same-origin child navigable, into the
 * container element's ancestors. Every member of §6 answers about one element, which is why the walk is a
 * file of its own. */

/* No entry here returns a promise. Every scroll this user agent performs is an instant one: §3.1 step 5's
 * smooth arm is gated on honoring css-overflow-3 §4.1's `scroll-behavior`, which this cascade does not
 * declare, so §3.1 step 7.2 resolves each scroll's promise before the algorithm returns and §6.1's scroll a
 * target into view step 5 resolves a set of resolved promises. core/dom/perform_scroll.h states and asserts
 * that once. For the same reason no box ever has an ongoing smooth scroll, so the three steps of §6.1 that
 * read "or box has an ongoing smooth scroll" answer that disjunct false. */
#ifndef ENGINE_HOST_BROWSER_CORE_DOM_ELEMENT_SCROLLING_H
#define ENGINE_HOST_BROWSER_CORE_DOM_ELEMENT_SCROLLING_H

#include <stdbool.h>

#include <lexbor/dom/dom.h>

#include "quickjs.h"
#include "core/css/css_length.h"
#include "core/layout/scrolling_area.h"

/* CSSOM VIEW §6's `enum ScrollLogicalPosition { "start", "center", "end", "nearest" }`, which §6.1's determine
   the scroll-into-view position branches over four ways on each axis. It is an enum here and a string at the
   boundary: core/idl_args.h has already checked the value against §3.2.18's enumeration list, so a spelling
   outside these four cannot arrive and the mapping crashes rather than defaulting. */
typedef enum {
    SCROLL_LOGICAL_START = 0,
    SCROLL_LOGICAL_CENTER,
    SCROLL_LOGICAL_END,
    SCROLL_LOGICAL_NEAREST
} ScrollLogicalPosition;

/* The four keywords, in this enum's order: the one list both the declaration's `values` array and the
   mapping below read. The extent is left unwritten because a hand-written extent on an `extern` array is a
   second copy of the length, and a definition with more entries is truncated to it with only a warning,
   dropping the sentinel the mapping scans for. */
extern const char *const SCROLL_LOGICAL_POSITIONS[];
ScrollLogicalPosition element_scrolling_logical_position(const char *keyword);

/* §6.1's CLAMP, WHICH IS ALSO §4's — the four rows that TWO algorithms state over ONE fact, written once.
   `v` is the requested position on this axis; `area_extent` is CSSOM VIEW §2 "Terminology"'s SCROLLING AREA
   extent on it; `box_extent` is the scrolling box's own (an element's padding edge, a viewport's initial
   containing block); and `ending_edge_at_higher_coordinate` is §2's OVERFLOW DIRECTION for that axis, which is
   core/layout/scrolling_area.h's one derivation and never a second one — a second would be free to disagree
   about `direction: rtl` in exactly the document where it matters.

   IT IS EXPORTED BECAUSE §6.1 IS NOT ITS ONLY READER, and that is the SPEC's own generality rather than this
   component merging two rules. §6.1's scroll an element to x,y states it over an element's box — "If box has
   rightward overflow direction / Let x be max(0, min(x, element scrolling area width - element padding edge
   width)). If box has leftward overflow direction / Let x be min(0, max(x, element padding edge width - element
   scrolling area width))" — and CSSOM VIEW §4 "Extensions to the Window Interface"' scroll() steps 7 and 8
   state the same two switches over the VIEWPORT's box: "Let x be max(0, min(x, viewport scrolling area width -
   viewport width))" against "Let x be min(0, max(x, viewport width - viewport scrolling area width))". §2 gives
   a scrolling box of A VIEWPORT OR ELEMENT the same two overflow directions, so those are one rule with two
   statements of it, and core/frame/viewport.c reads this rather than writing the rows again.

   THE ARITHMETIC RUNS ON THE EXAMPLE, which is why every operand is a `double` and not a `CssPx`: both extents
   may be functions of the initial containing block (core/css/css_length.h), so which is larger is a question
   the environment could answer either way, and it is decided on the modelled viewport exactly as CSS 2.1
   §10.3.3 "Computing widths and margins"' slack test is. */
double element_scrolling_clamp_position(double v, double area_extent, double box_extent,
                                        bool ending_edge_at_higher_coordinate);

/* A scrolling box as §6.1's two position algorithms read it: its edges in client coordinates (CSSOM VIEW
   §6's `getBoundingClientRect()` space), its own extent, its scrolling area, its current scroll position
   and its overflow directions. element_scrolling.c states why edges are `CssPx` and positions `double`. */
typedef struct {
    lxb_dom_element_t *el;    /* the scroll container, or NULL when this box is the viewport */
    JSContext *dctx;          /* the realm whose active document this box belongs to */
    CssPx  lo[2], hi[2];      /* the box's own edges, in client coordinates */
    CssPx  area[2];           /* §2's scrolling area extent on each axis */
    CssPx  extent[2];         /* the box's own extent: an element's padding edge, or the viewport's ICB */
    double cur[2];            /* its current scroll position */
    bool   ending_at_hi[2];   /* §2's overflow directions: is the ending edge at the larger coordinate */
} ElementScrollingBox;

/* A scrolling box being measured: every field but its scrolling area is read at the open, and the area is
   walked one rest unit of descendants per `next`, axis by axis, so a step machine rests inside a large
   subtree. The caller enters its layout job around each `next`. The cursor holds DOM nodes of the running
   flow, which a fork shares by address, and lengths. */
typedef struct {
    ElementScrollingBox box;
    lxb_dom_node_t     *doc;    /* the box's document: the viewport's, or the element's node document */
    ScrollingAreaWalk   area;
    int                 axis;   /* the axis whose area is being walked; 2 once both are measured */
} ElementScrollingMeasure;

/* Open `el`'s associated scrolling box, which css-overflow-3 §3.1's scroll-container question has answered
   yes for, in the active document of a navigable, under the caller's resting drive: false ("not yet") with the
   box's own layout question suspended on the current job, and the open repeated once it is answered. */
bool element_scrolling_measure_element_ask(ElementScrollingMeasure *m, lxb_dom_element_t *el);
/* Open the viewport of the document `dctx` presents, which has one (§4's step 4 has not aborted), under the
   caller's resting drive: false ("not yet") when the styles its overflow directions read were not yet answered
   (scrolling_area_viewport_ending_edge_ask), and the open is repeated. */
bool element_scrolling_measure_viewport_ask(ElementScrollingMeasure *m, JSContext *dctx);
/* The same two opens as a rest unit of their own, for a step machine that walks boxes: `el` a scroll container, or
   NULL for the viewport of `doc`, an active document. False when the box's own layout or styles rested, and the open
   is repeated by the next activation. The caller has entered its job and opened no drive. */
bool element_scrolling_measure_open(ElementScrollingMeasure *m, lxb_dom_element_t *el, lxb_dom_node_t *doc);
/* One rest unit of the walk; false once both axes are measured. */
bool element_scrolling_measure_next(ElementScrollingMeasure *m);
/* §6's "the element has no overflow", negated: the scrolling area exceeds the padding box on either axis. The
   area's beginning edges are the padding box's, so the two differ exactly when a descendant reaches past the
   ending edge. Compared on the example, as the clamp is. */
bool element_scrolling_has_overflow(const ElementScrollingMeasure *m);
/* The clamp below over the measured box on one axis: `v` placed in the box's scrolling area. */
double element_scrolling_measured_clamp(const ElementScrollingMeasure *m, bool vertical, double v);

/* §6.1's "To SCROLL AN ELEMENT (or pseudo-element) element to x,y optionally with a scroll behavior behavior",
   over the measured box of `el`. `x` and `y` are the requested position in CSS pixels, before §6.1's own clamp.
   `behavior` is §4's ScrollBehavior keyword the caller's dictionary carried; it is consumed by §3.1's perform a
   scroll. The caller has run §6's step 10 — the element has an associated box, an associated scrolling box,
   and overflow — which is what makes step 1's "let box be element's associated scrolling box" the measured
   one. */
void element_scrolling_scroll_element(const ElementScrollingMeasure *m, double x, double y, const char *behavior);

/* §6.1's "To SCROLL A TARGET INTO VIEW target … with a scroll behavior behavior, a block flow direction
   position block, an inline base direction position inline, and an optional containing Element to stop
   scrolling after reaching container", as a cursor over step 2's ancestor walk: each `next` does one rest
   unit of work (opening a box, a run of its scrolling area's descendants, or steps 2.2 to 2.4 over it) and
   answers whether the walk continues, so a step machine can rest inside a box's measurement. The cursor holds only DOM nodes of the running flow, which a fork shares by address.
   `container` is NULL for §6's `container: "all"` and is the target itself for `"nearest"` (`scrollIntoView`'s
   step 5.4). The caller has already run `scrollIntoView`'s step 7: the target has an associated box. */
typedef enum {
    ES_INTO_VIEW_ANCESTORS = 1,   /* the ancestor elements of `walk` within `doc` */
    ES_INTO_VIEW_VIEWPORT,        /* `doc`'s viewport */
    ES_INTO_VIEW_CONTAINER,       /* out of `doc`, through its navigable's container */
    ES_INTO_VIEW_DONE
} ElementScrollingIntoViewPhase;

typedef struct {
    lxb_dom_element_t *target, *walk, *container;
    const lxb_dom_node_t *character;   /* the target is the caret at `offset` of this node in it, NULL for the element */
    uint32_t           offset;
    lxb_dom_node_t    *doc;
    ScrollLogicalPosition block, inline_pos;
    ElementScrollingIntoViewPhase phase;   /* where the walk continues once no box is open */
    /* The box being measured, before steps 2.2 to 2.4 run over it, and an element box whose open is waiting on
       its own layout (NULL for none). */
    bool                    box_open;
    lxb_dom_element_t      *opening;
    ElementScrollingMeasure m;
} ElementScrollingIntoView;

void element_scrolling_into_view_begin(ElementScrollingIntoView *w, lxb_dom_element_t *target,
                                       ScrollLogicalPosition block, ScrollLogicalPosition inline_pos,
                                       lxb_dom_element_t *container);
/* The same for a caret in the content of `el`, which has a box: at `offset` in `n`, a Text node there, or before `n`, a `br`
   (element_view_caret_rect_px). To the nearest edge of each box, `el`'s own included. */
void element_scrolling_into_view_begin_character(ElementScrollingIntoView *w, lxb_dom_element_t *el, const lxb_dom_node_t *n,
                                                 uint32_t offset);
bool element_scrolling_into_view_next(ElementScrollingIntoView *w, const char *behavior);

#endif
