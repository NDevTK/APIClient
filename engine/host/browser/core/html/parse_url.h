/* HTML §2.4.2 "Parsing URLs": encoding-parse a URL relative to a document, which every URL an element's attribute or
   a member of a page's Window states goes through. A special URL's query is percent-encoded in the document's output
   encoding, where Fetch, the URL interface and the History members parse as UTF-8 (§2.4.2's parse a URL, and what
   Chrome 159.0.8154.112 does for `history.pushState` and `location.search`). */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_PARSE_URL_H
#define ENGINE_HOST_BROWSER_CORE_HTML_PARSE_URL_H

#include <stdbool.h>
#include <stddef.h>

#include <lexbor/dom/dom.h>

#include "quickjs.h"
#include "core/url/url.h"

/* Against the document base URL and the encoding of `ctx`'s Document, into `out` (url_record_free either way). False
   is the standard's failure. */
bool html_encoding_parse_url(JSContext *ctx, const char *url, size_t len, UrlRecord *out);
/* …relative to `doc`, an element's node document, which need not be the running realm's. */
bool html_encoding_parse_url_of(const lxb_dom_document_t *doc, const char *url, size_t len, UrlRecord *out);
/* …and serialized: malloc'd, or NULL for a failure. */
char *html_encoding_parse_and_serialize_url(JSContext *ctx, const char *url, size_t len);
char *html_encoding_parse_and_serialize_url_of(const lxb_dom_document_t *doc, const char *url, size_t len);
/* …of unknown input, serialized: the value url_parse_unknown composes, its example the parse of the input's. Owned. */
JSValue html_encoding_parse_unknown_url(JSContext *ctx, JSValueConst input);
JSValue html_encoding_parse_unknown_url_of(JSContext *ctx, const lxb_dom_document_t *doc, JSValueConst input);

#endif
