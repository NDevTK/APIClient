/* USER TIMING §2 User Timing — §2.1.1 mark(), §2.2 The PerformanceMark Interface and §2.2.1 The PerformanceMark
 * Constructor.
 *
 * WHAT A PAGE GOT BEFORE THIS COMPONENT EXISTED, WHICH IS WHY IT IS WORTH ITS OWN FILE. `mark` is the FIRST
 * line of a great many real bundles — an application that measures its own boot writes
 * `performance.mark('...')` at the top of its first inline script, before it has done anything else — and this
 * engine answered that call with a TypeError saying `mark` of the Performance object is not a function (it is
 * undefined), which is this engine's own message and not any standard's. A member that does not
 * exist is a TypeError, an uncaught TypeError at the top of an inline script ends that script, and everything
 * the script would have gone on to do is code no run has ever reached. It was measured on a real application
 * whose first inline script is `performance.mark(...)` at line 2, against a browser reporting ZERO page errors
 * on the same document.
 *
 * WHY IT IS NOT core/timing/performance.c. `mark()` is a PARTIAL interface member: the Performance object is
 * HIGH RESOLUTION TIME §7's and every member a page finds on it beyond §7's three comes from some other
 * standard's partial. Putting them in the file that owns §7 would make that file a bag with five standards in
 * it, and the seam this component installs across is exactly the seam the standards themselves draw.
 *
 * ---- WHAT IS BUILT ------------------------------------------------------------------------------------------
 *
 * §2.1.1 mark(), §2.2's PerformanceMark (class, per-realm prototype chained to PERFORMANCE TIMELINE §3's,
 * interface object, `detail`) and §2.2.1's constructor with both of its throws; §2.1.3 measure(), §2.3's
 * PerformanceMeasure, and §3.1/§3.2's two conversions; USER TIMING §2.1.2 clearMarks() and USER TIMING §2.1.4
 * clearMeasures(), one algorithm with two doors, since the two sections differ in three nouns and nothing else.
 * "Queue a PerformanceEntry" and "add entry to the performance entry buffer" are one call: PERFORMANCE
 * TIMELINE §5.1, in core/timing/performance_observer.c, whose steps 6-8 are the buffer append, so no member here
 * appends a second time. §3.1 reads PerformanceMark entries only and reports an absent one by throwing, so it
 * reads the buffer exactly; PERFORMANCE TIMELINE §2.1's readers are absent for core/timing/performance.h's
 * reason.
 * An unknown name makes a clear's removal a fork, so the walk runs over an unmutated buffer and removes in a
 * second pass: a walk that removed as it went would shorten an array a parked sibling holds a cursor into.
 */
#ifndef ENGINE_HOST_BROWSER_CORE_TIMING_USER_TIMING_H
#define ENGINE_HOST_BROWSER_CORE_TIMING_USER_TIMING_H

#include <stdbool.h>

#include "quickjs.h"

/* Declared ONCE PER AGENT — §2.2's class, §2.2.1's constructor machine and §2.1.1's member. */
void user_timing_init(JSContext *ctx);
void user_timing_free(void);

/* Web IDL §3.7 Interfaces' implementation-check, for §2.2's and §2.3's `detail`. */
bool performance_mark_is(JSValueConst v);
bool performance_measure_is(JSValueConst v);

#endif
