/* solver/assumption_log.h — what the paths of this instance assumed, each assumption and each set of them stated once.
 *
 * A path's assumptions grow one at a time, and paths that part late share all but their last ones, so a set is the set
 * it extends and one fact more. Facts and sets are interned: the same assumption is one fact, and extending one set by
 * one fact is one set, whichever path did it. The log is then as long as the tree of what the paths assumed, never
 * the sum of its paths. The surface's rows name both by number (solver/endpoint.h's ENDPOINT_TAKE_SPELLING).
 *
 * Numbers count from 1 in the order of interning, so a set's `from` and `fact` are lower than any set or fact interned
 * after them, and none is reused in a process. 0 is the empty set. A later fact about a pinned source replaces an
 * earlier one of the same source; the log keeps both, and a reader applies the rule. */
#ifndef ENGINE_HOST_SOLVER_ASSUMPTION_LOG_H
#define ENGINE_HOST_SOLVER_ASSUMPTION_LOG_H

#include "solver/witness_set.h"

typedef struct { int from, fact; } AssumptionSet;

/* The set `from` extended by `e`, whose strings are copied where the fact is new. */
int assumption_log_extend(int from, const WitEntry *e);
/* How many facts and sets there are, the highest number of each. */
int assumption_log_facts(void);
int assumption_log_sets(void);
/* A fact, borrowed for the log's life, and a set. */
const WitEntry *assumption_log_fact(int fact);
AssumptionSet   assumption_log_set(int set);
void assumption_log_free(void);

#endif
