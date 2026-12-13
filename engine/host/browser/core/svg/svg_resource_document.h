/* SVG 2 §16.1.7.2 "Fetching the document": a document's fetches of the resource documents its URL references
 * name, one per absolute URL without its fragment and referrer kind, so every reference to one sprite asks once.
 * Blink's SVGResourceDocumentCache.
 *
 * Chrome for Testing 155.0.8059.84 requests a `use` element's external document with destination "image" and
 * mode "same-origin", where §16.1.7.2 states "no-cors", and a `fill` or `stroke` property's with destination
 * "image" and mode "cors", §16.1.7.2's "anonymous" state; it requests none for a gradient's, a pattern's or a
 * `textPath`'s external `href` (paint13-hdrsrv in the lane scratchpad, served by a server that logs each
 * request's headers). A `use` element's fetch delays its document's load event, as §16.1.7's unresolved
 * references of a structurally external element do; Chrome 155 fires `load` after a sprite answered 2 s late. */
/* Named residual. Not covered: a loaded reply is never parsed, so §16.1.7.3 "Processing the subresource document"
 * has no document to identify a target in. Next diff builds: the reply parsed through core/loader/'s XML load in
 * secure static mode into an immutable Document the record holds, the lookup of the fragment in it, and the visual
 * update a finished load requests. Absence shows as the DFAIL in svg_uri_reference.c naming a loaded document. */
#ifndef ENGINE_HOST_BROWSER_CORE_SVG_SVG_RESOURCE_DOCUMENT_H
#define ENGINE_HOST_BROWSER_CORE_SVG_SVG_RESOURCE_DOCUMENT_H

#include <lexbor/dom/dom.h>

#include "quickjs.h"

/* A resource document's fetch state in its referencing document's record. NONE is a resource never asked for. */
typedef enum {
    SVG_RESOURCE_NONE = 0,
    SVG_RESOURCE_LOADING,
    SVG_RESOURCE_LOADED,
    SVG_RESOURCE_ERROR,
    SVG_RESOURCE_STATES
} SvgResourceState;

/* Declared once per agent; the per-realm record is installed through realm.h's one list. */
void svg_resource_document_init(JSContext *ctx);
void svg_resource_document_install(JSContext *ctx);
void svg_resource_document_free(JSRuntime *rt);

/* Who references a resource document, which decides its request (see above). */
typedef enum {
    SVG_RESOURCE_FROM_USE = 0,     /* a `use` element's `href` */
    SVG_RESOURCE_FROM_PROPERTY,    /* a style property or presentation attribute */
    SVG_RESOURCE_FROM_N
} SvgResourceReferrer;

/* The state of the resource document at `url` (absolute, no fragment) asked for by `from` in `ctx`'s document. */
SvgResourceState svg_resource_document_state(JSContext *ctx, const char *url, SvgResourceReferrer from);

/* §16.1.7.2 for `el`, whose node document is `ctx`'s associated Document: requests `url` (absolute, no fragment)
   for `from` unless the document's record has asked for it already, through Fetch §4.1 "Main fetch" steps 4, 6
   and 7 in the engine, then parked on the running flow, which must exist. Answers the state the record holds
   afterwards. */
SvgResourceState svg_resource_document_fetch(JSContext *ctx, lxb_dom_element_t *el, const char *url,
                                             SvgResourceReferrer from);

#endif /* ENGINE_HOST_BROWSER_CORE_SVG_SVG_RESOURCE_DOCUMENT_H */
