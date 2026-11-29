/* css-position-3 §3.5.3's static-position rectangle and §3.5.1's edge. See static_position.h. */
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_style_declaration.h"
#include "core/layout/block_flow.h"
#include "core/layout/box_subject.h"
#include "core/layout/flex_item.h"
#include "core/layout/flex_position.h"
#include "core/layout/grid_item_alignment.h"
#include "core/layout/scrolling_area.h"
#include "core/layout/static_position.h"
#include "core/layout/used_value.h"

StaticPositionEdge static_position_edge(lxb_dom_element_t *el, bool vertical)
{
    lxb_dom_node_t *n;
    lxb_dom_element_t *spcb;
    double share;
    char nbuf[160];

    DCHECK(el != NULL, "css-position-3 §3.5.3's static position was asked for with no element");
    n = lxb_dom_interface_node(el);
    /* The root's static-position containing block is the initial containing block, whose `direction` is the
       principal writing mode's (css-writing-modes-4 §8.1 "Propagation to the Initial Containing Block"). */
    if (n->parent != NULL && n->parent->type == LXB_DOM_NODE_TYPE_DOCUMENT) {
        spcb = scrolling_area_principal_writing_mode_element(n->parent);
        return !vertical && css_computed_keyword_is(spcb, "direction", CSS_KEYWORD_RTL) ? STATIC_POSITION_AFTER
                                                                                        : STATIC_POSITION_BEFORE;
    }
    spcb = block_flow_static_position_containing_block(el);
    /* That entry's DFAIL (an element outside a rendered tree) answers no container on its release arm. */
    if (spcb == NULL) return STATIC_POSITION_BEFORE;
    if (!block_flow_is_flex_or_grid_container(spcb))
        return !vertical && css_computed_keyword_is(spcb, "direction", CSS_KEYWORD_RTL) ? STATIC_POSITION_AFTER
                                                                                        : STATIC_POSITION_BEFORE;
    share = flex_item_display_is_flex_container(css_computed_display(spcb))
                ? flex_position_static_share(spcb, el, vertical)
                : grid_item_static_share(spcb, el, vertical);
    if (share == 0.0) return STATIC_POSITION_BEFORE;
    if (share == 1.0) return STATIC_POSITION_AFTER;
    DCHECKF(share == 0.5, "%s: a sole item's alignment share is %g, and css-align-3 §4.1's positions are its start, "
            "centre and end", box_subject(el, nbuf, sizeof nbuf), share);
    return STATIC_POSITION_CENTER;
}

/* Whether both of `el`'s grid-placement properties on the axis are `auto`, their initial value, so css-grid-1
   §9.1's grid area is the augmented grid's outer edges, the padding edges. */
static bool sp_grid_placement_auto(lxb_dom_element_t *el, bool vertical)
{
    const char *const names[2] = { vertical ? "grid-row-start" : "grid-column-start",
                                   vertical ? "grid-row-end" : "grid-column-end" };
    bool all = true;
    size_t i;

    for (i = 0; i < 2; i++) {
        char *v = cssom_cascaded_value(el, names[i]);

        if (v != NULL && strcmp(v, "auto") != 0 && strcmp(v, "initial") != 0 && strcmp(v, "unset") != 0)
            all = false;
        free(v);
    }
    return all;
}

bool static_position_rect_ask(lxb_dom_element_t *el, lxb_dom_element_t *spcb, bool vertical, CssPx *lo,
                              CssPx *extent)
{
    lxb_dom_element_t *cb = NULL;
    CssPx padding;
    char nbuf[160], cbuf[160];

    DCHECKF(el != NULL && spcb != NULL && block_flow_is_flex_or_grid_container(spcb) &&
                block_flow_static_position_containing_block(el) == spcb,
            "%s: css-position-3 §3.5.3's rectangle was asked against %s, which is not its flex or grid "
            "static-position containing block",
            el != NULL ? box_subject(el, nbuf, sizeof nbuf) : "(no element)",
            spcb != NULL ? box_subject(spcb, cbuf, sizeof cbuf) : "(no element)");
    /* css-position-3 §3.5.3's Grid Layout: "if that grid container also establishes the box's actual
       containing block, then the grid area specified by the grid-placement properties establishes its
       static-position rectangle instead". */
    if (!flex_item_display_is_flex_container(css_computed_display(spcb)) &&
        used_value_abs_containing_block(el, &cb) == USED_VALUE_ABS_CB_PADDING_EDGE && cb == spcb) {
        if (!sp_grid_placement_auto(el, vertical))
            DFAILF("%s is placed by its grid-placement properties in %s, its containing block, whose grid area "
                   "is then its static-position rectangle. BUILD css-grid-1 §9.1 \"With a Grid Container as "
                   "Containing Block\"'s grid area for an absolutely positioned child",
                   box_subject(el, nbuf, sizeof nbuf), box_subject(spcb, cbuf, sizeof cbuf));
        /* The padding edge is the content edge less the leading padding. */
        if (!used_value_px_ask(spcb, vertical ? "padding-top" : "padding-left", &padding) ||
            !used_value_padding_edge_ask(spcb, vertical, extent))
            return false;
        *lo = css_px_sub(used_value_leading_edge_px(spcb, vertical), padding);
        return true;
    }
    /* css-flexbox-1 §4.1: the cross-axis edges "are the content edges of the flex container", and the main-axis
       ones the sole item's margin edges, which static_position_edge's alignment places within those same
       content edges; css-grid-1 §9.2's area's "edges coincide with the content edges of the grid container". */
    if (!used_value_content_ask(spcb, vertical, extent)) return false;
    *lo = used_value_leading_edge_px(spcb, vertical);
    return true;
}
