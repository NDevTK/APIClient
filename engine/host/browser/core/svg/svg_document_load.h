/* A fetched SVG or XML file parsed into a Document that no navigable presents: SVG 2 §16.1.7.3 "Processing the subresource
 * document"'s resource document and SVG Integration's image document. Its scripts never run and it fetches nothing (secure
 * static mode, SVG Integration §2.2.5), since it has no browsing context. */
#ifndef ENGINE_HOST_BROWSER_CORE_SVG_SVG_DOCUMENT_LOAD_H
#define ENGINE_HOST_BROWSER_CORE_SVG_SVG_DOCUMENT_LOAD_H

#include <stddef.h>
#include <stdint.h>

#include "quickjs.h"

#include "core/fetch/headers.h"
#include "core/loader/document_load.h"
#include "core/mime/mime_type.h"

/* Creates the Document at `url` into `*doc` (owned) and opens its HTML §7.5.3 load over `bytes[0 .. n)`, decoded by HTML
   §13.2.3.2 from `headers` and `type`, an XML MIME type of essence `essence`. The load is the caller's, stepped and finished as
   core/loader/document_load.h states, over a shared parse, so a fork may stand between its steps. */
DocumentLoad *svg_document_load_open(JSContext *ctx, const char *url, const HeaderList *headers, const MimeType *type,
                                     const char *essence, const uint8_t *bytes, size_t n, JSValue *doc);

/* Ends an ended `load` and makes the style sheets of `doc`, its document. The load is freed. */
void svg_document_load_finish(JSContext *ctx, DocumentLoad *load, JSValueConst doc);

#endif
