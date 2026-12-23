/* The presentational hints of HTML §15.3.2 "The page" but its margins (css_presentational_hints.c), of §15.3.3 "Flow
   content", §15.3.4 "Phrasing content", §15.3.11 "The hr element" and §15.5.13 "The marquee element", and `align` on any
   element no other file of this origin gives another meaning. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_FLOW_HINTS_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_FLOW_HINTS_H
#include <stdbool.h>

#include <lexbor/dom/dom.h>

#include "core/css/css_presentational_hints.h"
#include "core/html/legacy_color.h"

/* The declarations for `el`, an HTML element. A longhand may be handed over more than once: the last stands. */
void css_flow_hints_collect(const lxb_dom_element_t *el, CssHintSink sink, void *ud);

/* The colour the body element of `document` gives its page by the attribute `name`: `text` or `link`. False where it has no
   body element, or that one no such colour. */
bool css_flow_hints_page_color(const lxb_dom_node_t *document, const char *name, char out[HTML_LEGACY_COLOR_MAX]);

#endif
