/* SVG 2's URL references. See svg_uri_reference.h. */
#include <stdlib.h>
#include <string.h>

#include <lexbor/dom/interfaces/document.h>
#include <lexbor/dom/interfaces/node.h>

#include "check.h"
#include "core/dom/element.h"
#include "core/svg/svg_length.h"
#include "core/svg/svg_uri_reference.h"

char *svg_uri_reference_href(lxb_dom_element_t *el)
{
    char *href = svg_attr(el, "href");

    return href != NULL ? href : svg_attr(el, "xlink:href");
}

/* Named residual. Not covered: a reference into another document (§16.1.7.2 "Fetching the document"). Next diff
   builds: the resource document fetch through core/loader/ and the lookup in it. Absence shows as: an SVG sprite
   icon (`<use href="sprite.svg#icon">`) or an external gradient rendering nothing or its fallback. */
lxb_dom_element_t *svg_uri_reference_target(lxb_dom_element_t *from, const char *url, size_t len)
{
    lxb_dom_node_t *n;

    DCHECK(from != NULL && url != NULL, "a URL reference was resolved from no element or of no URL");
    if (len == 0 || url[0] != '#') {
        DFAILF("an SVG URL reference names `%.*s` in another document; SVG 2 §16.1.7.2's external references are "
               "not fetched. BUILD the resource document fetch and the lookup in it", (int)len, url);
        return NULL;
    }
    n = lxb_dom_interface_node(lxb_dom_document_element(lxb_dom_interface_node(from)->owner_document));
    while (n != NULL) {
        if (n->type == LXB_DOM_NODE_TYPE_ELEMENT) {
            size_t idlen = 0;
            const lxb_char_t *id = element_id_bytes(lxb_dom_interface_element(n), &idlen);

            if (id != NULL && idlen == len - 1 && memcmp(id, url + 1, len - 1) == 0)
                return lxb_dom_interface_element(n);
        }
        if (n->first_child != NULL) {
            n = n->first_child;
            continue;
        }
        while (n != NULL && n->next == NULL) n = n->parent;
        if (n != NULL) n = n->next;
    }
    return NULL;
}
