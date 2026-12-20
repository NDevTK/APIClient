/* The creation ordinals a path has minted, counted per stem: a stem is a creation name's text before its `#` (its class
 * tag and site, QuickJS's JS_CreationName), so the ordinal after the `#` counts that stem's creations on the path,
 * from 1. A build that makes another population of values mint, or mints them in another order, moves no other
 * stem's count, which is what keeps a name a recipe states meeting its creation under that build.
 *
 * The count is a persistent hash trie keyed by the stem's 64-bit digest, so a fork shares it in O(1) and a mint copies
 * at most the path to its leaf. It rides concolic.c's PinBlob beside the path constraint. Solver bookkeeping, not
 * work. */
#ifndef ENGINE_HOST_SOLVER_MINT_COUNT_H
#define ENGINE_HOST_SOLVER_MINT_COUNT_H

#include <stdint.h>

typedef struct MintCount MintCount;

/* The next ordinal of `stem` on the count `*count` holds (the caller's reference, NULL for an empty count), now
   counted; `*count` may be replaced by a copy only the caller reaches. */
uint32_t mint_count_next(MintCount **count, uint64_t stem);
/* The ordinals `stem` has counted, 0 for none. */
uint32_t mint_count_of(const MintCount *count, uint64_t stem);
/* The ordinals counted over every stem. */
uint64_t mint_count_total(const MintCount *count);
/* Enter `stem` as having counted `ordinals` (nonzero) on a count that holds no entry for it: a reader rebuilding a
   written count. */
void mint_count_enter(MintCount **count, uint64_t stem, uint32_t ordinals);
/* Call `each` with every stem `count` holds and its ordinals, in the trie's order, which is a function of the stems
   alone. */
void mint_count_each(const MintCount *count, void (*each)(void *ud, uint64_t stem, uint32_t ordinals), void *ud);
/* One more reference on `count` (NULL is an empty count, and stays NULL). */
MintCount *mint_count_ref(MintCount *count);
/* Release a reference. NULL is a no-op. */
void mint_count_release(MintCount *count);

#endif
