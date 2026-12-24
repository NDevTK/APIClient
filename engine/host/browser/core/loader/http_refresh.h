/* HTML §4.2.5.3 "Pragma directives", Refresh state: the shared declarative refresh steps, which a `<meta http-equiv=refresh>`
 * and a response's `Refresh` header (§7.5.1 "Shared document creation infrastructure") both run, and the navigation they
 * schedule. The refresh is the document's, held per flow, and its wait is a timer of §8.7's source from the moment the document
 * is completely loaded. A `javascript:` URL is refused, so a refresh is no place where one runs.
 *
 * Chrome 159.0.8154.112 differs from the standard in what a page observes, and is followed. The shortest delay is the one
 * kept, and of two alike the later, where the standard keeps the first refresh stated. A time that starts with a full stop
 * needs a digit, and only the first of its numbers counts. A quoted URL ends at the last quote. A refresh to the document's
 * own URL is a reload, and another replaces the entry only at a delay of 1 second or less. window.stop() and the start of a
 * cross-document navigation cancel it; removing or changing the `<meta>`, and document.open(), do not. */
#ifndef ENGINE_HOST_BROWSER_CORE_LOADER_HTTP_REFRESH_H
#define ENGINE_HOST_BROWSER_CORE_LOADER_HTTP_REFRESH_H

#include <lexbor/dom/dom.h>

#include "quickjs.h"
#include "core/fetch/headers.h"

/* The state's steps for an element that has been inserted, or whose `content` or `http-equiv` changed: a `<meta>` of the state
   in the tree of a realm's active document. Any other element does nothing. */
void http_refresh_meta_changed(lxb_dom_element_t *el);
/* The steps for the response the realm's document was created from; `headers` is NULL where there was none. */
void http_refresh_response(JSContext *ctx, const HeaderList *headers);
/* The realm's document has completely loaded (§7.5.8): the wait of the refresh it holds begins. */
void http_refresh_document_loaded(JSContext *ctx);
/* Drops the refresh the realm's document holds, if any. */
void http_refresh_cancel(JSContext *ctx);

/* Per agent and per document, from core/dom/document.c. */
void http_refresh_init(JSContext *ctx);
void http_refresh_install_document(JSContext *ctx);
void http_refresh_free(void);

#endif
