/* The elements of an array by a hash of what each is known by. The array is the caller's: its elements are added
 * here in its own order, one per element, and an element is named by its number, from 1, with 0 for none. A lookup
 * answers the elements whose hash is equal, the newest first, and the caller compares what they hold. Storage is
 * paged (solver/paged.h), so growing asks the allocator only for page-sized blocks. */
#ifndef APICLIENT_SOLVER_HASH_INDEX_H
#define APICLIENT_SOLVER_HASH_INDEX_H

#include <stddef.h>
#include <stdint.h>

#include "solver/paged.h"
#include "solver/reclaim.h"   /* the allocator HASH_INDEX_INIT names */

typedef struct { uint64_t hash; int next; } HashIndexRow;
PAGED_DEFINE(HashIndexRows, HashIndexRow)
PAGED_DEFINE(HashIndexHeads, int)
/* `cap` heads, a power of two, 0 before the first element. */
typedef struct { HashIndexRows rows; HashIndexHeads heads; int n; size_t cap; } HashIndex;
#define HASH_INDEX_INIT                                                                                           \
    { .rows = { PAGED_INIT(HashIndexRow, reclaim_calloc) }, .heads = { PAGED_INIT(int, reclaim_calloc) } }

/* Adds the element after the last one, under `hash`; answers its number. */
int  hash_index_add(HashIndex *x, uint64_t hash);
/* The newest element under `hash`, and the next one after element `at`, whose hash it shares. */
int  hash_index_first(const HashIndex *x, uint64_t hash);
int  hash_index_next(const HashIndex *x, int at);
/* Empties it, giving every block back. */
void hash_index_free(HashIndex *x);

/* A hash over a key's parts: HASH_SEED folded over each. A string is folded with its end, so two strings do not
   run together. */
#define HASH_SEED 14695981039346656037ull
uint64_t hash_mix(uint64_t h, const void *p, size_t n);
uint64_t hash_mix_text(uint64_t h, const char *s);

#endif
