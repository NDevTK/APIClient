/* An array of fixed-size elements indexed from 0, held as a tree of blocks of at most BUCKET_PAGE_BYTES each: the
 * leaves hold a power of two of elements, and above them each level is a block of BUCKET_PAGE child pointers, one
 * level added whenever the array outgrows the height it has. So an array sized by the frontier asks the allocator
 * only for page-sized blocks, which the allocator's page class answers from the pages freed before them
 * (solver/c_alloc.h), at every length; an element's
 * address is stable for the array's life. A walk from the root costs one load per level. */
#ifndef APICLIENT_SOLVER_PAGED_H
#define APICLIENT_SOLVER_PAGED_H

#include <stddef.h>

#include "check.h"

#define BUCKET_PAGE ((size_t)512)
/* A page: the largest block a structure sized by the frontier may ask for. */
#define BUCKET_PAGE_BYTES (BUCKET_PAGE * sizeof(void *))

typedef struct {
    void  *root;         /* a leaf at height 0, else BUCKET_PAGE child pointers; NULL while nothing is made */
    size_t n;            /* slots made: [0, n) are addressable, each zeroed when its leaf was made */
    size_t elem;         /* bytes per element */
    int    leaf_shift;   /* log2 of the elements a leaf holds */
    int    height;       /* interior levels above the leaves */
    int    sealed;       /* set by paged_seal: the array grows no more */
    void *(*calloc)(size_t, size_t);   /* reclaim_calloc, or calloc where a sale must not run inside the growth */
} Paged;

/* An empty array of T, T at most a page, growing through CALLOC: a constant initializer. */
#define PAGED_INIT(T, CALLOC) { .elem = sizeof(T), .calloc = (CALLOC) }
/* Makes slots [0, n): 1, or 0 when a block was refused, with the slots made before the refusal still addressable
   (a->n holds how many). Slots already made keep their contents. */
int paged_grow(Paged *a, size_t n);
/* The array grows no more: slots [0, n) stay addressable, and the leaf holding slot n - 1 is shrunk to end there, so
   an array of fewer elements than a leaf holds is one block of exactly those. The shrunk leaf's elements may move.
   0 < n <= a->n. */
void paged_seal(Paged *a, size_t n);
/* Frees every block; the array is empty and may grow again. */
void paged_free(Paged *a);
/* Its blocks' bytes in c_alloc_block's unit, for an owner census. */
size_t paged_blocks(const Paged *a);
/* The largest block it asked the allocator for, in bytes asked: a page at most. */
size_t paged_ask_max(const Paged *a);
/* The elements of `elem` bytes a full leaf holds: a power of two, as many as fit a page. */
size_t paged_leaf_slots(size_t elem);

static inline void *paged_at(const Paged *a, size_t i)
{
    void *node = a->root;

    DCHECKF(i < a->n, "slot %zu was asked of a paged array of %zu made slots", i, a->n);
    for (int h = a->height; h > 0; h--)
        node = ((void **)node)[(i >> (a->leaf_shift + 9 * (h - 1))) & (BUCKET_PAGE - 1)];
    return (char *)node + (i & (((size_t)1 << a->leaf_shift) - 1)) * a->elem;
}

/* A typed view of a Paged array of T, initialized by `{ PAGED_INIT(T, CALLOC) }`. */
#define PAGED_DEFINE(Name, T)                                                                                     \
    typedef struct { Paged p; } Name;                                                                             \
    static inline T *Name##_at(const Name *a, size_t i) { return (T *)paged_at(&a->p, i); }                       \
    static inline int Name##_grow(Name *a, size_t n) { return paged_grow(&a->p, n); }                             \
    static inline void Name##_free(Name *a) { paged_free(&a->p); }

#endif
