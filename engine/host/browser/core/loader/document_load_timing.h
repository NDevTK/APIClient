/* HTML §3.1.5 "Reporting document loading status"' document load timing info: a Document's load timing info,
 * whose items are DOMHighResTimeStamp moments (default 0) written by the readiness update and by §13.2.7 "The
 * end", and whether the Document is associated with an HTML parser, which gates the readiness update's writes.
 * One record per realm, built with the realm's Document members, so each flow's writes are in its own delta. */
#ifndef ENGINE_HOST_BROWSER_CORE_LOADER_DOCUMENT_LOAD_TIMING_H
#define ENGINE_HOST_BROWSER_CORE_LOADER_DOCUMENT_LOAD_TIMING_H

#include <stdbool.h>

#include "quickjs.h"

/* The struct's items in §3.1.5's order.
   Named residual. Not covered: the navigation start time, which HTML §7.5.1 "Shared document creation
   infrastructure" sets to fetchTimingInfo's start time (the navigation's fetch controller's full timing info),
   stays 0: core/frame/navigable.c records no fetch timing for a load. Next diff builds: that timing info carried
   from the navigation's fetch into the record. Absence shows as: a Document whose navigation start time is 0
   beside DOM moments that are set. */
typedef enum {
    DOCUMENT_LOAD_TIMING_NAVIGATION_START,
    DOCUMENT_LOAD_TIMING_DOM_INTERACTIVE,
    DOCUMENT_LOAD_TIMING_DCL_EVENT_START,
    DOCUMENT_LOAD_TIMING_DCL_EVENT_END,
    DOCUMENT_LOAD_TIMING_DOM_COMPLETE,
    DOCUMENT_LOAD_TIMING_LOAD_EVENT_START,
    DOCUMENT_LOAD_TIMING_LOAD_EVENT_END,
    DOCUMENT_LOAD_TIMING_N
} DocumentLoadTimingItem;

/* Declared once per agent from document_init; released by document_agent_free's cascade. */
void document_load_timing_init(JSContext *ctx);
void document_load_timing_free(void);

/* A realm's record at its defaults, built where the realm gets its Document members. */
void document_load_timing_install(JSContext *ctx);

/* §13.2.7 step 8.1, 8.3, 11.4 and 11.8: set `item` of `realm`'s Document's load timing info to the current high
   resolution time given the Document's relevant global object, which `realm` is. */
void document_load_timing_mark(JSContext *realm, DocumentLoadTimingItem item);

/* §3.1.5's update the current document readiness, step 3, after step 2 set `stage` (0 loading, 1 interactive,
   2 complete): for a Document associated with an HTML parser, the DOM interactive or DOM complete time is set to
   now when it is still 0. */
void document_load_timing_readiness(JSContext *realm, int stage);

/* §13.2's "associated with an HTML parser": a load's HTML parser (§7.5.1's create and initialize) or §8.4.1
   step 16's script-created one was associated with `realm`'s Document. The association is never undone. */
void document_load_timing_parser_associated(JSContext *realm);

/* `item` of `realm`'s Document's load timing info, a moment relative to the time origin or the default 0. OWNED. */
JSValue document_load_timing_get(JSContext *realm, DocumentLoadTimingItem item);

#endif
