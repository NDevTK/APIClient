/* solver/witness_set.c — see witness_set.h. */
#include "solver/witness_set.h"
#include "solver/reclaim.h"
#include "check.h"
#include <stdlib.h>
#include <string.h>

/* Six bits of an element's placement hash per level; a level past the hash's 64 bits is a collision node, whose
   slots are leaves with equal hashes in insertion order. */
#define WS_BITS 6
#define WS_LEVELS ((64 + WS_BITS - 1) / WS_BITS)

/* `key` places the element (its source for a pin, its spelling and arm for a decision) and `full` is the hash of
   its identity, the term the set's digest sums. */
typedef struct WsLeaf { int refs; uint64_t key, full; WitEntry e; } WsLeaf;
/* An interior node: `map` has a bit per occupied slot and `leaves` the bits whose slot is a leaf rather than a
   node, with the slots in bit order. A collision node (at WS_LEVELS) holds `n` leaves and no map. */
typedef struct WsNode { int refs, n; uint64_t map, leaves; void *slot[]; } WsNode;
/* `n` elements, `pins` of them pins, whose `full` hashes sum to `digest`, so two versions that differ are almost
   always told apart before their nodes are. */
struct WitSet { int refs, n, pins; uint64_t digest; WsNode *root; };

static uint64_t ws_mix(uint64_t h, const void *p, size_t n) {
    const unsigned char *b = p;

    for (size_t i = 0; i < n; i++) { h ^= b[i]; h *= 1099511628211ull; }
    return h;
}
static uint64_t ws_mix_str(uint64_t h, const char *s) { return ws_mix(h, s ? s : "", (s ? strlen(s) : 0) + 1); }
static uint64_t ws_mix_int(uint64_t h, int v) { return ws_mix(h, &v, sizeof v); }

/* A pin is placed by its source alone, so a nearer pin of the source lands on the leaf it replaces. */
static uint64_t ws_key_hash(const WitEntry *e) {
    uint64_t h = ws_mix_int(14695981039346656037ull, (int)e->what);

    h = ws_mix_str(h, e->subject);
    return e->what == WIT_PIN ? h : ws_mix_int(h, e->taken);
}
static uint64_t ws_full_hash(const WitEntry *e) {
    uint64_t h = ws_mix_str(ws_key_hash(e), e->value);

    return ws_mix_int(ws_mix_int(ws_mix_int(h, (int)e->kind), e->taken), (int)e->over);
}
static int ws_same_key(const WsLeaf *a, const WsLeaf *b) {
    return a->key == b->key && a->e.what == b->e.what && !strcmp(a->e.subject, b->e.subject) &&
           (a->e.what == WIT_PIN || a->e.taken == b->e.taken);
}

static int ws_str_cmp(const char *a, const char *b) {
    if (!a || !b) return (a != NULL) - (b != NULL);
    return strcmp(a, b);
}
int wit_entry_cmp(const WitEntry *a, const WitEntry *b) {
    int r;

    if (a->what != b->what) return (int)a->what - (int)b->what;
    if ((r = strcmp(a->subject, b->subject)) != 0) return r;
    if ((r = ws_str_cmp(a->value, b->value)) != 0) return r;
    if (a->kind != b->kind) return (int)a->kind - (int)b->kind;
    if (a->taken != b->taken) return a->taken - b->taken;
    return (int)a->over - (int)b->over;
}
static int ws_leaf_same(const WsLeaf *a, const WsLeaf *b) {
    return a == b || (a->full == b->full && wit_entry_cmp(&a->e, &b->e) == 0);
}

static void ws_leaf_unref(WsLeaf *l) {
    if (--l->refs > 0) return;
    free(l->e.subject);
    free(l->e.value);
    free(l);
}
/* Whether each slot of `nd` (at `depth`) is a leaf, in slot order: a cursor over the map's bits. */
typedef struct { uint64_t m; } WsCursor;
static int ws_next_is_leaf(const WsNode *nd, int depth, WsCursor *c) {
    int bit;

    if (depth == WS_LEVELS) return 1;
    DCHECK(c->m != 0, "a witness node was walked past its last slot");
    bit = __builtin_ctzll(c->m);
    c->m &= c->m - 1;
    return (int)((nd->leaves >> bit) & 1);
}

static void ws_node_unref(WsNode *nd, int depth) {
    WsCursor cur;

    if (!nd || --nd->refs > 0) return;
    cur.m = nd->map;
    for (int i = 0; i < nd->n; i++) {
        if (ws_next_is_leaf(nd, depth, &cur)) ws_leaf_unref(nd->slot[i]);
        else ws_node_unref(nd->slot[i], depth + 1);
    }
    free(nd);
}

static WsNode *ws_node_new(int n) {
    WsNode *nd = reclaim_malloc(sizeof *nd + (size_t)n * sizeof nd->slot[0]);

    CHECK(nd, "witness_set: OOM growing a witness");
    nd->refs = 1; nd->n = n; nd->map = nd->leaves = 0;
    return nd;
}
/* A copy of `nd` (interior, at `depth`) with every slot's holder counted once more, room for `extra` more. */
static WsNode *ws_node_copy(const WsNode *nd, int depth, int extra) {
    WsNode *c = ws_node_new(nd->n + extra);
    WsCursor cur = { nd->map };

    c->n = nd->n; c->map = nd->map; c->leaves = nd->leaves;
    for (int i = 0; i < nd->n; i++) {
        c->slot[i] = nd->slot[i];
        if (ws_next_is_leaf(nd, depth, &cur)) ((WsLeaf *)c->slot[i])->refs++;
        else ((WsNode *)c->slot[i])->refs++;
    }
    return c;
}

/* `nd` with `leaf` placed, as a new node, or NULL where `nd` holds `leaf`'s element already (identity and `assumed`
   alike). `*grew` is raised for a new element and `*was` names a replaced leaf, borrowed from `nd`. Takes no
   reference on `leaf`; the caller's is kept by whichever node stores it. The depth is the hash's length over
   WS_BITS at most, so the recursion is bounded by the constant WS_LEVELS. */
static WsNode *ws_insert(const WsNode *nd, int depth, WsLeaf *leaf, int *grew, const WsLeaf **was) {
    WsNode *c;
    int bit, pos;
    uint64_t below;

    if (depth == WS_LEVELS) {
        for (int i = 0; nd && i < nd->n; i++) {
            const WsLeaf *l = nd->slot[i];

            if (!ws_same_key(l, leaf)) continue;
            if (ws_leaf_same(l, leaf) && l->e.assumed == leaf->e.assumed) return NULL;
            c = ws_node_copy(nd, depth, 0);
            ws_leaf_unref(c->slot[i]);
            c->slot[i] = leaf; leaf->refs++;
            *was = l;
            return c;
        }
        c = nd ? ws_node_copy(nd, depth, 1) : ws_node_new(1);
        if (!nd) c->n = 0;
        c->slot[c->n++] = leaf; leaf->refs++;
        *grew = 1;
        return c;
    }
    bit = (int)((leaf->key >> (depth * WS_BITS)) & 63);
    below = nd ? nd->map & ((1ull << bit) - 1) : 0;
    pos = __builtin_popcountll(below);
    if (!nd || !((nd->map >> bit) & 1)) {
        c = nd ? ws_node_copy(nd, depth, 1) : ws_node_new(1);
        if (!nd) c->n = 0;
        memmove(&c->slot[pos + 1], &c->slot[pos], (size_t)(c->n - pos) * sizeof c->slot[0]);
        c->slot[pos] = leaf; leaf->refs++;
        c->n++;
        c->map |= 1ull << bit; c->leaves |= 1ull << bit;
        *grew = 1;
        return c;
    }
    if ((nd->leaves >> bit) & 1) {
        WsLeaf *l = nd->slot[pos];
        WsNode *pair, *sub;
        int g = 0;
        const WsLeaf *w = NULL;

        if (ws_same_key(l, leaf)) {
            if (ws_leaf_same(l, leaf) && l->e.assumed == leaf->e.assumed) return NULL;
            c = ws_node_copy(nd, depth, 0);
            ws_leaf_unref(c->slot[pos]);
            c->slot[pos] = leaf; leaf->refs++;
            *was = l;
            return c;
        }
        /* Two keys under one slot: the slot becomes a node holding both, one level down. */
        pair = ws_insert(NULL, depth + 1, l, &g, &w);
        sub = ws_insert(pair, depth + 1, leaf, grew, was);
        DCHECK(sub != NULL && g && *grew && *was == NULL,
               "two elements of different keys did not both land in the node made for them");
        ws_node_unref(pair, depth + 1);
        c = ws_node_copy(nd, depth, 0);
        ws_leaf_unref(c->slot[pos]);
        c->slot[pos] = sub;
        c->leaves &= ~(1ull << bit);
        return c;
    }
    {
        WsNode *sub = ws_insert(nd->slot[pos], depth + 1, leaf, grew, was);

        if (!sub) return NULL;
        c = ws_node_copy(nd, depth, 0);
        ws_node_unref(c->slot[pos], depth + 1);
        c->slot[pos] = sub;
        return c;
    }
}

WitSet *wit_set_ref(WitSet *s) {
    if (s) s->refs++;
    return s;
}

void wit_set_unref(WitSet *s) {
    if (!s || --s->refs > 0) return;
    ws_node_unref(s->root, 0);
    free(s);
}

int wit_set_count(const WitSet *s) { return s ? s->n : 0; }
int wit_set_pins(const WitSet *s) { return s ? s->pins : 0; }

WitSet *wit_set_with(WitSet *s, WitWhat what, const char *subject, const char *value, ConcolicLit kind, int taken,
                     int assumed, unsigned over) {
    WsLeaf *leaf = reclaim_malloc(sizeof *leaf);
    WsNode *root;
    WitSet *out;
    int grew = 0;
    const WsLeaf *was = NULL;

    CHECK(leaf, "witness_set: OOM growing a witness");
    DCHECK(subject != NULL && (what == WIT_PIN) == (value != NULL) && (what == WIT_PIN || !assumed),
           "a witness element states a pin with no value, a decision with one, or an assumed decision");
    DCHECK((what == WIT_PIN) == (over == 0) && over < 1u << CONCOLIC_OVER_COUNT,
           "a witness element states a pin over a population, or a decision over none of concolic.h's");
    leaf->refs = 0;
    leaf->e = (WitEntry){ what, reclaim_strdup(subject), value ? reclaim_strdup(value) : NULL, kind, taken,
                          assumed, over };
    CHECK(leaf->e.subject && (!value || leaf->e.value), "witness_set: OOM copying a witness element");
    leaf->key = ws_key_hash(&leaf->e);
    leaf->full = ws_full_hash(&leaf->e);
    root = ws_insert(s ? s->root : NULL, 0, leaf, &grew, &was);
    if (!root) {
        leaf->refs = 1;
        ws_leaf_unref(leaf);
        return wit_set_ref(s);
    }
    DCHECK(grew != (was != NULL), "a witness element was both added and replaced, or neither, by one insert");
    out = reclaim_malloc(sizeof *out);
    CHECK(out, "witness_set: OOM growing a witness");
    out->refs = 1;
    out->root = root;
    out->n = (s ? s->n : 0) + grew;
    out->pins = (s ? s->pins : 0) + (grew && what == WIT_PIN);
    out->digest = (s ? s->digest : 0) + leaf->full - (was ? was->full : 0);
    return out;
}

static int ws_node_equal(const WsNode *a, const WsNode *b, int depth) {
    uint64_t m;

    if (a == b) return 1;
    if (!a || !b || a->n != b->n) return 0;
    if (depth == WS_LEVELS) {
        for (int i = 0; i < a->n; i++) {
            int found = 0;

            for (int j = 0; !found && j < b->n; j++) found = ws_leaf_same(a->slot[i], b->slot[j]);
            if (!found) return 0;
        }
        return 1;
    }
    if (a->map != b->map || a->leaves != b->leaves) return 0;
    m = a->map;
    for (int i = 0; i < a->n; i++) {
        int bit = __builtin_ctzll(m);

        m &= m - 1;
        if ((a->leaves >> bit) & 1 ? !ws_leaf_same(a->slot[i], b->slot[i])
                                   : !ws_node_equal(a->slot[i], b->slot[i], depth + 1))
            return 0;
    }
    return 1;
}

int wit_set_equal(const WitSet *a, const WitSet *b) {
    if (a == b) return 1;
    if (wit_set_count(a) != wit_set_count(b)) return 0;
    if (!a || !b) return 1;   /* both empty */
    return a->digest == b->digest && ws_node_equal(a->root, b->root, 0);
}

static void ws_collect(const WsNode *nd, int depth, const WitEntry **out, int *k) {
    WsCursor cur = { nd->map };

    for (int i = 0; i < nd->n; i++) {
        if (ws_next_is_leaf(nd, depth, &cur)) out[(*k)++] = &((const WsLeaf *)nd->slot[i])->e;
        else ws_collect(nd->slot[i], depth + 1, out, k);
    }
}

static int ws_sort_cmp(const void *pa, const void *pb) {
    return wit_entry_cmp(*(const WitEntry *const *)pa, *(const WitEntry *const *)pb);
}

const WitEntry **wit_set_sorted(const WitSet *s, int *n) {
    const WitEntry **out;
    int k = 0;

    *n = wit_set_count(s);
    if (*n == 0) return NULL;
    out = reclaim_malloc((size_t)*n * sizeof *out);
    if (!out) return NULL;
    ws_collect(s->root, 0, out, &k);
    DCHECKF(k == *n, "a witness set counts %d elements and its nodes hold %d", *n, k);
    qsort(out, (size_t)k, sizeof *out, ws_sort_cmp);
    return out;
}

static void ws_collect_paged(const WsNode *nd, int depth, WitEntryPages *out, size_t *k) {
    WsCursor cur = { nd->map };

    for (int i = 0; i < nd->n; i++) {
        if (ws_next_is_leaf(nd, depth, &cur)) *WitEntryPages_at(out, (*k)++) = &((const WsLeaf *)nd->slot[i])->e;
        else ws_collect_paged(nd->slot[i], depth + 1, out, k);
    }
}

/* Heapsort's sift-down over slots [0, n): in place, so the sort asks for nothing past the pages it sorts. */
static void ws_sift_paged(WitEntryPages *a, size_t root, size_t n) {
    for (;;) {
        size_t c = 2 * root + 1;
        const WitEntry **pr, **pc, *t;

        if (c >= n) return;
        if (c + 1 < n && wit_entry_cmp(*WitEntryPages_at(a, c), *WitEntryPages_at(a, c + 1)) < 0) c++;
        pr = WitEntryPages_at(a, root);
        pc = WitEntryPages_at(a, c);
        if (wit_entry_cmp(*pr, *pc) >= 0) return;
        t = *pr; *pr = *pc; *pc = t;
        root = c;
    }
}

int wit_set_sorted_paged(const WitSet *s, WitEntryPages *out) {
    size_t n = (size_t)wit_set_count(s), k = 0;

    DCHECK(out->p.n == 0, "a witness set was listed into pages that already hold elements");
    if (n == 0) return 1;
    if (!WitEntryPages_grow(out, n)) return 0;
    ws_collect_paged(s->root, 0, out, &k);
    DCHECKF(k == n, "a witness set counts %zu elements and its nodes hold %zu", n, k);
    for (size_t i = n / 2; i-- > 0;) ws_sift_paged(out, i, n);
    for (size_t end = n; end-- > 1;) {
        const WitEntry **p0 = WitEntryPages_at(out, 0), **pe = WitEntryPages_at(out, end), *t = *p0;

        *p0 = *pe; *pe = t;
        ws_sift_paged(out, 0, end);
    }
    paged_seal(&out->p, n);   /* a grown array's made slots run to a leaf's end; its count is the set's */
    return 1;
}
