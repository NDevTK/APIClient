/* A `select` element's boxes. See list_box.h. */
#include <lexbor/html/html.h>

#include "check.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_style_declaration.h"
#include "core/css/font_metrics.h"
#include "core/html/html_form.h"
#include "core/html/html_option.h"
#include "core/html/html_select.h"
#include "core/layout/containment.h"
#include "core/layout/generated_content.h"
#include "core/layout/layout_theme.h"
#include "core/layout/list_box.h"
#include "core/layout/used_value.h"

bool list_box_is(lxb_dom_element_t *el)
{
    return html_select_is(lxb_dom_interface_node(el)) && !layout_theme_select_uses_menu_list(el);
}

bool list_box_is_drop_down(lxb_dom_element_t *el)
{
    return html_select_is(lxb_dom_interface_node(el)) && layout_theme_select_uses_menu_list(el);
}

/* ListBoxDefaultItemHeight: the primary font's Height plus the item's 1px of block-end padding. */
static CssPx lb_default_item(lxb_dom_element_t *select)
{
    return css_px_add(css_px_add(css_font_ascent_px(select), css_font_descent_px(select)), css_px(1.0));
}

/* The list item after `n` in tree order below `select` (HTMLSelectElement::RecalcListItems): an option, an optgroup
   whose options follow it, or a rule; nothing below an option is one. NULL past the last. */
static lxb_dom_node_t *lb_next_item(lxb_dom_node_t *select, lxb_dom_node_t *n)
{
    for (;;) {
        if (n == select || (!html_option_is(n) && !html_select_is(n) && n->first_child != NULL)) {
            if (n->first_child == NULL) return NULL;
            n = n->first_child;
        } else {
            while (n != select && n->next == NULL) n = n->parent;
            if (n == select) return NULL;
            n = n->next;
        }
        if (html_option_is(n) || html_optgroup_is(n) ||
            (n->ns == LXB_NS_HTML && lxb_html_tree_node_is(n, LXB_TAG_HR)))
            return n;
    }
}

/* The block size of item `n`'s box, an optgroup's being its label's; the default item's where it has none. */
static bool lb_item_ask(lxb_dom_element_t *select, lxb_dom_node_t *n, CssPx *out)
{
    lxb_dom_element_t *el = lxb_dom_interface_element(n);

    *out = lb_default_item(select);
    for (lxb_dom_node_t *a = n; a != lxb_dom_interface_node(select); a = a->parent) {
        if (!cssom_style_ask(lxb_dom_interface_element(a))) return false;
        if (css_computed_display_is(lxb_dom_interface_element(a), CSS_KEYWORD_NONE)) return true;
    }
    if (html_optgroup_is(n)) {
        if (!generated_content_box_ask(el, LXB_CSS_SELECTOR_PSEUDO_ELEMENT_BEFORE)) return false;
        el = generated_content_box(el, LXB_CSS_SELECTOR_PSEUDO_ELEMENT_BEFORE);
        if (el == NULL) return true;
    }
    if (css_computed_display_is(el, CSS_KEYWORD_CONTENTS)) return true;
    return used_value_border_edge_ask(el, true, out);
}

bool list_box_content_block_size_ask(lxb_dom_element_t *select, CssPx *out)
{
    lxb_dom_node_t *root = lxb_dom_interface_node(select), *n = root;
    CssPx most = css_px(0.0), item;
    long size;
    bool any = false;

    DCHECK(list_box_is(select) && out != NULL, "a list box's block size was asked of something else, or for nowhere");
    while (!containment_size(select) && (n = lb_next_item(root, n)) != NULL) {
        if (!lb_item_ask(select, n, &item)) return false;
        most = any ? css_px_max(most, item) : item;
        any = true;
    }
    if (!any) most = lb_default_item(select);
    size = html_form_select_display_size(select);
    DCHECKF(size >= 1, "HTML §4.10.7's display size is %ld", size);
    *out = css_px_scale(most, (double)size);
    return true;
}

bool list_box_option_shows_label(lxb_dom_element_t *el)
{
    size_t len = 0;

    if (!html_option_is(lxb_dom_interface_node(el))) return false;
    lxb_dom_element_get_attribute(el, (const lxb_char_t *)"label", 5, &len);
    return len != 0;
}

const lxb_char_t *list_box_option_label(lxb_dom_element_t *el, size_t *len)
{
    DCHECK(list_box_option_shows_label(el), "an option's label text was asked of one that shows its children");
    return lxb_dom_element_get_attribute(el, (const lxb_char_t *)"label", 5, len);
}
