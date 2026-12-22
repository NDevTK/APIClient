/* See hash_index.h. */
#include <limits.h>
#include <string.h>

#include "check.h"
#include "solver/hash_index.h"
#include "solver/reclaim.h"

uint64_t hash_mix(uint64_t h, const void *p, size_t n) {
    const unsigned char *b = p;

    while (n--) h = (h ^ *b++) * 1099511628211ull;
    return h;
}

uint64_t hash_mix_text(uint64_t h, const char *s) { return hash_mix(h, s, strlen(s) + 1); }

/* The multiply leaves its low bits the weakest, so a chain is chosen by the high ones folded in. */
static int *hash_index_head(const HashIndex *x, uint64_t h) {
    return HashIndexHeads_at(&x->heads, (size_t)(h ^ (h >> 32)) & (x->cap - 1));
}

static void hash_index_link(HashIndex *x, int at) {
    HashIndexRow *r = HashIndexRows_at(&x->rows, (size_t)at - 1);
    int *head = hash_index_head(x, r->hash);

    r->next = *head;
    *head = at;
}

int hash_index_add(HashIndex *x, uint64_t hash) {
    CHECK(x->n < INT_MAX && HashIndexRows_grow(&x->rows, (size_t)x->n + 1), "hash_index: OOM adding an element");
    HashIndexRows_at(&x->rows, (size_t)x->n++)->hash = hash;
    if ((size_t)x->n <= x->cap) {
        hash_index_link(x, x->n);
        return x->n;
    }
    x->cap = x->cap ? 2 * x->cap : 64;
    HashIndexHeads_free(&x->heads);
    x->heads = (HashIndexHeads){ PAGED_INIT(int, reclaim_calloc) };
    CHECK(HashIndexHeads_grow(&x->heads, x->cap), "hash_index: OOM growing its heads");
    for (int i = 1; i <= x->n; i++) hash_index_link(x, i);
    return x->n;
}

static int hash_index_from(const HashIndex *x, uint64_t hash, int at) {
    while (at && HashIndexRows_at(&x->rows, (size_t)at - 1)->hash != hash)
        at = HashIndexRows_at(&x->rows, (size_t)at - 1)->next;
    return at;
}

int hash_index_first(const HashIndex *x, uint64_t hash) {
    return x->n ? hash_index_from(x, hash, *hash_index_head(x, hash)) : 0;
}

int hash_index_next(const HashIndex *x, int at) {
    const HashIndexRow *r;

    DCHECKF(at > 0 && at <= x->n, "element %d was asked of an index of %d", at, x->n);
    r = HashIndexRows_at(&x->rows, (size_t)at - 1);
    return hash_index_from(x, r->hash, r->next);
}

void hash_index_free(HashIndex *x) {
    HashIndexRows_free(&x->rows);
    HashIndexHeads_free(&x->heads);
    *x = (HashIndex)HASH_INDEX_INIT;
}
