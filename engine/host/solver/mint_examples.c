/* The examples a path minted under each identity (mint_examples.h says what the record checks and why). */
#include "solver/mint_examples.h"
#include "check.h"
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

/* One slot of a trie node: a leaf (the identity's digest, its example's digest and the example's printable
   prefix, for the assert's message) or, where `sub` is set, the subtrie of the keys sharing this slot's bits. */
typedef struct {
    uint64_t key, ex;
    MintExamples *sub;
    char spell[16];
} MxSlot;
/* A node holds a slot for each bit of `map`, in bit order. `refs` counts the parents and holders reaching it: a
   node reached once is the running path's own and is written in place, and a shared one is copied first. */
struct MintExamples {
    int refs;
    uint32_t map;
    MxSlot s[];
};

#define MX_BITS 5u
/* Two distinct 64-bit keys differ in some 5-bit level whose shift is at most 60. */
#define MX_SHIFT_MAX 60u

static MintExamples *g_mx;   /* the running path's record, one reference */

static int mx_count(uint32_t map) { return __builtin_popcount(map); }

static void mx_unref(MintExamples *n) {
    if (!n) return;
    DCHECK(n->refs > 0, "a mint-example trie node was released past its last reference");
    if (--n->refs > 0) return;
    for (int i = 0; i < mx_count(n->map); i++) mx_unref(n->s[i].sub);
    free(n);
}

/* `n` (the caller's reference, consumed) as a node only the caller reaches, with room for `grow` more slots. */
static MintExamples *mx_unshare(MintExamples *n, int grow) {
    int cnt = mx_count(n->map);
    MintExamples *c;

    if (n->refs == 1) {
        if (!grow) return n;
        c = realloc(n, sizeof *c + (size_t)(cnt + grow) * sizeof(MxSlot));
        CHECK(c, "mint_examples: OOM growing a trie node");
        return c;
    }
    c = malloc(sizeof *c + (size_t)(cnt + grow) * sizeof(MxSlot));
    CHECK(c, "mint_examples: OOM copying a shared trie node");
    c->refs = 1;
    c->map = n->map;
    memcpy(c->s, n->s, (size_t)cnt * sizeof(MxSlot));
    for (int i = 0; i < cnt; i++)
        if (c->s[i].sub) c->s[i].sub->refs++;
    n->refs--;   /* shared, so this is not its last reference */
    return c;
}

static const MxSlot *mx_find(const MintExamples *n, uint64_t key) {
    for (unsigned sh = 0; n; sh += MX_BITS) {
        uint32_t bit = 1u << ((key >> sh) & 31u);
        const MxSlot *s;

        DCHECK(sh <= MX_SHIFT_MAX, "a mint-example trie is deeper than a 64-bit key has levels");
        if (!(n->map & bit)) return NULL;
        s = &n->s[mx_count(n->map & (bit - 1u))];
        if (!s->sub) return s->key == key ? s : NULL;
        n = s->sub;
    }
    return NULL;
}

/* `n` (consumed; NULL for none) with `leaf` added at shift `sh`; `leaf->key` is absent from `n`. */
static MintExamples *mx_put(MintExamples *n, unsigned sh, const MxSlot *leaf) {
    uint32_t bit = 1u << ((leaf->key >> sh) & 31u);
    int i;

    DCHECK(sh <= MX_SHIFT_MAX, "two mint-example keys were found equal in every level and not equal");
    if (!n) {
        n = malloc(sizeof *n + sizeof(MxSlot));
        CHECK(n, "mint_examples: OOM allocating a trie node");
        n->refs = 1;
        n->map = bit;
        n->s[0] = *leaf;
        return n;
    }
    i = mx_count(n->map & (bit - 1u));
    if (!(n->map & bit)) {
        int cnt = mx_count(n->map);

        n = mx_unshare(n, 1);
        memmove(&n->s[i + 1], &n->s[i], (size_t)(cnt - i) * sizeof(MxSlot));
        n->s[i] = *leaf;
        n->map |= bit;
        return n;
    }
    n = mx_unshare(n, 0);
    if (n->s[i].sub) {
        n->s[i].sub = mx_put(n->s[i].sub, sh + MX_BITS, leaf);
        return n;
    }
    DCHECK(n->s[i].key != leaf->key, "a mint example was added under an identity the record already holds");
    {
        MintExamples *sub = mx_put(NULL, sh + MX_BITS, &n->s[i]);

        sub = mx_put(sub, sh + MX_BITS, leaf);
        memset(&n->s[i], 0, sizeof n->s[i]);
        n->s[i].sub = sub;
    }
    return n;
}

static uint64_t fnv64(uint64_t h, const void *p, size_t n) {
    const unsigned char *b = p;

    for (size_t i = 0; i < n; i++) { h ^= b[i]; h *= 1099511628211ull; }
    return h;
}
#define FNV64_OFFSET 14695981039346656037ull

static void spell_put(char spell[16], const char *s, size_t n) {
    size_t i;

    for (i = 0; i < n && i < 15; i++) spell[i] = (s[i] >= 0x20 && s[i] < 0x7f) ? s[i] : '.';
    spell[i] = '\0';
}

/* The digest of a primitive example, so two examples digest alike exactly when §7.2.9 SameValue ( x, y ) holds
   (up to a 64-bit collision): a type tag, then a Number's bits with every NaN one NaN and the two zeroes two,
   or a String's or a BigInt's §7.1.19 ToString ( arg ) bytes. Answers 0 for an example that is no primitive. */
static int example_digest(JSContext *ctx, JSValueConst v, uint64_t *out, char spell[16]) {
    char tag;
    uint64_t h;

    if (JS_IsBool(v) || JS_IsNull(v)) {
        const char *s = JS_IsNull(v) ? "null" : JS_ToBool(ctx, v) ? "true" : "false";

        tag = 'b';
        h = fnv64(fnv64(FNV64_OFFSET, &tag, 1), s, strlen(s));
        spell_put(spell, s, strlen(s));
    } else if (JS_IsNumber(v)) {
        double d;
        uint64_t bits;

        CHECK(JS_ToFloat64(ctx, &d, v) == 0, "mint_examples: a Number example did not convert to a double");
        if (isnan(d)) d = NAN;
        memcpy(&bits, &d, sizeof bits);
        tag = 'd';
        h = fnv64(fnv64(FNV64_OFFSET, &tag, 1), &bits, sizeof bits);
        {
            char t[32];
            int k = snprintf(t, sizeof t, "%.17g", d);

            spell_put(spell, t, (size_t)k);
        }
    } else if (JS_IsString(v) || JS_IsBigInt(v)) {
        size_t len;
        const char *s = JS_ToCStringLen(ctx, &len, v);

        CHECK(s, "mint_examples: OOM reading an example's bytes");
        tag = JS_IsString(v) ? 's' : 'g';
        h = fnv64(fnv64(FNV64_OFFSET, &tag, 1), s, len);
        spell_put(spell, s, len);
        JS_FreeCString(ctx, s);
    } else {
        return 0;
    }
    *out = h;
    return 1;
}

/* The assert's own frame, so a debugger can stop on every disagreement and return from it to read the next. It
   is kept from the optimizer (optnone) so its caller is not compiled as if it never returned. */
__attribute__((noinline, optnone)) static void mint_examples_disagree(const char *ident, const char *was, const char *now,
                                                            const char *file, int line) {
    DFAILF("%s:%d minted the identity %s with the example `%s`, and this path minted it before with `%s` — one "
           "identity names two values, so a branch over the second is decided by the first's answer. Build: the "
           "identity holds every operand the value is a function of, by value where the operation reads the "
           "operand's value", file, line, ident, now, was);
}

void mint_examples_note(JSContext *ctx, const char *ident, JSValueConst example, const char *file, int line) {
    MxSlot leaf;
    const MxSlot *was;

    DCHECK(ident != NULL, "a mint example was noted with no identity");
    memset(&leaf, 0, sizeof leaf);
    if (!example_digest(ctx, example, &leaf.ex, leaf.spell)) return;
    leaf.key = fnv64(FNV64_OFFSET, ident, strlen(ident));
    was = mx_find(g_mx, leaf.key);
    if (was) {
        if (was->ex != leaf.ex) mint_examples_disagree(ident, was->spell, leaf.spell, file, line);
        return;
    }
    g_mx = mx_put(g_mx, 0, &leaf);
}

__attribute__((noinline, optnone)) static void mint_types_disagree(const char *src, const char *was, unsigned now,
                                                         const char *file, int line) {
    DFAILF("%s:%d stated the type set 0x%x for a value that owns its source %s, and this path stated %s for that "
           "source before — one source holds two type sets, so a type facet filed over one value decides a branch "
           "over the other. Build: the mint states the set its algorithm fixes for the source, as its other reads "
           "do", file, line, now, src, was);
}

void mint_examples_note_types(const char *src, unsigned types, const char *file, int line) {
    static const char tag = '\001';   /* no identity holds it, so a type key is no example key */
    MxSlot leaf;
    const MxSlot *was;

    DCHECK(src != NULL && types != 0, "a source's type set was noted with no source or as the empty set");
    memset(&leaf, 0, sizeof leaf);
    leaf.key = fnv64(fnv64(FNV64_OFFSET, &tag, 1), src, strlen(src));
    leaf.ex = types;
    snprintf(leaf.spell, sizeof leaf.spell, "0x%x", types);
    was = mx_find(g_mx, leaf.key);
    if (was) {
        if (was->ex != leaf.ex) mint_types_disagree(src, was->spell, types, file, line);
        return;
    }
    g_mx = mx_put(g_mx, 0, &leaf);
}

MintExamples *mint_examples_take(void) {
    if (g_mx) g_mx->refs++;
    return g_mx;
}

void mint_examples_install(MintExamples *rec) {
    if (rec) rec->refs++;
    mx_unref(g_mx);
    g_mx = rec;
}

void mint_examples_clear(void) {
    mx_unref(g_mx);
    g_mx = NULL;
}

void mint_examples_release(MintExamples *rec) { mx_unref(rec); }
