/* core/paint/clip_chain.c — the clips over a box. See clip_chain.h. */
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/css/css_computed_value.h"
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

bool clip_chain_region(lxb_dom_element_t *el, ClipChain which, CssPx out[4], const char *asker)
{
    lxb_dom_element_t *c;
    CssPx r[4];
    bool clipped = false;

    DCHECK(el != NULL && out != NULL && asker != NULL, "a clip chain's region was read with an operand missing");
    out[0] = out[1] = css_px(-CLIP_CHAIN_UNBOUNDED);
    out[2] = out[3] = css_px(2.0 * CLIP_CHAIN_UNBOUNDED);
    for (c = cc_first(el, which); c != NULL; c = cc_containing_block(c)) {
        bool x = scroll_container_content_clip_axis_is(c, false), y = scroll_container_content_clip_axis_is(c, true);

        if (!x && !y) continue;
        element_view_overflow_clip_rect_served_px(c, r, asker);
        if (x) cc_narrow(out, r, 0);
        if (y) cc_narrow(out, r, 1);
        clipped = true;
    }
    for (c = el; c != NULL; c = cc_next(c)) {
        CssPx box[4];

        if (!cc_clips(c)) continue;
        element_view_bounding_box_served_px(c, box, asker);
        if (!css_computed_clip_region(c, box, r)) continue;
        cc_narrow(out, r, 0);
        cc_narrow(out, r, 1);
        clipped = true;
    }
    return clipped;
}
