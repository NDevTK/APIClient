/* The `load` event an `svg` element is sent. See svg_load_event.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_SVG_SVG_LOAD_EVENT_H
#define ENGINE_HOST_BROWSER_CORE_SVG_SVG_LOAD_EVENT_H

#include <stdbool.h>

#include <lexbor/dom/dom.h>

#include "quickjs.h"

/* Whether `n` is an `svg` element that Chrome treats as outermost: an SVG `svg` whose parent is not an SVG
   element, or is a `foreignObject`. */
bool svg_load_is_outermost_svg(const lxb_dom_node_t *n);

/* SVG 2 §15.2 "Supported events"' `load` on `svg` elements, "only dispatched when all resources in the document
   have been completely loaded": queues `load` at every outermost `svg` element of `doc`'s shadow-including tree,
   in tree order. The caller is the load task of HTML §13.2.7 "The end", before it fires `load` at the window. */
void svg_load_document_loaded(JSContext *ctx, lxb_dom_node_t *doc);

#endif
