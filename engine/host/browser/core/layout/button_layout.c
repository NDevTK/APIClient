/* HTML §15.5.3 "Button layout". See button_layout.h. */
#include <stdbool.h>

#include <lexbor/dom/dom.h>
#include <lexbor/html/html.h>

#include "check.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_length.h"
#include "core/css/css_logical.h"
#include "core/layout/block_flow.h"
#include "core/layout/box_subject.h"
#include "core/layout/button_label.h"
#include "core/layout/button_layout.h"
#include "core/layout/layout_unit.h"
#include "core/layout/used_value.h"

bool button_layout_used(lxb_dom_element_t *el)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(el);

    DCHECK(el != NULL, "HTML §15.5.3's button layout was asked about no element");
    if (n->ns != LXB_NS_HTML) return false;
    return lxb_html_tree_node_is(n, LXB_TAG_BUTTON) || button_label_generated(el);
}

bool button_layout_flow_root(lxb_dom_element_t *el)
{
    return button_layout_used(el) && block_flow_display_is_block_container(css_computed_display(el));
}

bool button_layout_content_offset_ask(lxb_dom_element_t *el, bool vertical, CssPx *out)
{
    CssPx content, laid_out, slack;
    char nbuf[160];

    DCHECK(out != NULL, "a button's content offset was asked for with nowhere to put it");
    if (!button_layout_flow_root(el) || vertical != css_logical_axis_is_vertical(el, CSS_LOGICAL_AXIS_BLOCK)) {
        *out = css_px(0.0);
        return true;
    }
    /* The box's own writing mode governs: the offset is a rule about its contents (css-writing-modes-4 §7.4). */
    if (!vertical) {
        DFAILF("%s: a button in a vertical writing mode centres its content on its horizontal block axis "
               "(Chrome 155). BUILD §10.6.3's block-size walk over a vertical block axis, which this offset reads",
               box_subject(el, nbuf, sizeof nbuf));
        *out = css_px(0.0);
        return true;
    }
    if (!used_value_content_ask(el, true, &content) || !block_flow_laid_out_height_ask(el, &laid_out)) return false;
    slack = css_px_max(css_px_sub(content, laid_out), css_px(0.0));
    *out = layout_unit_truncate(css_px_scale(slack, 0.5));
    return true;
}
