/* core/paint/clip_chain.c — the clips over a box. See clip_chain.h. */
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/css/css_computed_value.h"
#include "core/dom/element_scroll_position.h"
#include "core/dom/element_view.h"
#include "core/dom/flat_tree.h"
#include "core/layout/layout_job.h"
#include "core/layout/scroll_container.h"
#include "core/layout/used_value.h"
#include "core/paint/clip_chain.h"

static bool cc_out_of_flow(lxb_dom_element_t *el)
{
    return css_computed_keyword_is(el, "position", CSS_KEYWORD_ABSOLUTE) ||
           css_computed_keyword_is(el, "position", CSS_KEYWORD_FIXED);
}

/* Whether `el` is a box css-masking-1 Appendix A's `clip` clips: absolutely positioned, with a box, and a
   computed value other than `auto`. */
static bool cc_clips(lxb_dom_element_t *el)
{
    char *v;
    bool clips;

    if (!cc_out_of_flow(el) || !element_view_has_box(lxb_dom_interface_node(el))) return false;
    v = css_computed_value(el, "clip");
    DCHECK(v != NULL, "css-masking-1 Appendix A's computed `clip` came back as no value; its row derives one");
    clips = strcmp(v, "auto") != 0;
    free(v);
    return clips;
}

/* The next element of the chain above `el`: its flat-tree parent. */
static lxb_dom_element_t *cc_next(lxb_dom_element_t *el)
{
    lxb_dom_node_t *p = flat_tree_parent(lxb_dom_interface_node(el));

    return p != NULL && p->type == LXB_DOM_NODE_TYPE_ELEMENT ? lxb_dom_interface_element(p) : NULL;
}

/* The next element of `el`'s containing block chain (css-overflow-3 §2.3 "Scrolling Overflow"), NULL at the initial
   containing block and at the viewport. */
static lxb_dom_element_t *cc_containing_block(lxb_dom_element_t *el)
{
    lxb_dom_element_t *anc = NULL;

    if (!cc_out_of_flow(el)) return used_value_containing_block_link(el).element;
    switch (used_value_abs_containing_block(el, &anc)) {
    case USED_VALUE_ABS_CB_INITIAL:
    case USED_VALUE_ABS_CB_VIEWPORT:
        return NULL;
    case USED_VALUE_ABS_CB_PADDING_EDGE:
    case USED_VALUE_ABS_CB_INLINE:
        break;
    }
    return anc;
}

/* The first element whose overflow clip `which` asks of `el`. */
static lxb_dom_element_t *cc_first(lxb_dom_element_t *el, ClipChain which)
{
    if (which == CLIP_CHAIN_CSS || !element_view_has_box(lxb_dom_interface_node(el))) return NULL;
    return which == CLIP_CHAIN_CONTENTS ? el : cc_containing_block(el);
}

/* `out` narrowed to `r` on one axis (`k` 0 for x, 1 for y). */
static void cc_narrow(CssPx out[4], const CssPx r[4], int k)
{
    CssPx end = css_px_min(css_px_add(out[k], out[k + 2]), css_px_add(r[k], r[k + 2]));

    out[k] = css_px_max(out[k], r[k]);
    out[k + 2] = css_px_max(css_px_sub(end, out[k]), css_px(0.0));
}

bool clip_chain_ask(lxb_dom_element_t *el, ClipChain which, struct LayoutJobDrive *d)
{
    lxb_dom_element_t *c;

    DCHECK(el != NULL, "a clip chain was asked of no element");
    for (c = cc_first(el, which); c != NULL; c = cc_containing_block(c))
        if (scroll_container_content_clip_is(c) && !element_view_client_rects_ask(c, d)) return false;
    for (c = el; c != NULL; c = cc_next(c))
        if (cc_clips(c) && !element_view_client_rects_ask(c, d)) return false;
    return true;
}

/* Adds the padding edge's curve of `el`, whose padding box is `r`, to `out` where any corner has one. */
static void cc_round(const ElementViewFrame *frame, ClipRegion *out, lxb_dom_element_t *el, const CssPx r[4], const char *asker)
{
    CssPx box[4], in[4];
    ClipRRect rr;
    bool curved = false;

    element_view_bounding_box_served_px(frame, el, box, asker);
    used_value_border_widths_px(el, in);
    used_value_inner_radii_px(el, box[2], box[3], in, rr.radii);
    for (int c = 0; c < 4 && !curved; c++) curved = rr.radii[c][0].px > 0.0;
    if (!curved) return;
    memcpy(rr.rect, r, sizeof rr.rect);
    out->rounded = realloc(out->rounded, (out->rounded_n + 1) * sizeof *out->rounded);
    CHECK(out->rounded != NULL, "out of memory growing a clip chain's rounded clips");
    out->rounded[out->rounded_n++] = rr;
}

bool clip_chain_region(const ElementViewFrame *frame, lxb_dom_element_t *el, ClipChain which, ClipRegion *out,
                       const char *asker)
{
    lxb_dom_element_t *const root = frame != NULL ? frame->root : NULL;
    lxb_dom_element_t *c;
    CssPx r[4];
    bool clipped = false;

    DCHECK(el != NULL && out != NULL && asker != NULL, "a clip chain's region was read with an operand missing");
    *out = (ClipRegion){ 0 };
    out->rect[0] = out->rect[1] = css_px(-CLIP_CHAIN_UNBOUNDED);
    out->rect[2] = out->rect[3] = css_px(2.0 * CLIP_CHAIN_UNBOUNDED);
    for (c = el == root && which != CLIP_CHAIN_CONTENTS ? NULL : cc_first(el, which); c != NULL;
         c = c == root ? NULL : cc_containing_block(c)) {
        bool x = scroll_container_content_clip_axis_is(c, false), y = scroll_container_content_clip_axis_is(c, true);

        if (!x && !y) continue;
        element_view_overflow_clip_rect_served_px(frame, c, r, asker);
        if (x) cc_narrow(out->rect, r, 0);
        if (y) cc_narrow(out->rect, r, 1);
        if (x && y) cc_round(frame, out, c, r, asker);
        clipped = true;
    }
    for (c = el; c != NULL; c = c == root ? NULL : cc_next(c)) {
        CssPx box[4];

        if (!cc_clips(c)) continue;
        element_view_bounding_box_served_px(frame, c, box, asker);
        if (!css_computed_clip_region(c, box, r)) continue;
        /* `clip` cuts every descendant, a fixed one of a box the window scrolls among them. */
        out->parts = out->parts || element_scroll_position_window_moves(c) != element_scroll_position_window_moves(el);
        cc_narrow(out->rect, r, 0);
        cc_narrow(out->rect, r, 1);
        clipped = true;
    }
    return clipped;
}

void clip_region_free(ClipRegion *region)
{
    free(region->rounded);
    region->rounded = NULL;
    region->rounded_n = 0;
}

bool clip_rrect_has_area(const ClipRRect *r, const ClipRRect *clip)
{
    double x0 = r->rect[0].px, y0 = r->rect[1].px, x1 = x0 + r->rect[2].px, y1 = y0 + r->rect[3].px;

    if (clip) {
        x0 = fmax(x0, clip->rect[0].px);
        y0 = fmax(y0, clip->rect[1].px);
        x1 = fmin(x1, clip->rect[0].px + clip->rect[2].px);
        y1 = fmin(y1, clip->rect[1].px + clip->rect[3].px);
    }
    return x0 < x1 && y0 < y1;
}

bool clip_rrect_contains(const ClipRRect *r, double x, double y)
{
    double x0 = r->rect[0].px, y0 = r->rect[1].px, x1 = x0 + r->rect[2].px, y1 = y0 + r->rect[3].px;

    if (!(x >= x0 && x < x1 && y >= y0 && y < y1)) return false;
    for (int c = 0; c < 4; c++) {
        double rx = r->radii[c][0].px, ry = r->radii[c][1].px;
        double dx = c == 0 || c == 3 ? x0 + rx - x : x - (x1 - rx);
        double dy = c < 2 ? y0 + ry - y : y - (y1 - ry);

        if (rx > 0.0 && dx > 0.0 && dy > 0.0 && dx * dx / (rx * rx) + dy * dy / (ry * ry) > 1.0) return false;
    }
    return true;
}
