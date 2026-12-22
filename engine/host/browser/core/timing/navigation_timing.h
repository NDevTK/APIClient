/* Navigation Timing Level 2: §3.3 The PerformanceNavigationTiming interface, §5 Creating a navigation timing entry,
   and §8's PerformanceTiming, PerformanceNavigation and the two attributes that hold them.

   Every time is one of this environment's own clock. The document's fetch ended before the environment began, so its
   moments are the time origin, 0; the document's own are core/loader/document_load_timing.h's.

   Named residual. Not covered: those moments of the document's fetch, the response's status, which reads 200, its redirects, which count none, and the
   navigation's type, which reads "navigate". Next diff builds: these carried with the response that the document
   is created from, beside its headers (qjs_init's and core/frame/navigable.c's). Absence shows as:
   `performance.getEntriesByType("navigation")[0].type` reading "navigate" after `location.reload()`. */
#ifndef ENGINE_HOST_BROWSER_CORE_TIMING_NAVIGATION_TIMING_H
#define ENGINE_HOST_BROWSER_CORE_TIMING_NAVIGATION_TIMING_H

#include <stdbool.h>
#include <stddef.h>

#include "quickjs.h"
#include "core/fetch/headers.h"

/* Declared once per agent, after core/timing/resource_timing.h. */
void navigation_timing_init(JSContext *ctx);
void navigation_timing_free(void);

/* §5, for the Document just installed in `realm`, whose URL is `url`: its navigation timing entry, in the
   performance entry buffer. `headers` and `body_len` are the response the document was
   created from; NULL and 0 for one created from none. Called once per document, before its parse. */
void navigation_timing_create(JSContext *realm, const char *url, const HeaderList *headers, size_t body_len);

/* §5 queue the navigation timing entry, HTML §13.2.7 step 11.13's, when the document of `realm` has loaded: its
   observers hear of the entry, which stays in the buffer once. */
void navigation_timing_queue(JSContext *realm);

/* §8.3's `navigation` of the Window realm `realm`, or its `timing`. Owned by the caller. */
JSValue navigation_timing_legacy(JSContext *realm, bool navigation);

#endif
