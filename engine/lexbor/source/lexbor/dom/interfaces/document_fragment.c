/*
 * Copyright (C) 2018-2021 Alexander Borisov
 *
 * Author: Alexander Borisov <borisov@lexbor.com>
 */

#include "lexbor/dom/capture.h"
#include "lexbor/dom/interfaces/document_fragment.h"
#include "lexbor/dom/interfaces/document.h"


lxb_dom_document_fragment_t *
lxb_dom_document_fragment_interface_create(lxb_dom_document_t *document)
{
    lxb_dom_document_fragment_t *element;

    element = lexbor_mraw_calloc(document->mraw,
                                 sizeof(lxb_dom_document_fragment_t));
    if (element == NULL) {
        return NULL;
    }

    lxb_dom_node_t *node = lxb_dom_interface_node(element);

    node->owner_document = lxb_dom_document_owner(document);
    node->generation = lxb_dom_capture_generation();
    node->type = LXB_DOM_NODE_TYPE_DOCUMENT_FRAGMENT;

    return element;
}

/* DOM §4.4 Interface Node, "clone a single node": a DocumentFragment's copy is
 * a node that implements the same interfaces, with no additional requirement,
 * so its host is null whatever the original's is. */
lxb_dom_document_fragment_t *
lxb_dom_document_fragment_interface_clone(lxb_dom_document_t *document,
                                          const lxb_dom_document_fragment_t *fragment)
{
    lxb_dom_document_fragment_t *new;

    new = lxb_dom_document_fragment_interface_create(document);
    if (new == NULL) {
        return NULL;
    }

    if (lxb_dom_node_interface_copy(&new->node, &fragment->node, false)
        != LXB_STATUS_OK)
    {
        return lxb_dom_document_fragment_interface_destroy(new);
    }

    return new;
}

lxb_dom_document_fragment_t *
lxb_dom_document_fragment_interface_destroy(lxb_dom_document_fragment_t *document_fragment)
{
    (void) lxb_dom_node_interface_destroy(lxb_dom_interface_node(document_fragment));

    return NULL;
}
