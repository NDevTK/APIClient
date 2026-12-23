/* CSS 2.2 §9.5.1's placement of one float among its context's floats. See float_placement.h. */
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/dom/flat_tree.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_display.h"
#include "core/layout/block_flow.h"
#include "core/layout/box_subject.h"
#include "core/layout/float_placement.h"
#include "core/layout/flow_placement.h"
#include "core/layout/flow_position.h"
#include "core/layout/item_edges.h"
#include "core/layout/layout_job.h"
#include "core/layout/used_value.h"
#include "core/timing/thread_work.h"
#include <lexbor/core/base.h>   /* lexbor_malloc: the allocator the engine gives its refusal edge */

/* §9.4.1's horizontal rule applied down the chain of containing blocks, which in one block formatting context is
   the chain of in-flow block containers. CSS 2.2 §9.4.3's relative translation moves no box of this frame
   ("Offsetting a box (B1) in this way has no effect on the box (B2) that follows"), so none is added. */
CssPx float_placement_content_left(lxb_dom_element_t *cb, lxb_dom_element_t *root)
{
    CssPx left = css_px(0.0);
    lxb_dom_element_t *x;
    char xbuf[160], rbuf[160];

    for (x = cb; x != root; x = used_value_containing_block(x)) {
        DCHECKF(x != NULL && block_flow_context_root(x) == root,
                "%s: the chain of containing blocks from a float's containing block left its block formatting "
                "context before reaching the context root %s",
                x != NULL ? box_subject(x, xbuf, sizeof xbuf) : "(none)", box_subject(root, rbuf, sizeof rbuf));
        left = css_px_add(left, css_px_add(flow_block_inline_offset(x), used_value_leading_edge_px(x, false)));
    }
    return left;
}

bool float_placement_content_left_ask(lxb_dom_element_t *cb, lxb_dom_element_t *root)
{
    lxb_dom_element_t *x;

    for (x = cb; x != NULL && x != root; x = used_value_containing_block(x))
        if (!used_value_offset_operands_ask(x, false) || !used_value_surround_ask(x, false)) return false;
    return true;
}

/* Whether the placed margin box `o` shares a vertical position with the band `[y, y + h)` a float of height `h`
   would take. A float of zero height occupies the line `y` alone, which a box spanning it still shares. */
static bool get_overlaps(const FlowFloatBox *o, CssPx y, CssPx h)
{
    double bottom = o->top.px + o->height.px;

    return bottom > y.px && (o->top.px < y.px + h.px || o->top.px <= y.px);
}

bool float_placement_band(const FlowFloatBox *placed, size_t n, CssPx y, CssPx h, CssPx *left, CssPx *right,
                          CssPx *next)
{
    bool any = false;
    size_t i;

    for (i = 0; i < n; i++) {
        CssPx bottom = css_px_add(placed[i].top, placed[i].height);

        if (!get_overlaps(&placed[i], y, h)) continue;
        if (placed[i].right) *right = css_px_min(*right, placed[i].left);
        else *left = css_px_max(*left, css_px_add(placed[i].left, placed[i].width));
        *next = any ? css_px_min(*next, bottom) : bottom;
        any = true;
    }
    return any;
}

bool float_placement_margin_width_ask(lxb_dom_element_t *f, CssPx *out)
{
    /* §10.3.5's shrink-to-fit width reads the float's content, and §10.1's chain of containing-block widths
       (which `get_place` reads for the float's band) can itself be a shrink-to-fit width that reads its
       content; both are asked first so a resting drive can stop. */
    return used_value_margin_edge_ask(f, false, out);
}

/* The measurements §9.5.1 reads of float `f`, asked: its margin box's width `*w` and height `*h`, the used
   lengths that place its containing block `cb`'s left content edge in context root `root`'s frame, and `cb`'s
   content width `*cb_w`, which CSS 2.1 §10.1's second case makes the containing block's width. The border box's
   height is asked so a resting drive can stop where it reads the float's content: §10.6.7's for a block
   container, and css-grid-1 §5.2's or css-flexbox-1's for a floated grid or flex container. */
static bool get_measure_ask(lxb_dom_element_t *f, lxb_dom_element_t *cb, lxb_dom_element_t *root, CssPx *w, CssPx *h,
                            CssPx *cb_w)
{
    CssPx rec_w;
    char fbuf[160];

    if (!float_placement_margin_width_ask(f, w) || !used_value_margin_edge_ask(f, true, h) ||
        !item_edges_wrapper_extent_ask(f) || !float_placement_content_left_ask(cb, root) ||
        !used_value_content_ask(cb, false, cb_w))
        return false;
    /* CSS 2.1 §17.4 floats a table's wrapper box, whose captions are part of its height. */
    *h = css_px_add(*h, item_edges_wrapper_extent(f, true));
    DCHECKF(!used_value_containing_block_width_held(f, &rec_w) || rec_w.px == cb_w->px,
            "%s: §10.1's recorded containing-block width (%g) is not its static-position containing block's content "
            "width (%g); a float's containing block is the nearest block container ancestor's content edge",
            box_subject(f, fbuf, sizeof fbuf), rec_w.px, cb_w->px);
    return true;
}

/* Where §9.5.1 starts float `f`, which sits on no line, in the context root's frame. "A floating box's outer top
   may not be higher than the top of its containing block. When the float occurs between two collapsing margins,
   the float is positioned as if it had an otherwise empty anonymous block parent taking part in the flow", which
   is where §9.4.1's stack stands at the float's place (`block_flow_float_top_ask`); "the outer top of a floating
   box may not be higher than the outer top of any block or floated box generated by an element earlier in the
   source document" already holds there for the block boxes. Its containing block `cb`'s top content edge is
   `frame_at` when that block is `frame_el`, and the recorded one otherwise. */
static bool get_start_ask(lxb_dom_element_t *f, lxb_dom_element_t *cb, const lxb_dom_element_t *frame_el,
                          CssPx frame_at, CssPx *out)
{
    CssPx start, frame_top = frame_at;
    char fbuf[160], cbuf[160];

    if (!block_flow_float_top_ask(f, &start)) return false;
    if (cb != frame_el)
        CHECKF(flow_placement_bfc_frame_read(cb, &frame_top),
               "%s, in %s: the walk of this float's containing block answered the float's place and recorded no "
               "top content edge in its formatting context; every walk with a placement record held writes one",
               box_subject(f, fbuf, sizeof fbuf), box_subject(cb, cbuf, sizeof cbuf));
    *out = css_px_add(frame_top, start);
    return true;
}

/* §9.5.1's placement of float `f` from `y` in the context root's frame, given its margin box's size `w` by `h` and
   the margin boxes of every earlier float of its context (`placed`, `n` of them), between its containing block
   `cb`'s content edges, `cb_w` apart. Reads only what get_measure_ask asked. */
static void get_place_from(lxb_dom_element_t *f, lxb_dom_element_t *cb, lxb_dom_element_t *root,
                           const FlowFloatBox *placed, size_t n, CssPx y, CssPx w, CssPx h, CssPx cb_w,
                           FlowFloatBox *out)
{
    CssPx cb_left = float_placement_content_left(cb, root);
    CssPx cb_right = css_px_add(cb_left, cb_w);
    bool clear_left, clear_right;
    size_t i;

    out->width = w;
    out->height = h;
    out->right = block_flow_float_is_right(f);
    /* "The outer top of a floating box may not be higher than the outer top of any ... floated box generated by
       an element earlier in the source document." Earlier floats' tops never decrease, so the last is the
       highest of them. */
    if (n > 0) y = css_px_max(y, placed[n - 1].top);
    /* CSS 2.2 §9.5.2's constraint for a float with `clear` set: "The top outer edge of the float must be below the
       bottom outer edge of all earlier left-floating boxes (in the case of 'clear: left'), or all earlier
       right-floating boxes (in the case of 'clear: right'), or both ('clear: both')." */
    if (block_flow_clear_sides(f, &clear_left, &clear_right))
        for (i = 0; i < n; i++)
            if (placed[i].right ? clear_right : clear_left)
                y = css_px_max(y, css_px_add(placed[i].top, placed[i].height));
    for (;;) {
        CssPx left = cb_left, right = cb_right, next = css_px(0.0);
        /* The edges the floats beside the band leave: "for each such earlier box, either the left outer edge of
           the current box must be to the right of the right outer edge of the earlier box, or its top must be
           lower than the bottom of the earlier box", and "the right outer edge of a left-floating box may not be
           to the right of the left outer edge of any right-floating box that is next to it". */
        bool any = float_placement_band(placed, n, y, h, &left, &right, &next);

        /* "A floating box must be placed as high as possible": it stays at `y` if it fits between those edges,
           and with no float beside it at all it stays whatever its width ("a left float may not stick out at the
           right edge, unless it is already as far to the left as possible"). Otherwise it moves down to the
           nearest bottom among the floats beside it, which is below `y`. */
        if (!any || left.px + w.px <= right.px) {
            out->top = y;
            out->left = out->right ? css_px_sub(right, w) : left;
            return;
        }
        y = next;
    }
}

/* The floats placed before float `f` in its context: `*root` the context root, `*k` the floats before `f`, and
   `*boxes` (the caller frees it) their margin boxes. Placing a float places every float before it, so this asks
   the placement of the one just before `f` alone. False ("not yet") when that placement was deferred; nothing is
   then held. */
static bool get_earlier_ask(lxb_dom_element_t *f, lxb_dom_element_t **root, size_t *k, FlowFloatBox **boxes)
{
    lxb_dom_element_t *parent, **v;
    FlowFloatBox last;
    size_t n, i;
    char fbuf[160], ebuf[160];

    parent = box_tree_parent(box_tree_child_of_node(lxb_dom_interface_node(f)));
    DCHECKF(parent != NULL, "%s floats with no element parent",
            box_subject(f, fbuf, sizeof fbuf));
    *root = block_flow_context_root(parent);
    if (!block_flow_context_floats_ask(parent, &v, &n)) return false;
    for (*k = 0; *k < n && v[*k] != f; (*k)++) {}
    CHECKF(*k < n, "%s floats and is not among its context's floats", box_subject(f, fbuf, sizeof fbuf));
    if (*k > 0 && !float_placement_ask(v[*k - 1], &last)) {
        layout_job_scratch_free(v);
        return false;
    }
    *boxes = layout_job_scratch_alloc((*k + 1) * sizeof **boxes);
    CHECK(*boxes != NULL, "out of memory placing one block formatting context's floats");
    for (i = 0; i < *k; i++)
        CHECKF(flow_placement_float_box_read(v[i], &(*boxes)[i]),
               "%s is placed and %s, an earlier float of its context, is not; a float is recorded only once every "
               "float before it is", box_subject(v[*k - 1], fbuf, sizeof fbuf), box_subject(v[i], ebuf, sizeof ebuf));
    layout_job_scratch_free(v);
    return true;
}

bool float_placement_ask(lxb_dom_element_t *f, FlowFloatBox *out)
{
    LayoutQuestion q = layout_question(LAYOUT_Q_FLOAT_PLACE, f, 1u);
    LayoutAnswer a;
    lxb_dom_element_t *cb;
    CssPx start;
    char fbuf[160];

    DCHECKF(f != NULL && block_flow_is_floated(f), "%s: §9.5.1's placement was asked of a box that does not float",
            f != NULL ? box_subject(f, fbuf, sizeof fbuf) : "(no element)");
    CHECK(flow_placement_is_held(), "§9.5.1's placement was asked with no placement record held; the walks it "
                                    "reads record their frames only there");
    if (flow_placement_float_box_peek(f, out)) return true;
    /* The walk of the float's containing block places a float on one of its lines, and states where its stack
       stands at any other float. Both are asked here, before the float's own question, so that walk never runs
       while the question is open: the walk asks the placement of the floats it has passed. */
    cb = block_flow_static_position_containing_block(f);
    if (!block_flow_content_styles_ask(cb)) return false;
    if (block_flow_float_on_line(f)) {
        if (!block_flow_walk_ask(cb)) return false;
        CHECKF(flow_placement_float_box_read(f, out),
               "%s: its containing block's walk ran its line boxes and did not place this float on one",
               box_subject(f, fbuf, sizeof fbuf));
        return true;
    }
    /* That walk's place in the context may be another's to state, which asks this float too. */
    if (!block_flow_float_top_ask(f, &start) || !flow_placement_bfc_frame_settle_ask(cb)) return false;
    LAYOUT_QUESTION_REPEAT_CHECK(q,
        "A float's placement asked for itself: a measurement or the stack position it starts from read the float's "
        "own margin box. Fix it at the rule that re-enters, never by a limit.");
    if (!layout_job_ask(q, &a)) return false;
    *out = a.float_box;
    return true;
}

bool float_placement_question_run(LayoutQuestion q, LayoutAnswer *a)
{
    lxb_dom_element_t *f = q.element, *cb, *root;
    FlowFloatBox *boxes, b;
    CssPx w, h, y, cb_w;
    size_t k;
    char fbuf[160];

    DCHECKF(q.kind == LAYOUT_Q_FLOAT_PLACE && f != NULL && q.code == 1u,
            "a float placement body was handed a question of kind %d with parameter %u", (int)q.kind, q.code);
    cb = block_flow_static_position_containing_block(f);
    /* Placing a float places every float before it. float_placement_ask asked the walk that states where the
       stack stands at this float, which sits on no line. */
    DCHECKF(!block_flow_float_on_line(f), "%s: a float on a line reached its placement question, which the line box "
            "fill's walk answers instead", box_subject(f, fbuf, sizeof fbuf));
    if (!flow_placement_float_box_peek(f, &b)) {
        if (!get_earlier_ask(f, &root, &k, &boxes)) return false;
        if (!get_measure_ask(f, cb, root, &w, &h, &cb_w) || !get_start_ask(f, cb, NULL, css_px(0.0), &y)) {
            layout_job_scratch_free(boxes);
            return false;
        }
        get_place_from(f, cb, root, boxes, k, y, w, h, cb_w, &b);
        layout_job_scratch_free(boxes);
        flow_placement_float_box_record(f, b);
    }
    a->float_box = b;
    return true;
}

bool float_placement_trial(lxb_dom_element_t *el, CssPx frame_top, lxb_dom_element_t *const *v, size_t n,
                           FlowFloatBox *out)
{
    lxb_dom_element_t *root;
    size_t i;
    char fbuf[160];

    DCHECK(el != NULL && (v != NULL || n == 0) && out != NULL, "a trial placement was asked with nothing to place");
    CHECK(flow_placement_is_held(), "§9.5.1's trial placement was asked with no placement record held");
    root = block_flow_context_root(el);
    for (i = 0; i < n; i++) {
        if (flow_placement_float_box_peek(v[i], &out[i])) continue;
        DCHECKF(!block_flow_float_on_line(v[i]), "%s sits on a line and is not placed, and a trial placement places "
                "no line box fill; its caller refuses such a float", box_subject(v[i], fbuf, sizeof fbuf));
        lxb_dom_element_t *cb = block_flow_static_position_containing_block(v[i]);
        CssPx w, h, y, cb_w;

        if (!get_measure_ask(v[i], cb, root, &w, &h, &cb_w) || !get_start_ask(v[i], cb, el, frame_top, &y))
            return false;
        get_place_from(v[i], cb, root, out, i, y, w, h, cb_w, &out[i]);
    }
    return true;
}

bool float_placement_place_at(lxb_dom_element_t *f, CssPx top, FlowFloatBox *out)
{
    lxb_dom_element_t *cb, *root;
    FlowFloatBox *boxes;
    CssPx w, h, cb_w;
    size_t k;
    char fbuf[160];

    DCHECKF(f != NULL && block_flow_float_on_line(f), "%s: a float was placed at a line it is not on",
            f != NULL ? box_subject(f, fbuf, sizeof fbuf) : "(no element)");
    CHECK(flow_placement_is_held(), "§9.5.1's placement was asked with no placement record held");
    if (flow_placement_float_box_peek(f, out)) return true;
    cb = block_flow_static_position_containing_block(f);
    if (!get_earlier_ask(f, &root, &k, &boxes)) return false;
    if (!get_measure_ask(f, cb, root, &w, &h, &cb_w)) {
        layout_job_scratch_free(boxes);
        return false;
    }
    get_place_from(f, cb, root, boxes, k, top, w, h, cb_w, out);
    layout_job_scratch_free(boxes);
    flow_placement_float_box_record(f, *out);
    return true;
}
