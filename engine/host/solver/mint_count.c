/* The creation ordinals a path has minted, per stem (mint_count.h says what a stem is and why it is counted apart). */
#include "solver/mint_count.h"
#include "solver/reclaim.h"
#include "check.h"
#include <stdlib.h>
#include <string.h>

/* One slot of a trie node: a leaf (a stem's digest and its ordinals) or, where `sub` is set, the subtrie of the stems
   sharing this slot's bits. */
typedef struct {
    uint64_t stem;
    uint32_t ordinals;
    MintCount *sub;
} McSlot;
/* A node holds a slot for each bit of `map`, in bit order. `refs` counts the parents and holders reaching it: a node
   reached once is the running path's own and is written in place, and a shared one is copied first. `total` is the
   ordinals counted under the node, kept on the node a holder reaches. */
struct MintCount {
    int refs;
    uint32_t map;
    uint64_t total;
    McSlot s[];
};

#define MC_BITS 5u
/* Two distinct 64-bit stems differ in some 5-bit level whose shift is at most 60. */
#define MC_SHIFT_MAX 60u

static int mc_slots(uint32_t map) { return __builtin_popcount(map); }

/* `n` (the caller's reference, consumed) as a node only the caller reaches, with room for `grow` more slots. An
   allocation may sell another member, whose references to the running path's nodes go with it, so the last reference to
   `n` may be this one by the time it is copied. */
static MintCount *mc_unshare(MintCount *n, int grow) {
    int cnt = mc_slots(n->map);
    MintCount *c;

    if (n->refs == 1) {
        if (!grow) return n;
        c = reclaim_realloc(n, sizeof *c + (size_t)(cnt + grow) * sizeof(McSlot));
        CHECK(c, "mint_count: OOM growing a trie node");
        return c;
    }
    c = reclaim_malloc(sizeof *c + (size_t)(cnt + grow) * sizeof(McSlot));
    CHECK(c, "mint_count: OOM copying a shared trie node");
    c->refs = 1;
    c->map = n->map;
    c->total = n->total;
    memcpy(c->s, n->s, (size_t)cnt * sizeof(McSlot));
    for (int i = 0; i < cnt; i++)
        if (c->s[i].sub) c->s[i].sub->refs++;
    mint_count_release(n);
    return c;
}

static const McSlot *mc_find(const MintCount *n, uint64_t stem) {
    for (unsigned sh = 0; n; sh += MC_BITS) {
        uint32_t bit = 1u << ((stem >> sh) & 31u);
        const McSlot *s;

        DCHECK(sh <= MC_SHIFT_MAX, "a mint-count trie is deeper than a 64-bit stem has levels");
        if (!(n->map & bit)) return NULL;
        s = &n->s[mc_slots(n->map & (bit - 1u))];
        if (!s->sub) return s->stem == stem ? s : NULL;
        n = s->sub;
    }
    return NULL;
}

/* `n` (consumed; NULL for none) with `stem`'s ordinals raised by `by` at shift `sh`, entered when absent; `*now` is
   its ordinals after. */
static MintCount *mc_add(MintCount *n, unsigned sh, uint64_t stem, uint32_t by, uint32_t *now) {
    uint32_t bit = 1u << ((stem >> sh) & 31u);
    int i;

    DCHECK(sh <= MC_SHIFT_MAX, "two mint-count stems were found equal in every level and not equal");
    if (!n) {
        n = reclaim_malloc(sizeof *n + sizeof(McSlot));
        CHECK(n, "mint_count: OOM allocating a trie node");
        n->refs = 1;
        n->map = bit;
        n->total = 0;
        n->s[0] = (McSlot){ stem, by, NULL };
        *now = by;
        return n;
    }
    i = mc_slots(n->map & (bit - 1u));
    if (!(n->map & bit)) {
        int cnt = mc_slots(n->map);

        n = mc_unshare(n, 1);
        memmove(&n->s[i + 1], &n->s[i], (size_t)(cnt - i) * sizeof(McSlot));
        n->s[i] = (McSlot){ stem, by, NULL };
        n->map |= bit;
        *now = by;
        return n;
    }
    n = mc_unshare(n, 0);
    if (n->s[i].sub) {
        n->s[i].sub = mc_add(n->s[i].sub, sh + MC_BITS, stem, by, now);
        return n;
    }
    if (n->s[i].stem == stem) {
        CHECK(n->s[i].ordinals <= UINT32_MAX - by, "mint_count: a stem's ordinal wrapped, which would put a second "
                                                     "value under a name its stem already spent");
        n->s[i].ordinals += by;
        *now = n->s[i].ordinals;
        return n;
    }
    {
        uint32_t moved;
        MintCount *sub = mc_add(NULL, sh + MC_BITS, n->s[i].stem, n->s[i].ordinals, &moved);

        sub = mc_add(sub, sh + MC_BITS, stem, by, now);
        n->s[i] = (McSlot){ 0, 0, sub };
    }
    return n;
}

/* `*count` with `stem` raised by `by`: the holder names no node while mc_add's allocations may run a sale. */
static uint32_t mc_raise(MintCount **count, uint64_t stem, uint32_t by) {
    MintCount *n = *count;
    uint32_t now = 0;

    *count = NULL;
    n = mc_add(n, 0, stem, by, &now);
    n->total += by;
    *count = n;
    return now;
}

uint32_t mint_count_next(MintCount **count, uint64_t stem) {
    uint32_t now;

    DCHECK(count != NULL, "a creation ordinal was minted on no count");
    now = mc_raise(count, stem, 1);
    DCHECK(now > 0 && now == mint_count_of(*count, stem), "a stem's next ordinal is not what its count now holds");
    return now;
}

uint32_t mint_count_of(const MintCount *count, uint64_t stem) {
    const McSlot *s = mc_find(count, stem);

    return s ? s->ordinals : 0;
}

uint64_t mint_count_total(const MintCount *count) { return count ? count->total : 0; }

void mint_count_enter(MintCount **count, uint64_t stem, uint32_t ordinals) {
    DCHECK(count != NULL && ordinals > 0 && !mc_find(*count, stem),
           "a written count entered a stem twice, or with no ordinals");
    mc_raise(count, stem, ordinals);
}

void mint_count_each(const MintCount *count, void (*each)(void *ud, uint64_t stem, uint32_t ordinals), void *ud) {
    if (!count) return;
    for (int i = 0; i < mc_slots(count->map); i++) {
        if (count->s[i].sub) mint_count_each(count->s[i].sub, each, ud);
        else each(ud, count->s[i].stem, count->s[i].ordinals);
    }
}

MintCount *mint_count_ref(MintCount *count) {
    if (count) count->refs++;
    return count;
}

void mint_count_release(MintCount *count) {
    if (!count) return;
    DCHECK(count->refs > 0, "a mint-count trie node was released past its last reference");
    if (--count->refs > 0) return;
    for (int i = 0; i < mc_slots(count->map); i++) mint_count_release(count->s[i].sub);
    free(count);
}
