/* See element_language.h. */
#include <lexbor/dom/interfaces/attr.h>
#include <lexbor/dom/interfaces/document.h>
#include <lexbor/dom/interfaces/shadow_root.h>
#include <lexbor/ns/const.h>

#include "check.h"
#include "core/dom/element_language.h"
#include "core/dom/pseudo_element.h"

/* The value of `el`'s attribute `lang` in namespace `ns`, or NULL. `lang` is the document's attribute data for
   the local name, NULL when no attribute of the document has that name. */
static const char *el_lang_attr(const lxb_dom_element_t *el, const lxb_dom_attr_data_t *lang, uintptr_t ns,
                                size_t *len)
{
    const lxb_dom_attr_t *a;

    if (lang == NULL) return NULL;
    for (a = el->first_attr; a != NULL; a = a->next)
        if (a->node.local_name == lang->attr_id && a->node.ns == ns)
            return (const char *)lxb_dom_attr_value((lxb_dom_attr_t *)a, len);
    return NULL;
}

const char *element_language(lxb_dom_element_t *el, size_t *len)
{
    const lxb_dom_attr_data_t *lang;
    lxb_dom_node_t *node;

    DCHECK(el != NULL && len != NULL, "the language of a node was asked for no element or with nowhere to put it");
    *len = 0;
    /* A pseudo-element's generated text is its originating element's content (css-pseudo-4 §4 "Tree-Abiding
       Pseudo-elements"), so it is in that element's language. */
    if (pseudo_element_from(el) != NULL) el = pseudo_element_from(el)->originating;
    lang = lxb_dom_attr_data_by_local_name(el->node.owner_document->attrs, (const lxb_char_t *)"lang", 4);
    for (node = &el->node; node != NULL;) {
        const lxb_dom_element_t *e = lxb_dom_interface_element(node);
        const char *v;

        DCHECK(node->type == LXB_DOM_NODE_TYPE_ELEMENT, "the language walk reached a node that is not an element");
        v = el_lang_attr(e, lang, LXB_NS_XML, len);
        if (v == NULL && (node->ns == LXB_NS_HTML || node->ns == LXB_NS_SVG))
            v = el_lang_attr(e, lang, LXB_NS__UNDEF, len);
        if (v != NULL) return v;
        node = node->parent;
        if (node != NULL && node->type == LXB_DOM_NODE_TYPE_SHADOW_ROOT)
            node = &lxb_dom_interface_shadow_root(node)->host->node;
        else if (node != NULL && node->type != LXB_DOM_NODE_TYPE_ELEMENT)
            node = NULL;
    }
    *len = 0;
    return NULL;
}
