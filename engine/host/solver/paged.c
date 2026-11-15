#include <stdlib.h>
#include <string.h>

#include "solver/paged.h"

_Static_assert(BUCKET_PAGE == (size_t)1 << 9, "paged_at indexes an interior level by nine bits of the slot");

void paged_init(Paged *a, size_t elem, void *(*calloc_fn)(size_t, size_t))
{
    DCHECKF(elem > 0 && elem <= BUCKET_PAGE_BYTES && calloc_fn != NULL,
            "a paged array of %zu-byte elements was made, which no page-sized leaf holds, or with no allocator", elem);
    memset(a, 0, sizeof *a);
    a->elem = elem;
    while (((size_t)2 << a->leaf_shift) * elem <= BUCKET_PAGE_BYTES) a->leaf_shift++;
    a->calloc = calloc_fn;
}

/* The slots the current height addresses. */
static size_t paged_reach(const Paged *a) { return (size_t)1 << (a->leaf_shift + 9 * a->height); }

int paged_grow(Paged *a, size_t n)
{
    const size_t leaf = (size_t)1 << a->leaf_shift;

    DCHECK(a->elem > 0, "a paged array was grown before it was made");
    if (n <= a->n) return 1;
    if (a->root == NULL) {
        DCHECK(a->n == 0 && a->height == 0, "a paged array with no root holds made slots");
        if (!(a->root = a->calloc(leaf, a->elem))) return 0;
        a->n = leaf;
    }
    while (paged_reach(a) < n) {
        void **top = a->calloc(BUCKET_PAGE, sizeof *top);
        if (!top) return 0;
        top[0] = a->root;
        a->root = top;
        a->height++;
    }
    while (a->n < n) {
        void **slot = &a->root;

        for (int h = a->height; h > 0; h--) {
            void **node = *slot;
            slot = &node[(a->n >> (a->leaf_shift + 9 * (h - 1))) & (BUCKET_PAGE - 1)];
            if (*slot == NULL && !(*slot = a->calloc(h > 1 ? BUCKET_PAGE : leaf, h > 1 ? sizeof(void *) : a->elem)))
                return 0;
        }
        DCHECK(*slot != NULL, "a paged array's walk to its next leaf ended on no block");
        a->n += leaf;
    }
    return 1;
}

static void paged_free_node(void *node, int h)
{
    if (h > 0)
        for (size_t k = 0; k < BUCKET_PAGE; k++)
            if (((void **)node)[k]) paged_free_node(((void **)node)[k], h - 1);
    free(node);
}

void paged_free(Paged *a)
{
    if (a->root) paged_free_node(a->root, a->height);
    a->root = NULL;
    a->n = 0;
    a->height = 0;
}
