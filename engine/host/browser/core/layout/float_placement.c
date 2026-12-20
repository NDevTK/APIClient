/* CSS 2.2 §9.5.1's placement of one float among its context's floats. See float_placement.h. */
#include <stdbool.h>
#include <stdlib.h>

#include "check.h"
#include "core/dom/flat_tree.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_display.h"
#include "core/layout/block_flow.h"
#include "core/layout/box_subject.h"
#include "core/layout/float_placement.h"
#include "core/layout/flow_placement.h"
#include "core/layout/flow_position.h"
#include "core/layout/used_value.h"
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

/* §9.5.1's placement of float `f`, given the margin boxes of every earlier float of its context (`placed`, `n`
   of them), from `*start` in the context root's frame when the line box fill states it, else from where §9.4.1's
   stack stands at the float, its containing block's top content edge being `frame_at` when that block is
   `frame_el` and the recorded one otherwise. */
static bool get_place(lxb_dom_element_t *f, lxb_dom_element_t *root, const FlowFloatBox *placed, size_t n,
                      const CssPx *start_at, const lxb_dom_element_t *frame_el, CssPx frame_at, FlowFloatBox *out)
{
    lxb_dom_element_t *cb = block_flow_static_position_containing_block(f);
    CssPx start, frame_top = css_px(0.0), cb_left, cb_right, y, w, h;
    bool clear_left, clear_right;
    size_t i;
    char fbuf[160], cbuf[160];

    if (!float_placement_margin_width_ask(f, &w)) return false;
    /* The border box's height, read below, is asked first so a resting drive can stop where it reads the float's
       content: §10.6.7's for a block container, and css-grid-1 §5.2's or css-flexbox-1's for a floated grid or
       flex container, which is no block container. */
    if (!used_value_margin_edge_ask(f, true, &h) || !float_placement_content_left_ask(cb, root)) return false;
    /* "A floating box's outer top may not be higher than the top of its containing block. When the float occurs
       between two collapsing margins, the float is positioned as if it had an otherwise empty anonymous block
       parent taking part in the flow", which is where §9.4.1's stack stands at the float's place
       (`block_flow_float_top_ask`), and "the outer top of a floating box may not be higher than the outer top
       of any block or floated box generated by an element earlier in the source document", which that place
       already is for the block boxes. */
    if (start_at != NULL) {
        y = *start_at;
    } else {
        if (!block_flow_float_top_ask(f, &start)) return false;
        if (cb == frame_el) {
            frame_top = frame_at;
        } else {
            CHECKF(flow_placement_bfc_frame_peek(cb, &frame_top),
                   "%s, in %s: the walk of this float's containing block answered the float's place and recorded "
                   "no top content edge in its formatting context; every walk with a placement record held writes "
                   "one", box_subject(f, fbuf, sizeof fbuf), box_subject(cb, cbuf, sizeof cbuf));
        }
        y = css_px_add(frame_top, start);
    }
    cb_left = float_placement_content_left(cb, root);
    cb_right = css_px_add(cb_left, used_value_containing_block_width(f));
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
            break;
        }
        y = next;
    }
    return true;
}

/* Places the floats of `f`'s context in document order up to `f`, `f` from `*start_at` when given. A float on
   a line is the line box fill's to place: an earlier one not yet placed has its containing block's walk asked,
   which runs that fill. False ("not yet") when a walk, search or measurement was deferred. */
static bool get_place_through(lxb_dom_element_t *f, const CssPx *start_at, FlowFloatBox *out)
{
    lxb_dom_node_t *parent;
    lxb_dom_element_t *root, **v;
    FlowFloatBox *boxes;
    size_t n, i, k;
    char fbuf[160];

    parent = flat_tree_parent(lxb_dom_interface_node(f));
    DCHECKF(parent != NULL && parent->type == LXB_DOM_NODE_TYPE_ELEMENT, "%s floats with no element parent",
            box_subject(f, fbuf, sizeof fbuf));
    root = block_flow_context_root(lxb_dom_interface_element(parent));
    if (!block_flow_context_floats_ask(lxb_dom_interface_element(parent), &v, &n)) return false;
    for (k = 0; k < n && v[k] != f; k++) {}
    CHECKF(k < n, "%s floats and is not among its context's floats", box_subject(f, fbuf, sizeof fbuf));
    boxes = lexbor_malloc((k + 1) * sizeof *boxes);
    CHECK(boxes != NULL, "out of memory placing one block formatting context's floats");
    /* Document order, each against those before it; a placement already recorded stays. */
    for (i = 0; i <= k; i++) {
        if (flow_placement_float_box_peek(v[i], &boxes[i])) continue;
        if (i == k && start_at != NULL) {
            if (!get_place(v[i], root, boxes, i, start_at, NULL, css_px(0.0), &boxes[i])) goto not_yet;
        } else if (block_flow_float_on_line(v[i])) {
            if (!block_flow_walk_ask(block_flow_static_position_containing_block(v[i]))) goto not_yet;
            CHECKF(flow_placement_float_box_peek(v[i], &boxes[i]),
                   "%s: its containing block's walk ran its line boxes and did not place this float on one",
                   box_subject(v[i], fbuf, sizeof fbuf));
            continue;
        } else if (!get_place(v[i], root, boxes, i, NULL, NULL, css_px(0.0), &boxes[i])) {
            goto not_yet;
        }
        flow_placement_float_box_record(v[i], boxes[i]);
    }
    *out = boxes[k];
    free(boxes);
    free(v);
    return true;
not_yet:
    free(boxes);
    free(v);
    return false;
}

bool float_placement_ask(lxb_dom_element_t *f, FlowFloatBox *out)
{
    char fbuf[160];

    DCHECKF(f != NULL && block_flow_is_floated(f), "%s: §9.5.1's placement was asked of a box that does not float",
            f != NULL ? box_subject(f, fbuf, sizeof fbuf) : "(no element)");
    CHECK(flow_placement_is_held(), "§9.5.1's placement was asked with no placement record held; the walks it "
                                    "reads record their frames only there");
    if (flow_placement_float_box_peek(f, out)) return true;
    return get_place_through(f, NULL, out);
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
        if (!get_place(v[i], root, out, i, NULL, el, frame_top, &out[i])) return false;
    }
    return true;
}

bool float_placement_place_at(lxb_dom_element_t *f, CssPx top, FlowFloatBox *out)
{
    char fbuf[160];

    DCHECKF(f != NULL && block_flow_float_on_line(f), "%s: a float was placed at a line it is not on",
            f != NULL ? box_subject(f, fbuf, sizeof fbuf) : "(no element)");
    CHECK(flow_placement_is_held(), "§9.5.1's placement was asked with no placement record held");
    if (flow_placement_float_box_peek(f, out)) return true;
    return get_place_through(f, &top, out);
}
