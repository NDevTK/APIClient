/* core/paint/clip_chain.c — the CSS clips over a box. See clip_chain.h. */
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/css/css_computed_value.h"
#include "core/dom/element_view.h"
#include "core/dom/flat_tree.h"
#include "core/layout/layout_job.h"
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

bool clip_chain_ask(lxb_dom_element_t *el, struct LayoutJobDrive *d)
{
    DCHECK(el != NULL, "a clip chain was asked of no element");
    for (; el != NULL; el = cc_next(el))
        if (cc_clips(el) && !element_view_client_rects_ask(el, d)) return false;
    return true;
}

bool clip_chain_region(lxb_dom_element_t *el, CssPx out[4], const char *asker)
{
    bool clipped = false;

    DCHECK(el != NULL && out != NULL && asker != NULL, "a clip chain's region was read with an operand missing");
    for (; el != NULL; el = cc_next(el)) {
        CssPx box[4], r[4], x1, y1;

        if (!cc_clips(el)) continue;
        element_view_bounding_box_served_px(el, box, asker);
        if (!css_computed_clip_region(el, box, r)) continue;
        if (!clipped) {
            memcpy(out, r, sizeof r);
            clipped = true;
            continue;
        }
        x1 = css_px_min(css_px_add(out[0], out[2]), css_px_add(r[0], r[2]));
        y1 = css_px_min(css_px_add(out[1], out[3]), css_px_add(r[1], r[3]));
        out[0] = css_px_max(out[0], r[0]);
        out[1] = css_px_max(out[1], r[1]);
        out[2] = css_px_max(css_px_sub(x1, out[0]), css_px(0.0));
        out[3] = css_px_max(css_px_sub(y1, out[1]), css_px(0.0));
    }
    return clipped;
}
