/* The heads of a chained hash table held in a Paged array (solver/paged.h), so making a table asks the allocator
 * only for page-sized blocks, which the free chunks a sale gives back can answer, never one block the size of the
 * table, at any `cap`. `cap` is a power of two (0 for no table). One definition per head type and allocator
 * (`CALLOC`: reclaim_calloc, or calloc where a sale must not run inside the table's update), so a chain is walked
 * through its own pointer type. */
#ifndef APICLIENT_SOLVER_BUCKETS_H
#define APICLIENT_SOLVER_BUCKETS_H

#include <stddef.h>
#include <stdlib.h>

#include "check.h"
#include "solver/paged.h"
#include "solver/reclaim.h"

#define BUCKETS_DEFINE(Name, T, CALLOC)                                                                            \
    typedef struct { Paged heads; size_t cap; } Name;                                                             \
    static inline T **Name##_at(const Name *b, size_t i) {                                                        \
        DCHECKF(i < b->cap, "a bucket %zu was asked of a table of %zu", i, b->cap);                               \
        return (T **)paged_at(&b->heads, i);                                                                       \
    }                                                                                                              \
    static inline void Name##_free(Name *b) {                                                                     \
        if (b->cap) paged_free(&b->heads);                                                                         \
        b->cap = 0;                                                                                                \
    }                                                                                                              \
    /* `cap` empty heads into `b`, which holds none: 1, or 0 with `b` still empty when a page was refused. */    \
    static inline int Name##_make(Name *b, size_t cap) {                                                          \
        DCHECK(b->cap == 0 && cap > 0 && (cap & (cap - 1)) == 0,                                                   \
               "a bucket table was made over one still held, or of a size that is not a power of two");          \
        b->heads = (Paged)PAGED_INIT(T *, CALLOC);                                                                 \
        if (!paged_grow(&b->heads, cap)) { paged_free(&b->heads); return 0; }                                     \
        b->cap = cap;                                                                                              \
        return 1;                                                                                                  \
    }

#endif
