/* SVG 2's URL references. See svg_uri_reference.h. */
#include <stdlib.h>
#include <string.h>

#include <lexbor/dom/interfaces/document.h>
#include <lexbor/dom/interfaces/node.h>

#include "check.h"
#include "core/dom/attr_list.h"
#include "core/dom/document.h"
#include "core/dom/element.h"
#include "core/dom/node.h"
#include "core/encoding/encoding.h"
#include "core/svg/svg_resource_document.h"
#include "core/svg/svg_length.h"
#include "core/svg/svg_uri_reference.h"
#include "core/url/url.h"

char *svg_uri_reference_href(lxb_dom_element_t *el)
{
    char *href = svg_attr(el, "href");

    return href != NULL ? href : svg_attr(el, "xlink:href");
}

const char *svg_uri_reference_href_name(lxb_dom_element_t *el)
{
    lxb_dom_attr_t *a = dom_attr_get_ns(el, NULL, "href");
    size_t n = 0;

    if (a == NULL) a = dom_attr_get_ns(el, "http://www.w3.org/1999/xlink", "href");
    return a != NULL ? (const char *)lxb_dom_attr_qualified_name(a, &n) : NULL;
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

/* §16.1.7.1 "Generating the absolute URL" in `doc`: false where `url` does not parse, an invalid reference.
   Otherwise `*abs` is the absolute URL without its fragment (owned), `*same` whether all its parts other than the
   fragment equal the document base URL's, a same-document URL reference, and `*frag` the fragment (owned, NULL
   for none). */
static bool svg_uri_resolve(lxb_dom_document_t *doc, const char *url, size_t len, char **abs, bool *same,
                            char **frag)
{
    const char *base_url = document_base_url_of(doc);
    UrlRecord base, rec;
    bool ok;

    url_record_init(&base);
    url_record_init(&rec);
    CHECK(url_parse(&base, base_url, strlen(base_url), NULL),
          "a document's base URL does not parse; HTML §2.4.3 \"Document base URLs\" answers a URL record's "
          "serialization");
    ok = url_parse(&rec, url, len, &base);
    if (ok) {
        char *here = url_serialize(&base, /*exclude_fragment*/ true);

        *abs = url_serialize(&rec, /*exclude_fragment*/ true);
        CHECK(*abs != NULL && here != NULL, "svg: OOM serializing a URL reference");
        *same = strcmp(*abs, here) == 0;
        *frag = NULL;
        if (rec.fragment != NULL) {
            *frag = strdup(rec.fragment);
            CHECK(*frag != NULL, "svg: OOM copying a URL reference's fragment");
        }
        free(here);
    }
    url_record_free(&rec);
    url_record_free(&base);
    return ok;
}

/* The resource document `kind` asks for, and whether it asks at all: Chrome 155 requests none for a paint
   server's `href` template (svg_resource_document.h). */
static bool svg_uri_fetches(SvgUriReferenceKind kind, SvgResourceReferrer *from)
{
    DCHECK(kind == SVG_URI_USE || kind == SVG_URI_TEMPLATE || kind == SVG_URI_PROPERTY,
           "a URL reference was resolved for a kind that is not one of the three");
    *from = kind == SVG_URI_USE ? SVG_RESOURCE_FROM_USE : SVG_RESOURCE_FROM_PROPERTY;
    return kind != SVG_URI_TEMPLATE;
}

/* §16.1.7.4 "Identifying the target element" in the referenced document `doc` for the fragment `frag` (NULL for
   none): the root element without a fragment, else the first element in tree order whose ID is the fragment. */
static lxb_dom_element_t *svg_identify_target(lxb_dom_document_t *doc, const char *frag)
{
    size_t bytes_n = 0, id_n = 0;
    char *bytes, *id;
    lxb_dom_element_t *found = NULL;

    if (frag == NULL) return lxb_dom_document_element(doc);
    bytes = url_percent_decode(frag, strlen(frag), &bytes_n);
    CHECK(bytes != NULL, "svg: OOM percent-decoding a URL reference's fragment");
    id = encoding_utf8_decode_without_bom(bytes, bytes_n, &id_n);
    CHECK(id != NULL, "svg: OOM decoding a URL reference's fragment");
    /* DOM §4.9 "Interface Element": an element's ID is never the empty string, so an empty fragment matches
       nothing. */
    if (id_n > 0) found = svg_element_with_id(doc, id, id_n);
    free(id);
    free(bytes);
    return found;
}

lxb_dom_element_t *svg_uri_reference_target(lxb_dom_element_t *from, const char *url, size_t len,
                                            SvgUriReferenceKind kind)
{
    lxb_dom_document_t *doc, *referenced = NULL;
    lxb_dom_element_t *found = NULL;
    SvgResourceReferrer referrer;
    char *abs, *frag;
    bool same;

    DCHECK(from != NULL && url != NULL, "a URL reference was resolved from no element or of no URL");
    doc = lxb_dom_interface_node(from)->owner_document;
    if (!svg_uri_resolve(doc, url, len, &abs, &same, &frag)) return NULL;
    if (same) {
        referenced = doc;
    } else {
        JSContext *ctx = document_realm_of(lxb_dom_interface_node(from));

        /* §16.1.7.2: a document with no client to fetch for (a DOMParser document, or a resource document in
           §16.1.7.3's secure static mode) treats it as a network error. Until the document has loaded the
           reference is unresolved. */
        if (svg_uri_fetches(kind, &referrer) && ctx != NULL && document_associated(ctx) == doc &&
            svg_resource_document_fetch(ctx, from, abs, referrer) == SVG_RESOURCE_LOADED)
            referenced = svg_resource_document_get(ctx, abs, referrer);
    }
    if (referenced != NULL) found = svg_identify_target(referenced, frag);
    free(frag);
    free(abs);
    return found;
}

/* §16.1.7's processing time for a `use` element's `href`: "at the time the element is connected to a document,
   or at the time when the attribute is set, whichever is later". Chrome 155 requests the resource document of a
   use in a `display: none` subtree, so the request is not left to rendering. */
static void svg_use_href_process(JSContext *ctx, lxb_dom_element_t *el)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(el);
    char *href, *abs, *frag;
    bool same;

    if (n->ns != LXB_NS_SVG || !node_is_connected(n) || document_associated(ctx) != n->owner_document) return;
    {
        size_t len = 0;
        const lxb_char_t *name = lxb_dom_element_local_name(el, &len);

        if (name == NULL || len != 3 || memcmp(name, "use", 3) != 0) return;
    }
    href = svg_uri_reference_href(el);
    if (href == NULL) return;
    if (svg_uri_resolve(n->owner_document, href, strlen(href), &abs, &same, &frag)) {
        if (!same) svg_resource_document_fetch(ctx, el, abs, SVG_RESOURCE_FROM_USE);
        free(frag);
        free(abs);
    }
    free(href);
}

void svg_uri_reference_inserted(JSContext *ctx, lxb_dom_element_t *el)
{
    DCHECK(ctx != NULL && el != NULL, "an SVG element's insertion steps ran with no realm or no element");
    svg_use_href_process(ctx, el);
}

void svg_uri_reference_attr_changed(JSContext *ctx, lxb_dom_element_t *el, const char *ns, const char *local)
{
    DCHECK(ctx != NULL && el != NULL && local != NULL, "an attribute change reached SVG with no realm, element or "
                                                       "name");
    (void)ns;   /* svg_uri_reference_href reads whichever of the two attributes governs */
    if (strcmp(local, "href") != 0 && strcmp(local, "xlink:href") != 0) return;
    svg_use_href_process(ctx, el);
}
