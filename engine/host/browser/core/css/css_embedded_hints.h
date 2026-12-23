/* HTML §15.4.3 "Attributes for embedded content and images"' presentational hints: the attributes of an `img`, an image
   button, an `embed`, an `iframe`, an `object`, a `video` and a `canvas`. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_EMBEDDED_HINTS_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_EMBEDDED_HINTS_H

#include <lexbor/dom/dom.h>

#include "core/css/css_presentational_hints.h"

/* The declarations for `el`, an HTML element, none where it is no embedded content. */
void css_embedded_hints_collect(lxb_dom_element_t *el, CssHintSink sink, void *ud);

#endif
