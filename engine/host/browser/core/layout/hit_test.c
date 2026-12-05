/* core/layout/hit_test.c — the hit test. See hit_test.h. */
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_length.h"
#include "core/dom/element_view.h"
#include "core/dom/flat_tree.h"
#include "core/layout/hit_test.h"
#include "core/layout/layout_job.h"
#include "core/paint/stacking_order.h"

void hit_test_begin(HitTest *h, const lxb_dom_node_t *root, double x, double y)
{
    DCHECK(root != NULL && root->type == LXB_DOM_NODE_TYPE_ELEMENT, "a hit test was begun over no element");
    *h = (HitTest){ .x = x, .y = y, .root = root, .at = root, .front = NULL };
}

/* Whether computed property `name` of `el` is `keyword`. */
static bool hit_test_computed_is(lxb_dom_element_t *el, const char *name, const char *keyword)
{
    char *v = css_computed_value(el, name);
    bool is;

    DCHECK(v != NULL, "a hit test read no computed value for a property every element has");
    is = !strcmp(v, keyword);
    free(v);
    return is;
}

/* Whether one of `el`'s client rectangles (asked in this activation) contains the point: a rectangle holds its
   top and left edges and not its bottom and right ones, so two abutting boxes do not both contain a point on
   their shared edge. Decided on the rectangles' examples, as every C comparison over a CssPx is. */
static bool hit_test_contains(const HitTest *h, lxb_dom_element_t *el)
{
    CssPx (*r)[4] = NULL;
    size_t n = element_view_client_rects_px(el, &r);
    bool in = false;

    for (size_t i = 0; i < n && !in; i++)
        in = h->x >= r[i][0].px && h->x < r[i][0].px + r[i][2].px && h->y >= r[i][1].px &&
             h->y < r[i][1].px + r[i][3].px;
    free(r);
    return in;
}

bool hit_test_ask(HitTest *h, struct LayoutJobDrive *d)
{
    while (h->at) {
        const lxb_dom_node_t *n = h->at;
        lxb_dom_element_t *el;

        if (n->type != LXB_DOM_NODE_TYPE_ELEMENT) {
            h->at = flat_tree_next_in(n, h->root, false);
            continue;
        }
        if (!element_view_box_tests_ask(n)) return false;
        if (!element_view_subtree_has_boxes(n)) {   /* css-display-3 §2.5's `none`: no box below either */
            h->at = flat_tree_next_in(n, h->root, true);
            continue;
        }
        el = lxb_dom_interface_element((lxb_dom_node_t *)n);
        if (element_view_has_box(n)) {
            if (!element_view_client_rects_ask(el, d)) return false;
            if (hit_test_contains(h, el) && !hit_test_computed_is(el, "pointer-events", "none") &&
                hit_test_computed_is(el, "visibility", "visible") &&
                (h->front == NULL || stacking_order_compare(h->front, el) < 0))
                h->front = el;
        }
        h->at = flat_tree_next_in(n, h->root, false);
    }
    return true;
}

lxb_dom_element_t *hit_test_target(const HitTest *h)
{
    DCHECK(h->at == NULL, "a hit test's target was read before its walk ended");
    return h->front;
}
