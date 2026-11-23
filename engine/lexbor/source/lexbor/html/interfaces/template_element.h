/*
 * Copyright (C) 2018 Alexander Borisov
 *
 * Author: Alexander Borisov <borisov@lexbor.com>
 */

#ifndef LEXBOR_HTML_TEMPLATE_ELEMENT_H
#define LEXBOR_HTML_TEMPLATE_ELEMENT_H

#ifdef __cplusplus
extern "C" {
#endif

#include "lexbor/dom/interfaces/document_fragment.h"

#include "lexbor/html/interface.h"
#include "lexbor/html/interfaces/element.h"


struct lxb_html_template_element {
    lxb_html_element_t          element;

    lxb_dom_document_fragment_t *content;

    /* HTML 13.2.6.4.4's "set template's template contents to shadow": the shadow root the parser attached at
       this template's start tag, or NULL. Such a template is never inserted; `content` stays the fragment it
       was created with and is freed with it, and the shadow root is its host's. */
    lxb_dom_node_t              *declarative_shadow;
};

/* The template's template contents: the declarative shadow root when the parser set one, else `content`. */
lxb_inline lxb_dom_node_t *
lxb_html_template_element_contents(lxb_html_template_element_t *template_element)
{
    if (template_element->declarative_shadow != NULL) {
        return template_element->declarative_shadow;
    }

    return lxb_dom_interface_node(template_element->content);
}


LXB_API lxb_html_template_element_t *
lxb_html_template_element_interface_create(lxb_html_document_t *document);

LXB_API lxb_html_template_element_t *
lxb_html_template_element_interface_destroy(lxb_html_template_element_t *template_element);


#ifdef __cplusplus
} /* extern "C" */
#endif

#endif /* LEXBOR_HTML_TEMPLATE_ELEMENT_H */
