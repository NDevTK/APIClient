/* core/layout/hit_test.c — the hit test. See hit_test.h. */
#include <math.h>
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_length.h"
#include "core/css/css_transform.h"
#include "core/css/css_transform_matrix.h"
#include "core/display_lock/display_lock.h"
#include "core/dom/element_view.h"
#include "core/dom/flat_tree.h"
#include "core/dom/pseudo_element.h"
#include "core/layout/box_tree.h"
#include "core/layout/generated_content.h"
#include "core/layout/list_marker.h"
#include "core/layout/block_flow.h"
#include "core/layout/hit_test.h"
#include "core/layout/layout_job.h"
#include "core/layout/scroll_bars.h"
#include "core/layout/scroll_container.h"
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
    bool clipped = clip_chain_region(el, CLIP_CHAIN_BOX, &region, "core/layout/hit_test.c's hit_test_ask"), in = false;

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

/* The plane `el` is on: the nearest of it and its ancestors that is laid on one or has planes in a 3D rendering context with its
   own; NULL for the client's. */
static lxb_dom_element_t *ht_plane(lxb_dom_element_t *el)
{
    while (el != NULL && !css_transform_lays_plane(el) && !css_transform_style_used_preserve_3d(el)) el = css_parent_element(el);
    return el;
}

/* css-transforms-2 §4.1.5 "Backface Visibility": whether `el` is seen, which a plane around it seen from behind hides, but for
   one it only shares a 3D rendering context with. */
static bool ht_faces(lxb_dom_element_t *el)
{
    for (lxb_dom_element_t *p = ht_plane(el); p != NULL; p = ht_plane(css_parent_element(css_transform_context_root(p)))) {
        PlaneMap map;

        if (css_transform_hides_backface(p)) {
            map = css_transform_context_map(p);
            if (plane_map_faces_away(&map)) return false;
        }
    }
    return true;
}

/* How near the viewer the point of `plane` at the hit test's is, in its 3D rendering context. */
static double ht_depth(const HitTest *h, lxb_dom_element_t *plane)
{
    const PlaneMap m = css_transform_context_map(plane);
    CssPx at[2];

    (void)element_view_layout_point_px(plane, css_px(h->x), css_px(h->y), at);
    return (m.z[0] * at[0].px + m.z[1] * at[1].px + m.z[3]) / (m.m[6] * at[0].px + m.m[7] * at[1].px + m.m[8]);
}

/* As stacking_order_compare, but of two boxes on different planes of one 3D rendering context (css-transforms-2 §4.1.2), the innermost
   they share, by their depths at the point. */
static int ht_compare(const HitTest *h, lxb_dom_element_t *a, lxb_dom_element_t *b)
{
    for (lxb_dom_element_t *p = ht_plane(a); p != NULL;) {
        lxb_dom_element_t *root = css_transform_context_root(p), *q;

        for (q = css_transform_style_used_preserve_3d(root) ? ht_plane(b) : NULL; q != NULL && css_transform_context_root(q) != root;)
            q = ht_plane(css_parent_element(css_transform_context_root(q)));
        if (q != NULL && q != p) {
            const double d = ht_depth(h, p) - ht_depth(h, q);

            if (fabs(d) > PLANE_DEPTH_EPSILON) return d < 0.0 ? -1 : 1;
        }
        if (q != NULL) break;
        p = ht_plane(css_parent_element(root));
    }
    return stacking_order_compare(a, b);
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
    if (hi > 0 && ht_compare(h, h->hits[hi - 1], el) < 0) lo = hi;
    while (lo < hi) {
        size_t mid = lo + (hi - lo) / 2;

        if (ht_compare(h, h->hits[mid], el) < 0) lo = mid + 1;
        else hi = mid;
    }
    memmove(h->hits + lo + 1, h->hits + lo, (h->nhits - lo) * sizeof *h->hits);
    h->hits[lo] = el;
    h->nhits++;
}

/* Where box `c` and the point are both told without the transforms over them: `c`'s own plane, or the client coordinates. */
typedef struct {
    ElementViewFrame frame;
    bool             on_plane;
    double           at[2];
} HitPlace;

static const ElementViewFrame *ht_frame(const HitPlace *p) { return p->on_plane ? &p->frame : NULL; }

/* css-transforms-1 §2 "The Transform Rendering Model" lays a transformed box in its own coordinate system, so the point is taken to
   that and not the box to a rectangle around where it is shown. False where the plane holds no such point. */
static bool ht_place(HitTest *h, lxb_dom_element_t *c, HitPlace *out)
{
    lxb_dom_element_t *root = c, *up = css_parent_element(c);

    /* A walk in tree order asks of siblings, whose parent's plane is one. */
    if (!css_transform_lays_plane(c)) {
        if (up != h->plane_of) {
            h->plane_of = up;
            for (h->plane = up; h->plane != NULL && !css_transform_lays_plane(h->plane);) h->plane = css_parent_element(h->plane);
        }
        root = h->plane;
    }
    out->on_plane = root != NULL;
    out->at[0] = h->x;
    out->at[1] = h->y;
    return root == NULL || element_view_frame_point(root, h->x, h->y, &out->frame, out->at);
}

/* Whether one of `el`'s client rectangles (asked in this activation) contains the point, a box with one rectangle to
   its border's curve (css-backgrounds-3 §4.3 "Corner Clipping": "the area outside the curve of the border edge does not
   accept pointer events on behalf of the element"). Decided on the rectangles' examples, as every C comparison over a
   CssPx is. */
static bool hit_test_contains(HitTest *h, lxb_dom_element_t *el)
{
    CssPx (*r)[4] = NULL;
    HitPlace p;
    size_t n;
    bool in = false;

    if (!ht_place(h, el, &p)) return false;
    n = element_view_client_rects_in_px(ht_frame(&p), el, &r);
    for (size_t i = 0; i < n && !in; i++) {
        ClipRRect box = { 0 };

        memcpy(box.rect, r[i], sizeof box.rect);
        in = clip_rrect_contains(&box, p.at[0], p.at[1]);
        if (in && n == 1) {
            used_value_border_radii_px(el, box.rect[2], box.rect[3], box.radii);
            in = clip_rrect_contains(&box, p.at[0], p.at[1]);
        }
    }
    free(r);
    return in;
}

/* Whether the point is inside the clips over `el`'s box (core/paint/clip_chain.h, asked in this activation), each on the plane of
   the box that makes it: css-masking-1 §1.1 "Clipping": "there are no hits outside the clip region". */
static bool hit_test_unclipped(HitTest *h, lxb_dom_element_t *el)
{
    static const char asker[] = "core/layout/hit_test.c's hit_test_ask";
    ClipRRect edge;
    HitPlace p;

    for (lxb_dom_element_t *c = clip_chain_containing_block(el); c != NULL; c = clip_chain_containing_block(c)) {
        if (!scroll_container_content_clip_is(c)) continue;
        if (!ht_place(h, c, &p)) return false;
        if (clip_chain_overflow_edge(ht_frame(&p), c, &edge, asker) && !clip_rrect_contains(&edge, p.at[0], p.at[1])) return false;
    }
    for (lxb_dom_node_t *n = lxb_dom_interface_node(el); n != NULL && n->type == LXB_DOM_NODE_TYPE_ELEMENT; n = flat_tree_parent(n)) {
        lxb_dom_element_t *c = lxb_dom_interface_element(n);

        if (!clip_chain_clips(c)) continue;
        if (!ht_place(h, c, &p)) return false;
        if (clip_chain_clip_edge(ht_frame(&p), c, &edge, asker) && !clip_rrect_contains(&edge, p.at[0], p.at[1])) return false;
    }
    return true;
}

/* Whether the point is inside the clipping region of every `clip-path` of `el` and its flat-tree ancestors. Asks the boxes of
   those that have one: false is "not yet" where `*in` is untouched. */
static bool hit_test_clip_path_ask(HitTest *h, lxb_dom_element_t *el, struct LayoutJobDrive *d, bool *in)
{
    bool inside = true;

    for (lxb_dom_node_t *n = lxb_dom_interface_node(el); inside && n != NULL && n->type == LXB_DOM_NODE_TYPE_ELEMENT;
         n = flat_tree_parent(n)) {
        lxb_dom_element_t *c = lxb_dom_interface_element(n);
        CssBasicShapeUsed shape;
        HitPlace p;

        if (css_computed_clip_path_is_none(c) || !element_view_has_box(n)) continue;
        if (!element_view_client_rects_ask(c, d)) return false;
        inside = ht_place(h, c, &p);
        if (!inside || !clip_path_used(ht_frame(&p), c, &shape, "core/layout/hit_test.c's hit_test_ask")) continue;
        inside = clip_path_contains(&shape, p.at[0], p.at[1]);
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
    if (!h->bounded && !h->anywhere) {
        lxb_dom_node_t *doc = lxb_dom_interface_node(h->root->owner_document);
        CssPx w, v;

        while (block_flow_drive_deferred(d)) {
            if (!scroll_bars_window_extent_ask(doc, false, &w) || !scroll_bars_window_extent_ask(doc, true, &v)) continue;
            h->bounded = true;
            break;
        }
        if (!h->bounded) return false;
        /* Chrome 159.0.8154.112 rounds the point, and has a leading gutter take none of the width. */
        h->on_bar = floor(h->x + 0.5) >= w.px || floor(h->y + 0.5) >= v.px;
        if (h->on_bar) h->at = NULL;
    }
    h->plane_of = h->plane = NULL;   /* read again: a style may have been written since the walk last rested */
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
            } else if (hit_test_contains(h, el) && hit_test_unclipped(h, el) && ht_faces(el) && !css_computed_keyword_is(el, "pointer-events", CSS_KEYWORD_NONE) &&
                css_computed_keyword_is(el, "visibility", CSS_KEYWORD_VISIBLE)) {
                bool in = false;

                if (!hit_test_clip_path_ask(h, el, d, &in)) return false;
                if (in && h->every) hit_test_keep(ctx, h, el);
                else if (in && (h->front == NULL || ht_compare(h, h->front, el) < 0)) h->front = el;
            }
            /* Over a layout that stands, no question the box was asked is computed, so none counts it. Charged once its
               answers are whole: how often it was asked for them is the job's and not the path's. */
            thread_work_charge(THREAD_WORK_BOX_READ, 1);
            ++*boxes;
        }
        h->at = box_tree_next_in((lxb_dom_node_t *)n, (lxb_dom_node_t *)h->root, !display_lock_skips(el));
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
