#include <stdlib.h>

#include "solver/paged.h"
#include "solver/c_alloc.h"

_Static_assert(BUCKET_PAGE == (size_t)1 << 9, "paged_at indexes an interior level by nine bits of the slot");

/* The slots the current height addresses. */
static size_t paged_reach(const Paged *a) { return (size_t)1 << (a->leaf_shift + 9 * a->height); }

static int paged_leaf_shift(size_t elem)
{
    int shift = 0;

    while (((size_t)2 << shift) * elem <= BUCKET_PAGE_BYTES) shift++;
    return shift;
}

size_t paged_leaf_slots(size_t elem)
{
    DCHECKF(elem > 0 && elem <= BUCKET_PAGE_BYTES, "a leaf of %zu-byte elements was asked, which no page holds", elem);
    return (size_t)1 << paged_leaf_shift(elem);
}

int paged_grow(Paged *a, size_t n)
{
    size_t leaf;

    DCHECKF(a->elem > 0 && a->elem <= BUCKET_PAGE_BYTES && a->calloc != NULL && !a->sealed,
            "a paged array of %zu-byte elements was grown, which no page-sized leaf holds, with no allocator, or "
            "after it was sealed", a->elem);
    if (n <= a->n) return 1;
    if (a->root == NULL) {
        DCHECK(a->n == 0 && a->height == 0, "a paged array with no root holds made slots");
        a->leaf_shift = paged_leaf_shift(a->elem);
        if (!(a->root = a->calloc((size_t)1 << a->leaf_shift, a->elem))) return 0;
        a->n = (size_t)1 << a->leaf_shift;
    }
    leaf = (size_t)1 << a->leaf_shift;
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

void paged_seal(Paged *a, size_t n)
{
    const size_t leaf = (size_t)1 << a->leaf_shift, first = (n - 1) & ~(leaf - 1);
    void **slot = &a->root;
    void *fit;

    DCHECKF(n > 0 && n <= a->n && !a->sealed, "a paged array of %zu made slots was sealed at %zu, or twice", a->n, n);
    DCHECKF(a->n - first <= leaf, "a paged array was sealed at %zu with made slots past that slot's leaf (%zu made)",
            n, a->n);
    for (int h = a->height; h > 0; h--) slot = &((void **)*slot)[(first >> (a->leaf_shift + 9 * (h - 1))) &
                                                                 (BUCKET_PAGE - 1)];
    /* A shrink the allocator refuses leaves the leaf as it was, which still holds the slots. */
    if (n - first < leaf && (fit = realloc(*slot, (n - first) * a->elem)) != NULL) *slot = fit;
    a->n = n;
    a->sealed = 1;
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
    a->sealed = 0;
}

static size_t paged_node_blocks(const void *node, int h)
{
    size_t s = c_alloc_block(node);

    if (h > 0)
        for (size_t k = 0; k < BUCKET_PAGE; k++)
            if (((void *const *)node)[k]) s += paged_node_blocks(((void *const *)node)[k], h - 1);
    return s;
}

size_t paged_blocks(const Paged *a) { return a->root ? paged_node_blocks(a->root, a->height) : 0; }

static size_t paged_node_block_max(const void *node, int h)
{
    size_t most = c_alloc_block(node);

    if (h > 0)
        for (size_t k = 0; k < BUCKET_PAGE; k++)
            if (((void *const *)node)[k]) {
                size_t b = paged_node_block_max(((void *const *)node)[k], h - 1);
                if (b > most) most = b;
            }
    return most;
}

size_t paged_block_max(const Paged *a) { return a->root ? paged_node_block_max(a->root, a->height) : 0; }
