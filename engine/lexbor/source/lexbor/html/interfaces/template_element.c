/*
 * Copyright (C) 2018 Alexander Borisov
 *
 * Author: Alexander Borisov <borisov@lexbor.com>
 */

#include "lexbor/html/interfaces/template_element.h"
#include "lexbor/html/interfaces/document.h"


static lxb_html_template_contents_owner_f lxb_html_template_contents_owner;

void
lxb_html_template_contents_owner_set(lxb_html_template_contents_owner_f owner)
{
    lxb_html_template_contents_owner = owner;
}

lxb_html_template_contents_owner_f
lxb_html_template_contents_owner_get(void)
{
    return lxb_html_template_contents_owner;
}

lxb_html_template_element_t *
lxb_html_template_element_interface_create(lxb_html_document_t *document)
{
    lxb_html_template_element_t *element;

    element = lexbor_mraw_calloc(document->dom_document.mraw,
                                 sizeof(lxb_html_template_element_t));
    if (element == NULL) {
        return NULL;
    }

    lxb_dom_node_t *node = lxb_dom_interface_node(element);

    node->owner_document = lxb_html_document_original_ref(document);
    node->type = LXB_DOM_NODE_TYPE_ELEMENT;

    /* §4.12.3's establish the template contents: "Let document be the template element's node document's
       appropriate template contents owner document. Create a DocumentFragment object whose node document is
       document and host is the template element." */
    element->content = lxb_dom_document_fragment_interface_create(
        lxb_html_template_contents_owner(node->owner_document));
    if (element->content == NULL) {
        return lxb_html_template_element_interface_destroy(element);
    }

    element->content->node.ns = LXB_NS_HTML;
    element->content->host = lxb_dom_interface_element(element);

    return element;
}

lxb_html_template_element_t *
lxb_html_template_element_interface_destroy(lxb_html_template_element_t *template_element)
{
    (void) lxb_dom_document_fragment_interface_destroy(template_element->content);
    (void) lxb_dom_node_interface_destroy(lxb_dom_interface_node(template_element));

    return NULL;
}
