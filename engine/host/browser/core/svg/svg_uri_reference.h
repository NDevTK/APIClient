/* SVG 2 §16.1.7 "Processing of URL references" for the references the SVG painter resolves: a `use` element's
 * `href`, a paint server's `href` template and a `fill` or `stroke` paint server. Blink's SVGURIReference. */
#ifndef ENGINE_HOST_BROWSER_CORE_SVG_SVG_URI_REFERENCE_H
#define ENGINE_HOST_BROWSER_CORE_SVG_SVG_URI_REFERENCE_H

#include <stddef.h>

#include <lexbor/dom/interfaces/element.h>

/* The URL `el`'s `href` names: §16.1.6's `href`, or `xlink:href` without one. OWNED, or NULL for neither. */
char *svg_uri_reference_href(lxb_dom_element_t *el);

/* §16.1.7.4 "Identifying the target element" for the `len` bytes of `url`, a same-document URL reference by
   §16.1.7.1 "Generating the absolute URL" in the document `from` belongs to: the first element in tree order whose
   ID is the fragment, the root element for a URL with no fragment, or NULL where none currently matches or the URL
   does not parse. */
lxb_dom_element_t *svg_uri_reference_target(lxb_dom_element_t *from, const char *url, size_t len);

#endif /* ENGINE_HOST_BROWSER_CORE_SVG_SVG_URI_REFERENCE_H */
