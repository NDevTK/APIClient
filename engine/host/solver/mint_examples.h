/* The examples a path minted under each identity: a dev build's check that an identity names one value.
 *
 * decide.c files a branch outcome under the identity of the value it tested, so two values composed under one
 * identity share one outcome, and the second is decided by the first's answer. Along one path a value holds one
 * example, so every mint (concolic.c's concolic_alloc_shaped and concolic_set_example) records the identity's
 * example here and asserts that the path did not mint the identity before with another one. It sees what
 * decide.c's refinement check cannot: a question asked once, a forced path, and two values whose examples agree
 * on the arm a predicate asked.
 *
 * The record is a persistent hash trie keyed by the identity's 64-bit digest, so a fork shares it in O(1) and a
 * write copies at most the path to its leaf. It rides concolic.c's PinBlob beside the path constraint. Solver
 * bookkeeping, not work: every call runs inside an unpriced span, and only a dev build records. */
#ifndef ENGINE_HOST_SOLVER_MINT_EXAMPLES_H
#define ENGINE_HOST_SOLVER_MINT_EXAMPLES_H

#include "quickjs.h"

typedef struct MintExamples MintExamples;

/* The running path minted `ident` with `example` (borrowed). Asserts the path's earlier mint of `ident`, if any,
   held the same value by §7.2.9 SameValue ( x, y ). `file`/`line` are the mint's.
   Named residual. Not covered: an Object or Symbol example (recorded nowhere), and a flow the cold tier rebuilt
   from its cross-session form (its record starts empty). Next diff builds: an Object example digested by its
   creation name. How its absence shows: decide.c's refinement DFAIL over a value derived from an Object example
   or on a cold-resumed flow, with no mint-example assert before it. */
void mint_examples_note(JSContext *ctx, const char *ident, JSValueConst example, const char *file, int line);
/* The running path stated the type set `types` (concolic.c's CTY_* bits) for a value that owns its source `src`,
   and so is that source. Asserts the path's earlier statement for `src`, if any, was the same set: a source of two
   type sets has a type facet filed over one of its values decide a branch over the other. `file`/`line` are the
   statement's. */
void mint_examples_note_types(const char *src, unsigned types, const char *file, int line);
/* The running path's record, as a new reference a fork or a park holds (NULL for an empty record). */
MintExamples *mint_examples_take(void);
/* Install `rec` (borrowed; a new reference is taken) as the running path's record, dropping the one it had. */
void mint_examples_install(MintExamples *rec);
/* Drop the running path's record: a fresh flow has minted nothing. */
void mint_examples_clear(void);
/* Release a reference `mint_examples_take` handed out. NULL is a no-op. */
void mint_examples_release(MintExamples *rec);

#endif
