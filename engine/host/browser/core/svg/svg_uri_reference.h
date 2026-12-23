/* SVG 2 §16.1.7 "Processing of URL references" for the references the SVG painter resolves: a `use` element's
 * `href`, a paint server's `href` template and a `fill` or `stroke` paint server. Blink's SVGURIReference. */
#ifndef ENGINE_HOST_BROWSER_CORE_SVG_SVG_URI_REFERENCE_H
#define ENGINE_HOST_BROWSER_CORE_SVG_SVG_URI_REFERENCE_H

#include <stddef.h>

#include <lexbor/dom/interfaces/element.h>

#include "quickjs.h"

/* The URL `el`'s `href` names: §16.1.6's `href`, or `xlink:href` without one. OWNED, or NULL for neither. */
char *svg_uri_reference_href(lxb_dom_element_t *el);
/* The qualified name of the attribute that URL is read from, borrowed from it, or NULL. */
const char *svg_uri_reference_href_name(lxb_dom_element_t *el);

/* Which reference a URL is, which decides whether a reference into another document is fetched. */
typedef enum {
    SVG_URI_USE = 0,     /* a `use` element's `href` */
    SVG_URI_TEMPLATE,    /* a paint server's `href` template, which Chrome 155 resolves in its document only */
    SVG_URI_PROPERTY,    /* a `fill` or `stroke` <url> */
} SvgUriReferenceKind;

/* §16.1.7.4 "Identifying the target element" for the `len` bytes of `url`, by §16.1.7.1 "Generating the absolute
   URL" in the document `from` belongs to: for a same-document URL reference, the first element in tree order whose
   ID is the fragment, or the root element for a URL with no fragment; NULL where none currently matches or the URL
   does not parse. Another document's reference of a fetching kind is §16.1.7.2's request
   (core/svg/svg_resource_document.h) when its document has not made it, and is identified in §16.1.7.3's parsed
   document once it has loaded; any other reference into another document is NULL. */
lxb_dom_element_t *svg_uri_reference_target(lxb_dom_element_t *from, const char *url, size_t len,
                                            SvgUriReferenceKind kind);

/* The `use` element's §16.1.7 processing times, from DOM's insertion steps and attribute change steps of `el`,
   whose realm is `ctx`. */
void svg_uri_reference_inserted(JSContext *ctx, lxb_dom_element_t *el);
void svg_uri_reference_attr_changed(JSContext *ctx, lxb_dom_element_t *el, const char *ns, const char *local);

#endif /* ENGINE_HOST_BROWSER_CORE_SVG_SVG_URI_REFERENCE_H */
