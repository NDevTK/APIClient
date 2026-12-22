/* THE URLSearchParams INTERFACE — WHATWG URL §6, and the urlencoded list behind it. See url_search_params.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_URL_URL_SEARCH_PARAMS_H
#define ENGINE_HOST_BROWSER_CORE_URL_URL_SEARCH_PARAMS_H
#include <stddef.h>

#include "quickjs.h"
#include "core/url/url.h"

void usp_init(JSContext *ctx);
/* §6.2's prototype, its Web IDL §3.7.1 interface object and the §3.8 property reference for it — for ONE
   realm, declared into core/realm.h's list. ONE entry because §3.8 `define the global property references` is
   given "target" and "a realm realm" and its step 1 population is "every interface that is exposed in realm":
   no Document appears in it. §6.2 declares `[Exposed=*]`, so EVERY realm owes the name — and while the
   interface object was installed from core/platform.c's per-document column, a worker realm, which reaches no
   platform_document_install, received neither. */
void usp_install_realm(JSContext *ctx);
/* THE AGENT'S — core/platform.h's release column, which is why it takes NOTHING where it used to take a
   JSContext no line of it read. §6.2's prototypes and interface object are the REALMS' and go with their
   contexts; what this gives back is the class id, the recorded runtime and two pool indices. */
void usp_free(void);

/* §6.2 URLSearchParams class's "a URLSearchParams object has an associated URL object". A URL's
   `searchParams` is [SameObject] and every mutation of it runs those same UPDATE STEPS on that URL — so the
   two are built as a pair, and neither can
   be reached without the other. `owner` is the URL wrapper (JS_UNDEFINED for a standalone one). */
JSValue usp_new(JSContext *ctx, JSValueConst owner, const char *query, size_t query_len);
/* §6.1 URL class's `search` setter re-initialises the object's query, which §6.2 says re-initialises
   the list. */
void    usp_reset(JSContext *ctx, JSValueConst usp, const char *query, size_t query_len);
/* The two over an associated URL whose record is unknown: the list is parsed from that record's unknown query
   `query` (taken), or where `init` from the value its `search` getter answers, as §6.2's constructor parses its
   init, and every read and mutation derives from it. */
JSValue usp_new_unknown(JSContext *ctx, JSValueConst owner, JSValue query, bool init);
void    usp_reset_unknown(JSContext *ctx, JSValueConst usp, JSValue query, bool init);

/* THE LIST one holds, or NULL when the value is not a URLSearchParams. The brand test Fetch §5.2 "BodyInit
   unions" performs — URLSearchParams is an arm of `XMLHttpRequestBodyInit` — and what it serialises the body
   from. (§5.1 stood here and is "Headers class", which declares no union.) */
const UrlEncodedList *usp_list_of(JSValueConst v);
/* §5.2's application/x-www-form-urlencoded serialization of `v`'s list when that list derives from unknown
   input or holds an unknown half: the same derived unknown its stringification answers, owned. JS_UNDEFINED
   when the list is known values, whose bytes usp_list_of serializes. `v` must be a URLSearchParams. */
JSValue usp_unknown_serialization(JSContext *ctx, JSValueConst v);

#endif
