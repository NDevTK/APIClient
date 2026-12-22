/* Performance Timeline §2.1 Extensions to the Performance interface: getEntries, getEntriesByType and
   getEntriesByName, over the performance entry buffer map of core/timing/performance_observer.h. */
#ifndef ENGINE_HOST_BROWSER_CORE_TIMING_PERFORMANCE_TIMELINE_H
#define ENGINE_HOST_BROWSER_CORE_TIMING_PERFORMANCE_TIMELINE_H

#include "quickjs.h"

/* Declared once per agent, after core/timing/performance.h, whose prototype the members go on. */
void performance_timeline_init(JSContext *ctx);
void performance_timeline_free(void);

#endif
