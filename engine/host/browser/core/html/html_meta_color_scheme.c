/* HTML §4.2.5.1 "Standard metadata names"' `color-scheme`, "To obtain a page's supported color-schemes". */
#include <strings.h>

#include "check.h"
#include "core/css/css_value_parse.h"
#include "core/html/html_meta_color_scheme.h"

/* Step 1's criteria past the tree walk: a meta element whose name attribute is an ASCII case-insensitive match
   for color-scheme and which has a content attribute. The walk from the document reaches only its document
   tree, never a shadow tree. */
static const char *meta_candidate_content(lxb_dom_node_t *n, size_t *len)
{
    lxb_dom_element_t *el = lxb_dom_interface_element(n);
    const lxb_char_t *name, *content;
    size_t name_len = 0;

    if (n->local_name != LXB_TAG_META || n->ns != LXB_NS_HTML) return NULL;
    name = lxb_dom_element_get_attribute(el, (const lxb_char_t *)"name", 4, &name_len);
    if (name == NULL || name_len != 12 || strncasecmp((const char *)name, "color-scheme", 12) != 0) return NULL;
    content = lxb_dom_element_get_attribute(el, (const lxb_char_t *)"content", 7, len);
    return (const char *)content;
}

const char *html_meta_color_scheme(const lxb_dom_node_t *doc, size_t *len)
{
    lxb_dom_node_t *n;
    CssValueParse vp;
    const char *content;
    bool valid;

    DCHECK(doc != NULL && doc->type == LXB_DOM_NODE_TYPE_DOCUMENT && len != NULL,
           "the page's supported color-schemes were asked of something that is not a document");
    n = doc->first_child;
    while (n != NULL) {
        if (n->type == LXB_DOM_NODE_TYPE_ELEMENT && (content = meta_candidate_content(n, len)) != NULL) {
            /* Step 2: "If parsed is a valid CSS 'color-scheme' property value, then return parsed." */
            css_value_parse_begin(&vp);
            valid = css_value_parse(&vp, LXB_CSS_PROPERTY_COLOR_SCHEME, content, *len) != NULL;
            css_value_parse_end(&vp);
            if (valid) return content;
        }
        if (n->first_child != NULL) {
            n = n->first_child;
            continue;
        }
        while (n != NULL && n != doc && n->next == NULL) n = n->parent;
        n = (n == NULL || n == doc) ? NULL : n->next;
    }
    /* Step 3: "Return null." */
    return NULL;
}
