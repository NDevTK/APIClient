/* The hit test: which element's box is the target at a point of the viewport, the user agent's own half of
 * CSSOM View §5 "Extensions to the Document Interface"' "a box in the viewport that would be a target for hit
 * testing at coordinates x,y", which that section and css-ui-4 §6.2 leave unspecified. Blink's HitTestResult over
 * the layout tree, here over the box tree's boxes (core/layout/box_tree.h's pre-order, generated boxes included):
 *   - geometry: each element's client rectangles (core/dom/element_view.h, CSSOM View §6's getClientRects()),
 *     asked under the caller's resting drive, so a wide layout rests between activations;
 *   - order: core/paint/stacking_order.h's comparator, CSS 2.1 Appendix E's painting order of boxes, so the
 *     frontmost box containing the point is the target;
 *   - exclusion: css-ui-4 §6.2 (Exclusion from Hit-testing: the pointer-events property) asked of every box and
 *     never used to prune a subtree, and a box whose `visibility` is not `visible`, as Blink's
 *     LayoutObject::VisibleToHitTesting excludes it;
 *   - clipping: a point outside the clips over a box, its ancestors' overflow clips among them
 *     (core/paint/clip_chain.h), misses it.
 * The point is in client coordinates (CSS pixels from the viewport's origin). */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_HIT_TEST_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_HIT_TEST_H

#include <stdbool.h>
#include <stdint.h>

#include <lexbor/dom/dom.h>

#include "quickjs.h"

struct LayoutJobDrive;

/* A hit test in progress: the walk's next node and the frontmost target so far. The nodes are the running
   flow's, held by address across the caller's rests, as a step state holds a walk's cursor. */
typedef struct {
    double x, y;
    const lxb_dom_node_t *root;
    const lxb_dom_node_t *at;      /* the next node to consider; NULL once the walk has ended */
    lxb_dom_element_t *front;      /* the frontmost target so far; NULL while none */
    bool anywhere;                 /* begun with hit_test_begin_anywhere: `x` and `y` are not read */
    bool every;                    /* begun with hit_test_begin_every: each target is kept, not the frontmost alone */
    lxb_dom_element_t **hits;      /* every target so far, back to front; js_malloc'd, owned, for the caller's visit */
    size_t nhits, cap;
    lxb_dom_element_t *plane_of;   /* the element whose nearest transformed box, itself counted, `plane` is, NULL for none */
    lxb_dom_element_t *plane;
    bool bounded, on_bar;          /* whether the point was told from the window's scroll bars, and is on one: over no element */
} HitTest;

/* The last hit test for the frontmost target that walked the running flow's kept layout: it stands while nothing the walk reads was
   written, so the page that asks elementFromPoint() of the point its mouse listener was handed is answered with what found that
   listener. It names no element past such a write. Zeroed, none. */
typedef struct {
    bool held, on_bar;
    double x, y;
    const lxb_dom_node_t *root;
    lxb_dom_element_t *front;
    uint64_t styles, ink, scrolls;   /* the flow's counts of each kind of write as it ended */
} KeptHit;

/* Starts a hit test of the boxes of the tree under `root` (an element) at client point (x, y). */
void hit_test_begin(HitTest *h, const lxb_dom_node_t *root, double x, double y);
/* Starts one that keeps every box that would be a target were nothing over it (elementsFromPoint()'s question). */
void hit_test_begin_every(HitTest *h, const lxb_dom_node_t *root, double x, double y);
/* Starts one that asks whether any point at all hits a box of the tree under `root`, `root`'s own included: the target is
   the first box that takes the pointer somewhere, and there is none where no person could point at the tree. A box is
   judged by its rectangles within its clips, whatever is painted over it. */
void hit_test_begin_anywhere(HitTest *h, const lxb_dom_node_t *root);
/* Walks on under the caller's resting drive `d` on its entered layout job: false when the drive rested, and the
   caller rests and asks again; true once every box has been tested. `ctx` allocates the kept targets. */
bool hit_test_ask(JSContext *ctx, HitTest *h, struct LayoutJobDrive *d);
/* The target after hit_test_ask answered true: the frontmost box's element (a generated box's originating element),
   NULL when no box is a target. */
lxb_dom_element_t *hit_test_target(const HitTest *h);
/* The same for the `i`th kept target from the front, below hit_test_count. */
size_t hit_test_count(const HitTest *h);
lxb_dom_element_t *hit_test_at(const HitTest *h, size_t i);

#endif
