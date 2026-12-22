/* What this process's paths assumed, each fact and each set of facts held once (solver/witness_set.h's elements, and
 * solver/flow.h's priced decisions).
 *
 * A path's assumptions grow one at a time, and paths that part late share all but their last ones, so a set is the set
 * it extends and one fact more. Facts and sets are interned: the same assumption is one fact, and extending one set by
 * one fact is one set, whichever path did it. The log is then as long as the tree of what the paths assumed, never
 * the sum of its paths.
 *
 * Numbers count from 1 in the order of interning, so a set's `from` and `fact` are lower than any set or fact interned
 * after them, and none is reused in a process. 0 is the empty set. A later fact about a pinned source replaces an
 * earlier one of the same source; the log keeps both, and a reader applies the rule.
 *
 * What the surface states of the log (solver/endpoint.h's ENDPOINT_TAKE_SPELLING) is the sets its rows name and what
 * those extend, under numbers of their own from 1 in the order they were first named: most paths assume a set that no
 * row names. */
#ifndef ENGINE_HOST_SOLVER_ASSUMPTION_LOG_H
#define ENGINE_HOST_SOLVER_ASSUMPTION_LOG_H

#include "solver/witness_set.h"

typedef struct { int from, fact; } AssumptionSet;

/* The set `from` extended by `e`, whose strings are copied where the fact is new. */
int assumption_log_extend(int from, const WitEntry *e);
/* A fact, borrowed for the log's life, and a set. */
const WitEntry *assumption_log_fact(int fact);
AssumptionSet   assumption_log_set(int set);

/* The number set `set` is stated under (0 for the empty one), stating it and what it extends where they are not yet. */
int assumption_log_state(int set);
/* How many facts and sets are stated, and a stated one by its number: a fact borrowed for the log's life, and a set
   whose `from` and `fact` are stated numbers. */
int assumption_log_facts_stated(void);
int assumption_log_sets_stated(void);
const WitEntry *assumption_log_stated_fact(int fact);
AssumptionSet   assumption_log_stated_set(int set);
void assumption_log_free(void);

#endif
