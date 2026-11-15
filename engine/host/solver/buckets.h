/* The heads of a chained hash table held in pages of at most BUCKET_PAGE heads, so making or growing a table asks
 * the allocator for page-sized blocks, which the free chunks a sale gives back can answer, never one block the size of
 * the table, which at the RAM floor only new address space could. `cap` is a power of two (0 for no table); a table of
 * `cap` heads is `cap / page` pages of `page` heads, `page` being `cap` itself below BUCKET_PAGE. One definition per
 * head type and allocator (`CALLOC`: reclaim_calloc, or calloc where a sale must not run inside the table's update),
 * so a chain is walked through its own pointer type.
 * Named residual. Not covered: the page directory, `cap / BUCKET_PAGE` pointers in one block, which passes a page at
 * `cap` 2^18. Next diff builds: a directory of pages of the same size, a second level. Absence shows as: a refused
 * request of a directory's size, `cap / 64` bytes, at a table's growth while the free chunks hold far more. */
#ifndef APICLIENT_SOLVER_BUCKETS_H
#define APICLIENT_SOLVER_BUCKETS_H

#include <stddef.h>
#include <stdlib.h>

#include "check.h"
#include "solver/reclaim.h"

#define BUCKET_PAGE ((size_t)512)
/* A page: the largest block a structure sized by the frontier may ask for. */
#define BUCKET_PAGE_BYTES (BUCKET_PAGE * sizeof(void *))
static inline size_t bucket_page(size_t cap) { return cap < BUCKET_PAGE ? cap : BUCKET_PAGE; }
#define BUCKETS_DEFINE(Name, T, CALLOC)                                                                            \
    typedef struct { T ***pages; size_t cap; } Name;                                                              \
    static inline T **Name##_at(const Name *b, size_t i) {                                                        \
        size_t p = bucket_page(b->cap);                                                                            \
        DCHECKF(i < b->cap, "a bucket %zu was asked of a table of %zu", i, b->cap);                               \
        return &b->pages[i / p][i % p];                                                                            \
    }                                                                                                              \
    static inline void Name##_free(Name *b) {                                                                     \
        for (size_t k = 0; b->pages && k < b->cap / bucket_page(b->cap); k++) free(b->pages[k]);                  \
        free(b->pages);                                                                                            \
        b->pages = NULL;                                                                                           \
        b->cap = 0;                                                                                                \
    }                                                                                                              \
    /* `cap` empty heads into `b`, which holds none: 1, or 0 with `b` still empty when a page was refused. */    \
    static inline int Name##_make(Name *b, size_t cap) {                                                          \
        size_t p = bucket_page(cap), n = cap / p;                                                                  \
        DCHECK(b->pages == NULL && cap > 0 && (cap & (cap - 1)) == 0,                                              \
               "a bucket table was made over one still held, or of a size that is not a power of two");          \
        b->pages = CALLOC(n, sizeof *b->pages);                                                                    \
        if (!b->pages) return 0;                                                                                   \
        b->cap = cap;                                                                                              \
        for (size_t k = 0; k < n; k++)                                                                             \
            if (!(b->pages[k] = CALLOC(p, sizeof **b->pages))) { Name##_free(b); return 0; }                     \
        return 1;                                                                                                  \
    }

#endif
