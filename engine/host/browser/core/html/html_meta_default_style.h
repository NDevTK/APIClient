/* HTML §4.2.5.3 "Pragma directives"' `default-style`. See html_meta_default_style.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_HTML_META_DEFAULT_STYLE_H
#define ENGINE_HOST_BROWSER_CORE_HTML_HTML_META_DEFAULT_STYLE_H

#include <lexbor/dom/dom.h>

/* Runs the state's steps for an element that has been inserted, or whose `content` or `http-equiv` changed: a `<meta>`
   of the state in a document tree names its document's preferred style sheet set, and any other element does
   nothing. */
void html_meta_default_style_changed(lxb_dom_element_t *el);

#endif
