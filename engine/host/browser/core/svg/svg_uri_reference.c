/* SVG 2's URL references. See svg_uri_reference.h. */
#include <stdlib.h>
#include <string.h>

#include <lexbor/dom/interfaces/document.h>
#include <lexbor/dom/interfaces/node.h>

#include "check.h"
#include "core/dom/document.h"
#include "core/dom/element.h"
#include "core/encoding/encoding.h"
#include "core/svg/svg_length.h"
#include "core/svg/svg_uri_reference.h"
#include "core/url/url.h"

char *svg_uri_reference_href(lxb_dom_element_t *el)
{
    char *href = svg_attr(el, "href");

    return href != NULL ? href : svg_attr(el, "xlink:href");
}

/* §16.1.7.4's first element in tree order of `doc` whose ID is the `n` bytes of `id`. */
static lxb_dom_element_t *svg_element_with_id(lxb_dom_document_t *doc, const char *id, size_t n)
{
    lxb_dom_node_t *node = lxb_dom_interface_node(lxb_dom_document_element(doc));

    while (node != NULL) {
        if (node->type == LXB_DOM_NODE_TYPE_ELEMENT) {
            size_t idlen = 0;
            const lxb_char_t *have = element_id_bytes(lxb_dom_interface_element(node), &idlen);

            if (have != NULL && idlen == n && memcmp(have, id, n) == 0) return lxb_dom_interface_element(node);
        }
        if (node->first_child != NULL) {
            node = node->first_child;
            continue;
        }
        while (node != NULL && node->next == NULL) node = node->parent;
        if (node != NULL) node = node->next;
    }
    return NULL;
}

/* §16.1.7.1 "Generating the absolute URL": the URL parsed against the document base URL, and a same-document
   URL reference when all its parts other than the fragment equal that base URL's. §16.1.7.4 "Identifying the
   target element" then reads the fragment percent-decoded and UTF-8 decoded without BOM, as HTML §7.4.6.4
   "Scrolling to a fragment" decodes one to find a potential indicated element; a URL with no fragment targets the
   root element.
   Named residual. Not covered: a reference into another document (§16.1.7.2 "Fetching the document"). Next diff
   builds: the resource document fetch through core/loader/ and the lookup in it. Absence shows as: an SVG sprite
   icon (`<use href="sprite.svg#icon">`) or an external gradient rendering nothing or its fallback. */
lxb_dom_element_t *svg_uri_reference_target(lxb_dom_element_t *from, const char *url, size_t len)
{
    lxb_dom_document_t *doc;
    lxb_dom_element_t *found = NULL;
    const char *base_url;
    UrlRecord base, rec;

    DCHECK(from != NULL && url != NULL, "a URL reference was resolved from no element or of no URL");
    doc = lxb_dom_interface_node(from)->owner_document;
    base_url = document_base_url_of(doc);
    url_record_init(&base);
    url_record_init(&rec);
    CHECK(url_parse(&base, base_url, strlen(base_url), NULL),
          "a document's base URL does not parse; HTML §2.4.3 \"Document base URLs\" answers a URL record's "
          "serialization");
    if (url_parse(&rec, url, len, &base)) {
        char *abs = url_serialize(&rec, /*exclude_fragment*/ true), *here = url_serialize(&base, true);

        CHECK(abs != NULL && here != NULL, "svg: OOM serializing a URL reference");
        if (strcmp(abs, here) != 0) {
            DFAILF("an SVG URL reference names `%s` in another document; SVG 2 §16.1.7.2's external references are "
                   "not fetched. BUILD the resource document fetch and the lookup in it", abs);
        } else if (rec.fragment == NULL) {
            found = lxb_dom_document_element(doc);
        } else {
            size_t bytes_n = 0, id_n = 0;
            char *bytes = url_percent_decode(rec.fragment, strlen(rec.fragment), &bytes_n);
            char *id;

            CHECK(bytes != NULL, "svg: OOM percent-decoding a URL reference's fragment");
            id = encoding_utf8_decode_without_bom(bytes, bytes_n, &id_n);
            CHECK(id != NULL, "svg: OOM decoding a URL reference's fragment");
            /* DOM §4.9 "Interface Element": an element's ID is never the empty string, so an empty fragment matches
               nothing. */
            if (id_n > 0) found = svg_element_with_id(doc, id, id_n);
            free(id);
            free(bytes);
        }
        free(here);
        free(abs);
    }
    url_record_free(&rec);
    url_record_free(&base);
    return found;
}
