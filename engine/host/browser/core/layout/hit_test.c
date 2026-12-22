/* core/layout/hit_test.c — the hit test. See hit_test.h. */
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_length.h"
#include "core/dom/element_view.h"
#include "core/dom/pseudo_element.h"
#include "core/layout/box_tree.h"
#include "core/layout/generated_content.h"
#include "core/layout/hit_test.h"
#include "core/layout/layout_job.h"
#include "core/layout/used_value.h"
#include "core/paint/clip_chain.h"
#include "core/paint/stacking_order.h"

void hit_test_begin(HitTest *h, const lxb_dom_node_t *root, double x, double y)
{
    DCHECK(root != NULL && root->type == LXB_DOM_NODE_TYPE_ELEMENT, "a hit test was begun over no element");
    *h = (HitTest){ .x = x, .y = y, .root = root, .at = root, .front = NULL };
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

    if (!clip_chain_region(el, CLIP_CHAIN_BOX, &region, "core/layout/hit_test.c's hit_test_ask")) return true;
    memcpy(rect.rect, region.rect, sizeof rect.rect);
    in = clip_rrect_contains(&rect, h->x, h->y);
    for (size_t i = 0; i < region.rounded_n && in; i++) in = clip_rrect_contains(&region.rounded[i], h->x, h->y);
    clip_region_free(&region);
    return in;
}

/* The styles the walk's step over element `n` reads: its ::before and ::after generation. */
static bool ht_generated_asks(const lxb_dom_node_t *n)
{
    lxb_dom_element_t *el = lxb_dom_interface_element((lxb_dom_node_t *)n);

    return generated_content_box_ask(el, LXB_CSS_SELECTOR_PSEUDO_ELEMENT_BEFORE) &&
           generated_content_box_ask(el, LXB_CSS_SELECTOR_PSEUDO_ELEMENT_AFTER);
}

bool hit_test_ask(HitTest *h, struct LayoutJobDrive *d)
{
    while (h->at) {
        const lxb_dom_node_t *n = h->at;
        lxb_dom_element_t *el;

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
            if (hit_test_contains(h, el) && hit_test_unclipped(h, el) && !css_computed_keyword_is(el, "pointer-events", CSS_KEYWORD_NONE) &&
                css_computed_keyword_is(el, "visibility", CSS_KEYWORD_VISIBLE) &&
                (h->front == NULL || stacking_order_compare(h->front, el) < 0))
                h->front = el;
        }
        h->at = box_tree_next_in((lxb_dom_node_t *)n, (lxb_dom_node_t *)h->root, true);
    }
    return true;
}

lxb_dom_element_t *hit_test_target(const HitTest *h)
{
    const PseudoElement *pe;

    DCHECK(h->at == NULL, "a hit test's target was read before its walk ended");
    /* A generated box's target is its originating element, which is the event target a browser dispatches to
       (Chrome 155: elementFromPoint over an absolutely positioned ::after answers its originating element,
       css15-chrome/gen2.html in the lane scratchpad). */
    pe = h->front != NULL ? pseudo_element_from(h->front) : NULL;
    return pe != NULL ? pe->originating : h->front;
}
