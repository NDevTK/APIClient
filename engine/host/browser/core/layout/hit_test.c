/* core/layout/hit_test.c — the hit test. See hit_test.h. */
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_length.h"
#include "core/dom/element_view.h"
#include "core/dom/flat_tree.h"
#include "core/dom/pseudo_element.h"
#include "core/layout/box_tree.h"
#include "core/layout/generated_content.h"
#include "core/layout/list_marker.h"
#include "core/layout/hit_test.h"
#include "core/layout/layout_job.h"
#include "core/layout/used_value.h"
#include "core/paint/clip_chain.h"
#include "core/paint/clip_path.h"
#include "core/paint/stacking_order.h"
#include "core/timing/thread_work.h"

void hit_test_begin(HitTest *h, const lxb_dom_node_t *root, double x, double y)
{
    DCHECK(root != NULL && root->type == LXB_DOM_NODE_TYPE_ELEMENT, "a hit test was begun over no element");
    *h = (HitTest){ .x = x, .y = y, .root = root, .at = root, .front = NULL };
}

void hit_test_begin_every(HitTest *h, const lxb_dom_node_t *root, double x, double y)
{
    hit_test_begin(h, root, x, y);
    h->every = true;
}

void hit_test_begin_anywhere(HitTest *h, const lxb_dom_node_t *root)
{
    hit_test_begin(h, root, 0, 0);
    h->anywhere = true;
}

/* Whether some rectangle of `el` has an area inside the clips over it (both asked in this activation). */
static bool hit_test_has_area(lxb_dom_element_t *el)
{
    CssPx (*r)[4] = NULL;
    size_t n = element_view_client_rects_px(el, &r);
    ClipRegion region;
    ClipRRect clip = { 0 };
    bool clipped = clip_chain_region(NULL, el, CLIP_CHAIN_BOX, &region, "core/layout/hit_test.c's hit_test_ask"), in = false;

    if (clipped) {
        memcpy(clip.rect, region.rect, sizeof clip.rect);
        clip_region_free(&region);
    }
    for (size_t i = 0; i < n && !in; i++) {
        ClipRRect box = { 0 };

        memcpy(box.rect, r[i], sizeof box.rect);
        in = clip_rrect_has_area(&box, clipped ? &clip : NULL);
    }
    free(r);
    return in;
}

/* Keeps `el` at its place in the painting order. The walk is in tree order, so most targets go last. */
static void hit_test_keep(JSContext *ctx, HitTest *h, lxb_dom_element_t *el)
{
    size_t lo = 0, hi = h->nhits;

    if (h->nhits == h->cap) {
        size_t cap = h->cap ? h->cap * 2 : 8;
        void *p = js_realloc(ctx, h->hits, cap * sizeof *h->hits);

        CHECK(p != NULL, "out of memory keeping a hit test's targets");
        h->hits = p;
        h->cap = cap;
    }
    if (hi > 0 && stacking_order_compare(h->hits[hi - 1], el) < 0) lo = hi;
    while (lo < hi) {
        size_t mid = lo + (hi - lo) / 2;

        if (stacking_order_compare(h->hits[mid], el) < 0) lo = mid + 1;
        else hi = mid;
    }
    memmove(h->hits + lo + 1, h->hits + lo, (h->nhits - lo) * sizeof *h->hits);
    h->hits[lo] = el;
    h->nhits++;
}

/* Whether one of `el`'s client rectangles (asked in this activation) contains the point, a box with one rectangle to
   its border's curve (css-backgrounds-3 §4.3 "Corner Clipping": "the area outside the curve of the border edge does not
   accept pointer events on behalf of the element"). Decided on the rectangles' examples, as every C comparison over a
   CssPx is. */
static bool hit_test_contains(const HitTest *h, lxb_dom_element_t *el)
{
    CssPx (*r)[4] = NULL;
    size_t n = element_view_client_rects_px(el, &r);
    bool in = false;

    for (size_t i = 0; i < n && !in; i++) {
        ClipRRect box = { 0 };

        memcpy(box.rect, r[i], sizeof box.rect);
        in = clip_rrect_contains(&box, h->x, h->y);
        if (in && n == 1) {
            used_value_border_radii_px(el, box.rect[2], box.rect[3], box.radii);
            in = clip_rrect_contains(&box, h->x, h->y);
        }
    }
    free(r);
    return in;
}

/* Whether the point is inside the clips over `el`'s box (core/paint/clip_chain.h, asked in this activation):
   css-masking-1 §1.1 "Clipping": "there are no hits outside the clip region". */
static bool hit_test_unclipped(const HitTest *h, lxb_dom_element_t *el)
{
    ClipRegion region;
    ClipRRect rect = { 0 };
    bool in;

    if (!clip_chain_region(NULL, el, CLIP_CHAIN_BOX, &region, "core/layout/hit_test.c's hit_test_ask")) return true;
    memcpy(rect.rect, region.rect, sizeof rect.rect);
    in = clip_rrect_contains(&rect, h->x, h->y);
    for (size_t i = 0; i < region.rounded_n && in; i++) in = clip_rrect_contains(&region.rounded[i], h->x, h->y);
    clip_region_free(&region);
    return in;
}

/* Whether the point is inside the clipping region of every `clip-path` of `el` and its flat-tree ancestors. Asks the boxes of
   those that have one: false is "not yet" where `*in` is untouched. */
static bool hit_test_clip_path_ask(const HitTest *h, lxb_dom_element_t *el, struct LayoutJobDrive *d, bool *in)
{
    bool inside = true;

    for (lxb_dom_node_t *n = lxb_dom_interface_node(el); inside && n != NULL && n->type == LXB_DOM_NODE_TYPE_ELEMENT;
         n = flat_tree_parent(n)) {
        lxb_dom_element_t *c = lxb_dom_interface_element(n);
        CssBasicShapeUsed shape;

        if (css_computed_clip_path_is_none(c) || !element_view_has_box(n)) continue;
        if (!element_view_client_rects_ask(c, d)) return false;
        if (!clip_path_used(NULL, c, &shape, "core/layout/hit_test.c's hit_test_ask")) continue;
        inside = clip_path_contains(&shape, h->x, h->y);
        clip_path_free(&shape);
    }
    *in = inside;
    return true;
}

/* The styles the walk's step over element `n` reads: its ::marker's, ::before's and ::after's generation. */
static bool ht_generated_asks(const lxb_dom_node_t *n)
{
    lxb_dom_element_t *el = lxb_dom_interface_element((lxb_dom_node_t *)n);

    return list_marker_ask(el) && generated_content_box_ask(el, LXB_CSS_SELECTOR_PSEUDO_ELEMENT_BEFORE) &&
           generated_content_box_ask(el, LXB_CSS_SELECTOR_PSEUDO_ELEMENT_AFTER);
}

/* The walk on from its next node, counting in `*boxes` those it read. */
static bool hit_test_walk(JSContext *ctx, HitTest *h, struct LayoutJobDrive *d, uint64_t *boxes)
{
    while (h->at) {
        const lxb_dom_node_t *n = h->at;
        lxb_dom_element_t *el;

        if (layout_job_allowance_spent()) return false;
        if (n->type != LXB_DOM_NODE_TYPE_ELEMENT) {
            h->at = box_tree_next_in((lxb_dom_node_t *)n, (lxb_dom_node_t *)h->root, true);
            continue;
        }
        if (!element_view_box_tests_ask(n) || !ht_generated_asks(n)) return false;
        if (!element_view_subtree_has_boxes(n)) {   /* css-display-3 §2.5's `none`: no box below either */
            h->at = box_tree_next_in((lxb_dom_node_t *)n, (lxb_dom_node_t *)h->root, false);
            continue;
        }
        el = lxb_dom_interface_element((lxb_dom_node_t *)n);
        if (element_view_has_box(n)) {
            if (!element_view_client_rects_ask(el, d) || !clip_chain_ask(el, CLIP_CHAIN_BOX, d)) return false;
            if (h->anywhere) {
                if (hit_test_has_area(el) && !css_computed_keyword_is(el, "pointer-events", CSS_KEYWORD_NONE) &&
                    css_computed_keyword_is(el, "visibility", CSS_KEYWORD_VISIBLE)) {
                    h->front = el;
                    h->at = NULL;
                    break;
                }
            } else if (hit_test_contains(h, el) && hit_test_unclipped(h, el) && !css_computed_keyword_is(el, "pointer-events", CSS_KEYWORD_NONE) &&
                css_computed_keyword_is(el, "visibility", CSS_KEYWORD_VISIBLE)) {
                bool in = false;

                if (!hit_test_clip_path_ask(h, el, d, &in)) return false;
                if (in && h->every) hit_test_keep(ctx, h, el);
                else if (in && (h->front == NULL || stacking_order_compare(h->front, el) < 0)) h->front = el;
            }
            /* Over a layout that stands, no question the box was asked is computed, so none counts it. Charged once its
               answers are whole: how often it was asked for them is the job's and not the path's. */
            thread_work_charge(THREAD_WORK_BOX_READ, 1);
            ++*boxes;
        }
        h->at = box_tree_next_in((lxb_dom_node_t *)n, (lxb_dom_node_t *)h->root, true);
    }
    return true;
}

bool hit_test_ask(JSContext *ctx, HitTest *h, struct LayoutJobDrive *d)
{
    ThreadWorkSpan tw;
    uint64_t boxes = 0;
    bool done;

    thread_work_begin(&tw);
    done = hit_test_walk(ctx, h, d, &boxes);
    thread_work_end(&tw, THREAD_WORK_BOX_READ, boxes);
    return done;
}

/* The element a target box answers for. A generated box's target is its originating element, which is the event target a browser dispatches
   to (Chrome 155: elementFromPoint over an absolutely positioned ::after answers its originating element). */
static lxb_dom_element_t *hit_test_element_of(lxb_dom_element_t *box)
{
    const PseudoElement *pe = pseudo_element_from(box);

    return pe != NULL ? pe->originating : box;
}

lxb_dom_element_t *hit_test_target(const HitTest *h)
{
    DCHECK(h->at == NULL && !h->every, "a hit test's frontmost target was read before its walk ended, or of one that "
                                       "keeps every target");
    return h->front != NULL ? hit_test_element_of(h->front) : NULL;
}

size_t hit_test_count(const HitTest *h)
{
    DCHECK(h->at == NULL && h->every, "a hit test's targets were counted before its walk ended, or of one that keeps "
                                      "the frontmost alone");
    return h->nhits;
}

lxb_dom_element_t *hit_test_at(const HitTest *h, size_t i)
{
    DCHECKF(i < hit_test_count(h), "target %zu of a hit test that kept %zu was read", i, h->nhits);
    return hit_test_element_of(h->hits[h->nhits - 1 - i]);
}
