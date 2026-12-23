/* core/layout/hit_test.c — the hit test. See hit_test.h. */
#include <math.h>
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_length.h"
#include "core/css/css_transform_matrix.h"
#include "core/dom/element_view.h"
#include "core/dom/flat_tree.h"
#include "core/dom/pseudo_element.h"
#include "core/layout/box_tree.h"
#include "core/layout/generated_content.h"
#include "core/layout/list_marker.h"
#include "core/layout/replaced_element.h"
#include "core/layout/block_flow.h"
#include "core/layout/hit_test.h"
#include "core/layout/layout_job.h"
#include "core/layout/scroll_bars.h"
#include "core/layout/scroll_container.h"
#include "core/layout/scrolling_area.h"
#include "core/layout/used_value.h"
#include "core/paint/clip_chain.h"
#include "core/paint/clip_path.h"
#include "core/paint/stacking_order.h"
#include "core/timing/thread_work.h"
#include "solver/flow.h"   /* the running flow's counts of the writes a kept test is stamped with */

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

/* Where box `c` and the point are both told without the transforms over them: `c`'s own plane, or the client coordinates. */
typedef struct {
    ElementViewFrame frame;
    bool             on_plane;
    double           at[2];
} HitPlace;

static const ElementViewFrame *ht_frame(const HitPlace *p) { return p->on_plane ? &p->frame : NULL; }

/* A box the point was told against: the place of both, and the corner of its border box there. */
typedef struct {
    HitPlace place;
    double   corner[2];
    bool     stated;
} HitBox;

/* css-transforms-1 §2 "The Transform Rendering Model" lays a transformed box in its own coordinate system, so the point is taken to
   that and not the box to a rectangle around where it is shown. False where the plane holds no such point. */
static bool ht_place(HitTest *h, lxb_dom_element_t *c, HitPlace *out)
{
    lxb_dom_element_t *root = c, *up = css_parent_element(c);

    /* A walk in tree order asks of siblings, whose parent's plane is one. */
    if (!css_transform_paints_apart(c)) {
        if (up != h->plane_of) {
            h->plane_of = up;
            for (h->plane = up; h->plane != NULL && !css_transform_paints_apart(h->plane);) h->plane = css_parent_element(h->plane);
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
   CssPx is. Where `el` and the point have one plane, `box` is their place on it and the corner of `el`'s border box there. */
static bool hit_test_contains(HitTest *h, lxb_dom_element_t *el, HitBox *box_at)
{
    CssPx (*r)[4] = NULL, all[4];
    HitPlace p;
    size_t n;
    bool in = false;

    box_at->stated = false;
    if (!ht_place(h, el, &p)) return false;
    n = element_view_client_rects_in_px(ht_frame(&p), el, &r);
    if (n > 0) {
        element_view_enclosing_box_px((const CssPx (*)[4])r, n, all);
        *box_at = (HitBox){ .place = p, .corner = { all[0].px, all[1].px }, .stated = true };
    }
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

/* Whether a box below `el` may take the point (core/layout/scrolling_area.h's reach, kept with the layout, asked under the drive):
   false is "not yet" where `*in` is untouched. A pixel is left to the rounding of the rectangles the boxes are tested by. */
static bool hit_test_enters_ask(lxb_dom_element_t *el, const HitBox *box, struct LayoutJobDrive *d, bool *in)
{
    static const double SLACK = 1.0;
    const lxb_dom_node_t *n = lxb_dom_interface_node(el);
    bool inside = true;

    *in = true;
    if (!box->stated || !scrolling_area_holds(el) || replaced_element_is(el) || box_tree_next_in((lxb_dom_node_t *)n, (lxb_dom_node_t *)n, true) == NULL)
        return true;
    for (unsigned k = 0; k < 4 && inside; k++) {
        const bool vertical = k < 2, hi = (k & 1) != 0;
        const double at = box->place.at[vertical] - box->corner[vertical];
        ScrollingAreaReach reach;
        bool asked = false;

        while (!asked && block_flow_drive_deferred(d)) asked = scrolling_area_reach_ask(el, vertical, hi, &reach);
        if (!asked) return false;
        if (reach.n > 0 || reach.apart) return true;   /* a box of it is placed elsewhere, or reaches further than it says */
        if (k == 0) {
            ClipRRect edge;

            if (clip_chain_overflow_edge(ht_frame(&box->place), el, &edge, "core/layout/hit_test.c's hit_test_ask"))
                inside = clip_rrect_contains(&edge, box->place.at[0], box->place.at[1]);
        }
        if (reach.closed) continue;
        if (!reach.has) inside = false;
        else if (hi ? at > reach.at.px + SLACK : at < reach.at.px - SLACK) inside = false;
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

/* What a hit test of `h`'s kind and point leaves in this activation's job. */
static KeptHit ht_kept(const HitTest *h)
{
    KeptHit k = { .held = true, .on_bar = h->on_bar, .x = h->x, .y = h->y, .root = h->root, .front = h->front,
                  .ink = flow_running_ink_writes(), .scrolls = flow_running_scroll_writes() };

    (void)flow_running_cascade_writes(&k.styles);
    return k;
}

/* The test is answered by the last one, where that was of its point and nothing was written since. */
static bool ht_from_kept(HitTest *h)
{
    const KeptHit *k = layout_job_entered_hit(), now = ht_kept(h);

    if (!k->held || h->every || h->anywhere || h->at != h->root || h->bounded || k->root != now.root || k->x != now.x ||
        k->y != now.y || k->styles != now.styles || k->ink != now.ink || k->scrolls != now.scrolls)
        return false;
    h->front = k->front;
    h->on_bar = k->on_bar;
    h->at = NULL;
    return true;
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
        bool enters = true;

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
            HitBox box;

            if (!element_view_client_rects_ask(el, d) || !clip_chain_ask(el, CLIP_CHAIN_BOX, d)) return false;
            if (h->anywhere) {
                if (hit_test_has_area(el) && !css_computed_keyword_is(el, "pointer-events", CSS_KEYWORD_NONE) &&
                    css_computed_keyword_is(el, "visibility", CSS_KEYWORD_VISIBLE)) {
                    h->front = el;
                    h->at = NULL;
                    break;
                }
            } else {
                bool in = hit_test_contains(h, el, &box) && hit_test_unclipped(h, el) &&
                          !css_computed_keyword_is(el, "pointer-events", CSS_KEYWORD_NONE) &&
                          css_computed_keyword_is(el, "visibility", CSS_KEYWORD_VISIBLE);

                if (!hit_test_enters_ask(el, &box, d, &enters)) return false;
                if (in && !hit_test_clip_path_ask(h, el, d, &in)) return false;
                if (in && h->every) hit_test_keep(ctx, h, el);
                else if (in && (h->front == NULL || stacking_order_compare(h->front, el) < 0)) h->front = el;
            }
            /* Over a layout that stands, no question the box was asked is computed, so none counts it. Charged once its
               answers are whole: how often it was asked for them is the job's and not the path's. */
            thread_work_charge(THREAD_WORK_BOX_READ, 1);
            ++*boxes;
        }
        h->at = box_tree_next_in((lxb_dom_node_t *)n, (lxb_dom_node_t *)h->root, enters);
    }
    return true;
}

bool hit_test_ask(JSContext *ctx, HitTest *h, struct LayoutJobDrive *d)
{
    ThreadWorkSpan tw;
    uint64_t boxes = 0;
    bool done;

    thread_work_begin(&tw);
    if (ht_from_kept(h)) {
        thread_work_charge(THREAD_WORK_BOX_READ, 1);
        done = true;
        boxes = 1;
    } else {
        done = hit_test_walk(ctx, h, d, &boxes);
        if (done && !h->every && !h->anywhere) *layout_job_entered_hit() = ht_kept(h);
    }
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
