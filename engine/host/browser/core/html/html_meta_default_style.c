/* HTML §4.2.5.3 "Pragma directives"' `default-style`. */
#include <strings.h>

#include "check.h"
#include "core/css/style_sheet_list.h"
#include "core/dom/document.h"
#include "core/dom/node.h"
#include "core/html/html_meta_default_style.h"

void html_meta_default_style_changed(lxb_dom_element_t *el)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(el);
    const lxb_char_t *equiv, *content;
    size_t equiv_n = 0, content_n = 0;
    JSContext *realm;

    DCHECK(el != NULL, "§4.2.5.3's default-style steps ran for no element");
    if (n->local_name != LXB_TAG_META || n->ns != LXB_NS_HTML) return;
    if (node_root(n)->type != LXB_DOM_NODE_TYPE_DOCUMENT) return;
    equiv = lxb_dom_element_get_attribute(el, (const lxb_char_t *)"http-equiv", 10, &equiv_n);
    if (!equiv || equiv_n != 13 || strncasecmp((const char *)equiv, "default-style", 13) != 0) return;
    /* Step 1. */
    content = lxb_dom_element_get_attribute(el, (const lxb_char_t *)"content", 7, &content_n);
    if (!content || content_n == 0) return;
    /* Step 2: change the preferred CSS style sheet set name (CSSOM §6.2). */
    realm = document_realm_of(n);
    DCHECK(realm != NULL, "a <meta> was inserted into a document with no realm record");
    style_sheet_list_prefer(realm, n->owner_document, (const char *)content, content_n);
}
