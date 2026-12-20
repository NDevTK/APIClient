/* css-flexbox-1 §4 "Flex Items"' table wrapper box as an item. See item_edges.h. */
#include <stdbool.h>

#include <lexbor/dom/dom.h>

#include "check.h"
#include "core/css/css_computed_value.h"
#include "core/layout/block_flow.h"
#include "core/layout/item_edges.h"
#include "core/layout/table_wrapper.h"
#include "core/layout/used_value.h"

CssPx item_edges_wrapper_extent(lxb_dom_element_t *el, bool vertical)
{
    CssPx above, below;

    DCHECK(el != NULL, "an item's wrapper extent was asked with no element");
    if (!vertical || !table_wrapper_generates(css_computed_display(el))) return css_px(0.0);
    block_flow_table_caption_extents(el, &above, &below);
    return css_px_add(above, below);
}

bool item_edges_wrapper_extent_ask(lxb_dom_element_t *el)
{
    CssPx above, below;

    DCHECK(el != NULL, "an item's wrapper extent was asked with no element");
    if (!table_wrapper_generates(css_computed_display(el))) return true;
    return block_flow_table_caption_extents_ask(el, &above, &below);
}

bool item_edges_ask(lxb_dom_element_t *el)
{
    static const char *const MARGINS[] = { "margin-top", "margin-right", "margin-bottom", "margin-left" };
    CssPx m;
    unsigned i;

    if (!item_edges_wrapper_extent_ask(el)) return false;
    for (i = 0; i < 4; i++)
        if (!css_computed_length_is(el, MARGINS[i], CSS_KEYWORD_AUTO) && !used_value_px_ask(el, MARGINS[i], &m))
            return false;
    return used_value_surround_ask(el, false) && used_value_surround_ask(el, true);
}

/* `used_value_border_widths_px` writes CSS 2.1 §8.5.1's top/right/bottom/left order, so the vertical pair is
   entries 0 and 2, the horizontal 1 and 3. */
CssPx item_edges_border_padding(lxb_dom_element_t *el, bool vertical)
{
    CssPx b[4], own;

    used_value_border_widths_px(el, b);
    if (vertical)
        own = css_px_add(css_px_add(b[0], b[2]),
                         css_px_add(used_value_px(el, "padding-top"), used_value_px(el, "padding-bottom")));
    else
        own = css_px_add(css_px_add(b[1], b[3]),
                         css_px_add(used_value_px(el, "padding-left"), used_value_px(el, "padding-right")));
    return css_px_add(own, item_edges_wrapper_extent(el, vertical));
}

CssPx item_edges_border_box(lxb_dom_element_t *el, bool vertical)
{
    return css_px_add(used_value_border_edge_px(el, vertical), item_edges_wrapper_extent(el, vertical));
}
