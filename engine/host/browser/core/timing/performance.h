/* High Resolution Time §7 The Performance interface and §8.1 the `performance` attribute. §4's clock operations
   are core/timing/hr_time.c's, which many components read without a Performance object.

   There is one Performance per realm. A member answers from the environment of its receiver, not from the realm
   of the function, so each object carries its realm (see performance.c).

   User Timing's members are core/timing/user_timing.c's, installed on the prototype below. A partial interface
   of another standard belongs to that standard's component. */

/* Named residual. Not covered: Event Timing's `eventCounts` and `interactionCount`, `measureUserAgentSpecificMemory`,
   and Chromium's `memory`. Next diff builds: the counts, from the dispatch of the person's events. Absence shows as:
   `performance.eventCounts` is undefined, where Chrome 159 has a map. */
#ifndef ENGINE_HOST_BROWSER_CORE_TIMING_PERFORMANCE_H
#define ENGINE_HOST_BROWSER_CORE_TIMING_PERFORMANCE_H

#include <stdbool.h>

#include "quickjs.h"

/* Declared once per agent: the class, the per-realm slot and the two operations. */
void performance_init(JSContext *ctx);
void performance_free(void);

/* Web IDL §3.7 Interfaces' implementation check, which both operations state at their declaration. */
bool performance_is(JSValueConst v);

/* This realm's `Performance.prototype`, for another standard's partial interface to install a member on. Its
   caller is a realm intrinsic declared after this one. Owned by the caller. */
JSValue performance_proto(JSContext *ctx);

/* The realm a member of a partial interface answers for: the relevant global object's of the Performance `v`,
   which may not be the function's. Not counted. */
JSContext *performance_environment(JSValueConst v);

/* This realm's Performance, the global's `performance`. Owned by the caller. */
JSValue performance_object(JSContext *ctx);

/* What this realm's now() would return, for an algorithm of another standard that says so (User Timing §2.2.1). */
JSValue performance_now_value(JSContext *ctx);

#endif
