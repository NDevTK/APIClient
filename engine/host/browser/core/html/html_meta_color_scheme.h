/* HTML §4.2.5.1 "Standard metadata names"' `color-scheme`: the page's supported color-schemes a
 * `<meta name=color-scheme>` declares. See html_meta_color_scheme.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_HTML_META_COLOR_SCHEME_H
#define ENGINE_HOST_BROWSER_CORE_HTML_HTML_META_COLOR_SCHEME_H

#include <stddef.h>

#include <lexbor/dom/dom.h>

/* §4.2.5.1's "obtain a page's supported color-schemes" for the document `doc`: the content attribute of the
   first candidate meta element, in tree order, that is a valid CSS `color-scheme` value, with its length in
   `*len`; NULL for the algorithm's null. Borrowed from the element's attribute, valid until the DOM is written. */
const char *html_meta_color_scheme(const lxb_dom_node_t *doc, size_t *len);

#endif
