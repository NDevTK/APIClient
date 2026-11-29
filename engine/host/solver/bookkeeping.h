/* The bookkeeping census (dev builds only): what the solver's own lookups over a flow's path cost, in the units
 * each structure walks and in thread CPU, beside the engine work the document retired.
 *
 * Solver bookkeeping (a decision or constraint lookup, an enumeration a record takes, a context switch's chain
 * walk) is not work and is charged to no flow, so its cost is visible nowhere the scheduler reads. Each site counts
 * calls, the units one call walked (segments stepped over, entries visited, acts composed), the most one call
 * walked, and the CPU the call took. A site whose units per call grow with the path's depth is the superlinear
 * shape; `unitsMax` against the document's depth reads it without a profiler, and `cpuNs / workRetired` reads its
 * price. Units are a function of the schedule, so two runs with identical @HEVENTS are compared by them exactly;
 * CPU is read only beside the load it was taken at.
 *
 * The census reads the clock and decides nothing: no scheduling, ranking, accounting or assert reads it. In a
 * release build every entry compiles to nothing. */
#ifndef ENGINE_HOST_SOLVER_BOOKKEEPING_H
#define ENGINE_HOST_SOLVER_BOOKKEEPING_H

#include "check.h"
#include <stdint.h>
#include <stdio.h>

typedef enum {
    BOOK_DEC_READ,      /* decide.c dec_at: segments one read stepped over to reach its slot's segment */
    BOOK_DEC_SCAN,      /* decide.c: slots one search over the vector visited */
    BOOK_DEC_HISTORY,   /* decide.c decide_history_name: slots one name's history hash folded */
    BOOK_CONS_EACH,     /* concolic.c cons_each: entries one enumeration of the constraint visited */
    BOOK_CONS_WIT,      /* concolic.c cons_each_witnessed: entries one enumeration of the witnessed ones read */
    BOOK_WITNESS,       /* endpoint.c witness_now: entries one record's witness visited, acts included */
    BOOK_ACT_LIST,      /* act_list.c act_list_json: acts one list composed */
    BOOK_COW_INSTALL,   /* cow.c cow_install_chain: segments one switch walked, the divergence included */
    BOOK_DOM_INSTALL,   /* dom_cow.c's install: segments one switch walked, the divergence included */
    BOOK_COW_WAIT,      /* cow.c: segments one waiter's filing, unfiling or wake stepped through on the counts */
    BOOK_DEC_DIGEST,    /* decide.c dec_digest: slots one digest of a decision state folded */
    BOOK_SITES
} BookSite;

#if APICLIENT_DEV
/* One call's span at `site`: begin reads the thread clock, end adds the elapsed CPU and the call's units. */
typedef struct { BookSite site; int64_t t0; long units; } BookSpan;
void book_begin(BookSpan *s, BookSite site);
void book_end(BookSpan *s);
/* `units` walked at `site` by a call too fine to read the clock around (one decision read); counted as a call. */
void book_count(BookSite site, long units);
/* The census as one JSON object on `out`, with `work` the engine work retired so far. Lifetime counts. */
void book_census_print(FILE *out, int64_t work);
#define BOOK_BEGIN(span, site) book_begin((span), (site))
#define BOOK_UNITS(span, n) ((span)->units += (n))
#define BOOK_END(span) book_end(span)
#define BOOK_COUNT(site, n) book_count((site), (n))
#else
typedef struct { int unused; } BookSpan;
#define BOOK_BEGIN(span, site) ((void)(span))
#define BOOK_UNITS(span, n) ((void)(span))
#define BOOK_END(span) ((void)(span))
#define BOOK_COUNT(site, n) ((void)0)
#endif

#endif
