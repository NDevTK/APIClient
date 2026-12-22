/* Novelty against the product — see novelty.h. */
#include "solver/novelty.h"
#include "core/crypto/secure_hash.h"
#include "core/json_buf.h"
#include "solver/compose.h"
#include "solver/flow.h"
#include "check.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "solver/reclaim.h"
#include "solver/paged.h"

static const char *const novelty_kind_token[NOVELTY_KIND_N] = {
#define NOVELTY_KIND_TOKEN(id, token, use) [id] = token,
    NOVELTY_KINDS(NOVELTY_KIND_TOKEN)
#undef NOVELTY_KIND_TOKEN
};
static const NoveltyUse novelty_kind_use[NOVELTY_KIND_N] = {
#define NOVELTY_KIND_USE(id, token, use) [id] = use,
    NOVELTY_KINDS(NOVELTY_KIND_USE)
#undef NOVELTY_KIND_USE
};

/* One slot of the open-addressed set. `kind` is kept beside the digest only for the emitted line; the digest
   alone is the identity, since the kind's token is its second digested field. */
enum { SLOT_KNOWN = 1, SLOT_OWN = 2 };
typedef struct { NoveltyId id; uint8_t flags; uint8_t kind; uint32_t known_n, own_n; } NoveltySlot;

/* Linear probing at a load factor of at most one half, so a lookup is O(1) expected at any size; the slot index
   is the digest's low word, which is already uniform. Grown by doubling, never shrunk, released at the agent's
   release. */
/* Open-addressed by digest, held in a Paged array (solver/paged.h), so no growth asks for a block sized by the set. */
PAGED_DEFINE(NoveltySlots, NoveltySlot)
static NoveltySlots g_slots = { PAGED_INIT(NoveltySlot, reclaim_calloc) };
#define SLOT_AT(i) NoveltySlots_at(&g_slots, (size_t)(i))
static size_t g_cap, g_used;
static long g_known_n, g_own_n, g_own_known_n;
static long g_refused_texts;
static char *g_scope;
/* The credit census, per kind: an ask is one novelty_credit call, which is paid or known-unpaid. */
static long g_paid[NOVELTY_KIND_N], g_unpaid[NOVELTY_KIND_N];
/* The same paid credits for the instance's life, and the subset that landed on the flow holding the thread: what
   the pick ledger differences across a member's tenure (novelty.h's NoveltyCreditLife). Never reset, so a
   difference never spans a session's reset. */
static NoveltyCreditLife g_life[NOVELTY_KIND_N];
/* Every drive this instance explored, with the count it read at its seed and its completed units at its first
   dispatch. */
typedef struct { NoveltyId id; unsigned seen; int64_t visits; } NoveltyDrive;
PAGED_DEFINE(NoveltyDrives, NoveltyDrive)   /* in pages, as the set is */
static NoveltyDrives g_drives = { PAGED_INIT(NoveltyDrive, reclaim_calloc) };
#define DRIVE_AT(i) NoveltyDrives_at(&g_drives, (size_t)(i))
static long g_drives_n, g_drives_lowered;
static double g_landed;
/* The identities filed since the zone's take last reached the end (novelty_take), in filing order: a plain one
   once, a counted one once per drive. Emptied, keeping its pages, by the take that reaches the end. */
PAGED_DEFINE(NoveltyFiled, NoveltyId)
static NoveltyFiled g_filed = { PAGED_INIT(NoveltyId, reclaim_calloc) };
static size_t g_filed_n, g_filed_taken;

static void filed_push(NoveltyId id) {
    CHECK(NoveltyFiled_grow(&g_filed, g_filed_n + 1), "novelty: OOM recording an identity for the zone's take");
    *NoveltyFiled_at(&g_filed, g_filed_n++) = id;
}

static int id_eq(NoveltyId a, NoveltyId b) { return a.hi == b.hi && a.lo == b.lo; }

static NoveltySlot *slot_find(NoveltyId id) {
    size_t i;
    if (!g_cap) return NULL;
    for (i = (size_t)id.lo & (g_cap - 1);; i = (i + 1) & (g_cap - 1)) {
        if (!SLOT_AT(i)->flags) return SLOT_AT(i);
        if (id_eq(SLOT_AT(i)->id, id)) return SLOT_AT(i);
    }
}

static void set_grow(void) {
    NoveltySlots old = g_slots;
    size_t ocap = g_cap, i;
    g_cap = g_cap ? g_cap * 2 : 1024;
    g_slots = (NoveltySlots){ PAGED_INIT(NoveltySlot, reclaim_calloc) };
    CHECK(NoveltySlots_grow(&g_slots, g_cap),
          "novelty: OOM growing the identity set — a dropped set pays every known emission again");
    for (i = 0; i < ocap; i++) {
        const NoveltySlot *o = NoveltySlots_at(&old, i);
        if (o->flags) *slot_find(o->id) = *o;
    }
    NoveltySlots_free(&old);
}

/* The slot for `id`, claimed if it was empty. */
static NoveltySlot *slot_claim(NoveltyId id, NoveltyKind kind) {
    NoveltySlot *s;
    DCHECK(novelty_kind_use[kind] != NOVELTY_NAME, "an identity that only names a row was filed as an emission");
    if ((g_used + 1) * 2 > g_cap) set_grow();
    s = slot_find(id);
    if (!s->flags) { s->id = id; s->kind = (uint8_t)kind; g_used++; }
    /* One digest is one spelling, and the kind is its second field, so a digest filed under two kinds is two
       spellings colliding in 128 bits or a set line whose kind token was not the one it was digested under. */
    DCHECK(s->kind == (uint8_t)kind, "one identity digest was filed under two emission kinds");
    return s;
}

void novelty_set_scope(const char *scope) {
    DCHECK(scope && *scope, "an instance was given no novelty scope — every identity is qualified by its origin");
    DCHECK(!g_scope || !strcmp(g_scope, scope),
           "an instance's novelty scope changed within one agent — every identity filed so far names the old one");
    if (g_scope) return;
    g_scope = reclaim_strdup(scope);
    CHECK(g_scope, "novelty: OOM copying the scope");
}

static void hash_field(SecureHash *h, const char *s) {
    char len[24];
    size_t n = strlen(s);
    int w = snprintf(len, sizeof len, "%zu:", n);
    CHECK(w > 0 && (size_t)w < sizeof len, "novelty: a field length did not fit its prefix");
    secure_hash_update(h, (const uint8_t *)len, (size_t)w);
    secure_hash_update(h, (const uint8_t *)s, n);
}

NoveltyId novelty_id(NoveltyKind kind, const char *const *fields, int n) {
    SecureHash h;
    uint8_t d[32];
    NoveltyId id = { 0, 0 };
    DCHECK(kind >= 0 && kind < NOVELTY_KIND_N, "an identity was asked for an emission kind novelty.h does not list");
    DCHECK(g_scope != NULL, "an identity was asked before the instance's scope was set — main.c's qjs_init and "
                            "each fixture host set it beside endpoint_init");
    secure_hash_init(&h, SECURE_HASH_SHA256);
    hash_field(&h, NOVELTY_SPELLING);
    hash_field(&h, novelty_kind_token[kind]);
    hash_field(&h, g_scope);
    for (int i = 0; i < n; i++) {
        DCHECK(fields[i] != NULL, "an identity field is NULL — a kind's fields are its table's, all present");
        hash_field(&h, fields[i]);
    }
    secure_hash_finish(&h, d, sizeof d);
    for (int i = 0; i < 8; i++) { id.hi = id.hi << 8 | d[i]; id.lo = id.lo << 8 | d[8 + i]; }
    return id;
}

int novelty_note_at(NoveltyKind kind, NoveltyId id, const char *file, int line) {
    NoveltySlot *s = slot_claim(id, kind);
    DCHECKF(!(s->flags & SLOT_OWN),
            "%s:%d filed an identity this instance already emitted — the caller's own table answered \"new\" for "
            "it, so that table's identity and novelty_id's fields have parted", file, line);
    s->flags |= SLOT_OWN;
    g_own_n++;
    if (s->flags & SLOT_KNOWN) g_own_known_n++;
    filed_push(id);
    return !(s->flags & SLOT_KNOWN);
}

int novelty_file(NoveltyKind kind, NoveltyId id) {
    const NoveltySlot *s = g_cap ? slot_find(id) : NULL;

    return s && (s->flags & SLOT_OWN) ? 0 : novelty_note(kind, id);
}

void novelty_credit(NoveltyKind kind, int novel) {
    DCHECK(kind >= 0 && kind < NOVELTY_KIND_N && novelty_kind_use[kind] == NOVELTY_CREDIT,
           "a credit was asked for a kind novelty.h does not list as a credit kind");
    if (!novel) { g_unpaid[kind]++; return; }
    g_paid[kind]++;
    g_life[kind].paid++;
    {
        /* One credit event seen from both ledgers: the flow ledger's paid value moves by exactly what this site
           counts as landed. */
        double before = flow_credit_paid_value();
        int landed = flow_credit_emit(1.0);
        DCHECKF(flow_credit_paid_value() - before == (landed ? 1.0 : 0.0),
                "a novel credit moved the flow ledger's paid value by %g while flow_credit_emit answered %d — the "
                "Level-1 value and the ledger it is read beside counted one event two ways",
                flow_credit_paid_value() - before, landed);
        if (landed) g_landed += 1.0;
        if (landed) g_life[kind].landed++;
    }
}

NoveltyCreditLife novelty_credit_life(NoveltyKind kind) {
    DCHECK(kind >= 0 && kind < NOVELTY_KIND_N && novelty_kind_use[kind] == NOVELTY_CREDIT,
           "a credit count was asked for a kind novelty.h does not list as a credit kind");
    return g_life[kind];
}

const char *novelty_kind_name(NoveltyKind kind) {
    DCHECK(kind >= 0 && kind < NOVELTY_KIND_N, "a novelty kind's token was asked for a kind novelty.h does not list");
    return novelty_kind_token[kind];
}

int novelty_kind_is_credit(NoveltyKind kind) {
    DCHECK(kind >= 0 && kind < NOVELTY_KIND_N, "a novelty kind was asked about that novelty.h does not list");
    return novelty_kind_use[kind] == NOVELTY_CREDIT;
}

unsigned novelty_drive_seen(NoveltyId id) {
    const NoveltySlot *s = g_cap ? slot_find(id) : NULL;

    /* The product's drives (handed less this instance's own) and this instance's are disjoint, so their sum counts
       each drive once. */
    if (s == NULL || !s->flags) return 0;
    DCHECK(s->kind == NOVELTY_DRIVE, "a drive's identity was filed under another emission kind");
    return s->known_n + s->own_n;
}

void novelty_drive_explored(NoveltyId id, unsigned seen, int64_t visits) {
    NoveltySlot *s = slot_claim(id, NOVELTY_DRIVE);

    if (!(s->flags & SLOT_OWN)) {
        s->flags |= SLOT_OWN;
        g_own_n++;
        if (s->flags & SLOT_KNOWN) g_own_known_n++;
    }
    s->own_n++;
    filed_push(id);
    CHECK(NoveltyDrives_grow(&g_drives, (size_t)g_drives_n + 1), "novelty: OOM recording a drive");
    *DRIVE_AT(g_drives_n++) = (NoveltyDrive){ id, seen, visits };
    if (seen) g_drives_lowered++;
}
double novelty_landed_value(void) { return g_landed; }

static int hex_digit(int c) {
    return c >= '0' && c <= '9' ? c - '0' : c >= 'a' && c <= 'f' ? c - 'a' + 10 : -1;
}

/* One set line, `<token> <32 hex>`, of `n` bytes; asserted well-formed, since the zone stores only lines this
   file emitted. */
static void learn_line(const char *p, size_t n) {
    NoveltyId id = { 0, 0 };
    NoveltySlot *s;
    int kind = -1;
    unsigned long count = 0;
    for (int k = 0; k < NOVELTY_KIND_N; k++) {
        size_t t = strlen(novelty_kind_token[k]);
        if (n >= t + 33 && !strncmp(p, novelty_kind_token[k], t) && p[t] == ' ') { kind = k; break; }
    }
    if (kind >= 0) {
        size_t t = strlen(novelty_kind_token[kind]);
        if (novelty_kind_use[kind] == NOVELTY_COUNTED) {
            /* A counted line is `<token> <32 hex> <count>`, the count a positive decimal. */
            char *end = NULL;
            int ok = n > t + 34 && p[t + 33] == ' ' && p[t + 34] >= '1' && p[t + 34] <= '9';
            if (ok) count = strtoul(p + t + 34, &end, 10);
            ok = ok && end == p + n && count <= UINT32_MAX;
            DCHECKF(ok, "a counted known-identity line carries no count after its digest: [%.*s]", (int)n, p);
            if (!ok) return;
        } else if (n != t + 33) {
            kind = -1;
        }
        if (kind >= 0) p += t + 1;
    }
    DCHECKF(kind >= 0, "a known-identity line names no emission kind novelty.h lists, or is not 32 hex digits: "
                       "[%.*s]", (int)n, p);
    if (kind < 0) return;
    for (int i = 0; i < 32; i++) {
        int v = hex_digit((unsigned char)p[i]);
        DCHECK(v >= 0, "a known-identity line's digest is not lowercase hex — novelty_json writes it that way");
        if (v < 0) return;
        if (i < 16) id.hi = id.hi << 4 | (uint64_t)v; else id.lo = id.lo << 4 | (uint64_t)v;
    }
    s = slot_claim(id, (NoveltyKind)kind);
    if (count > s->known_n) s->known_n = (uint32_t)count;
    if (s->flags & SLOT_KNOWN) return;
    s->flags |= SLOT_KNOWN;
    g_known_n++;
    if (s->flags & SLOT_OWN) g_own_known_n++;
}

void novelty_learn(const char *text) {
    const char *p = text, *nl;
    size_t sp = strlen(NOVELTY_SPELLING);
    DCHECK(text != NULL, "the zone handed no known-identity text");
    /* The spelling line is the zone's record of which build emitted these lines. A set under another spelling is
       a persisted set from another build: its digests match nothing, so it is refused whole, and counted. */
    if (strncmp(p, NOVELTY_SPELLING, sp) || p[sp] != '\n') { g_refused_texts++; return; }
    for (p += sp + 1; *p; p = nl + 1) {
        nl = strchr(p, '\n');
        DCHECK(nl != NULL, "a known-identity text does not end its last line — each line is newline-terminated");
        if (!nl) return;
        learn_line(p, (size_t)(nl - p));
    }
}

/* The set line of own slot `s` into `line`, without its newline: a counted one with this instance's own count.
   Answers its length. */
int novelty_id_spell(char *out, size_t n, NoveltyKind kind, NoveltyId id) {
    int w;
    DCHECK(kind >= 0 && kind < NOVELTY_KIND_N, "an identity was spelled under a kind novelty.h does not list");
    w = snprintf(out, n, "%s %016llx%016llx", novelty_kind_token[kind], (unsigned long long)id.hi,
                 (unsigned long long)id.lo);
    CHECK(w > 0 && (size_t)w < n, "novelty: an identity's spelling did not fit its buffer");
    return w;
}

static int own_line(char *line, size_t n, const NoveltySlot *s) {
    int w = novelty_id_spell(line, n, (NoveltyKind)s->kind, s->id);
    if (novelty_kind_use[s->kind] == NOVELTY_COUNTED) {
        int c = snprintf(line + w, n - (size_t)w, " %u", s->own_n);
        CHECK(c > 0 && (size_t)c < n - (size_t)w, "novelty: an identity line did not fit its buffer");
        w += c;
    }
    return w;
}

const char *novelty_take(void) {
    static char page[4096];
    size_t n;

    if (g_filed_taken == g_filed_n) {
        g_filed_n = g_filed_taken = 0;
        return "";
    }
    n = (size_t)snprintf(page, sizeof page, "%s\n", NOVELTY_SPELLING);
    while (g_filed_taken < g_filed_n) {
        char line[64];
        const NoveltySlot *s = slot_find(*NoveltyFiled_at(&g_filed, g_filed_taken));
        int w;
        DCHECK(s && (s->flags & SLOT_OWN), "an identity the take lists is not one this instance filed");
        w = own_line(line, sizeof line, s);
        if (n + (size_t)w + 2 > sizeof page) break;
        memcpy(page + n, line, (size_t)w);
        n += (size_t)w;
        page[n++] = '\n';
        g_filed_taken++;
    }
    page[n] = 0;
    return page;
}

/* A count, as a JSON number. */
static void json_long(JsonBuf *b, long v) {
    char num[24];
    int w = snprintf(num, sizeof num, "%ld", v);
    CHECK(w > 0 && (size_t)w < sizeof num, "novelty: a census figure did not fit its buffer");
    json_buf_raw(b, num);
}

/* A weighted value, exact: %.17g round-trips a double, so the zone reads the number the account states. */
static void json_value(JsonBuf *b, double v) {
    char num[32];
    int w = snprintf(num, sizeof num, "%.17g", v);
    CHECK(w > 0 && (size_t)w < sizeof num, "novelty: a value did not fit its buffer");
    json_buf_raw(b, num);
}

int novelty_json(JsonBuf *b) {
    long asks = 0, paid = 0, wrote = 0;
    json_buf_raw(b, "{"); json_buf_key(b, "spelling"); json_buf_str(b, NOVELTY_SPELLING);
    json_buf_raw(b, ","); json_buf_key(b, "scope");
    if (g_scope) json_buf_str(b, g_scope); else json_buf_raw(b, "null");
    json_buf_raw(b, ","); json_buf_key(b, "kinds"); json_buf_raw(b, "[");
    for (int k = 0; k < NOVELTY_KIND_N; k++) {
        if (novelty_kind_use[k] != NOVELTY_CREDIT) continue;
        if (b->n && json_buf_last(b) != '[') json_buf_raw(b, ",");
        json_buf_raw(b, "{"); json_buf_key(b, "kind"); json_buf_str(b, novelty_kind_token[k]);
        json_buf_raw(b, ","); json_buf_key(b, "asks"); json_long(b, g_paid[k] + g_unpaid[k]);
        json_buf_raw(b, ","); json_buf_key(b, "paid"); json_long(b, g_paid[k]);
        json_buf_raw(b, ","); json_buf_key(b, "knownUnpaid"); json_long(b, g_unpaid[k]);
        json_buf_raw(b, "}");
        asks += g_paid[k] + g_unpaid[k];
        paid += g_paid[k];
    }
    json_buf_raw(b, "],"); json_buf_key(b, "asks"); json_long(b, asks);
    json_buf_raw(b, ","); json_buf_key(b, "paid"); json_long(b, paid);
    json_buf_raw(b, ","); json_buf_key(b, "landed"); json_value(b, g_landed);
    json_buf_raw(b, ","); json_buf_key(b, "known"); json_long(b, g_known_n);
    json_buf_raw(b, ","); json_buf_key(b, "own"); json_long(b, g_own_n);
    json_buf_raw(b, ","); json_buf_key(b, "ownKnown"); json_long(b, g_own_known_n);
    json_buf_raw(b, ","); json_buf_key(b, "refusedTexts"); json_long(b, g_refused_texts);
    /* Every identity this instance filed, known ones included: the zone's union is idempotent, and a known line
       is what says this instance reached it too. */
    json_buf_raw(b, ","); json_buf_key(b, "identities"); json_buf_raw(b, "[");
    for (size_t i = 0; i < g_cap; i++) {
        char line[64];
        if (!(SLOT_AT(i)->flags & SLOT_OWN)) continue;
        own_line(line, sizeof line, SLOT_AT(i));
        if (wrote++) json_buf_raw(b, ",");
        json_buf_str(b, line);
    }
    DCHECK(wrote == g_own_n, "the identity set's own flags do not number the identities this instance filed");
    json_buf_raw(b, "],"); json_buf_key(b, "drives"); json_buf_raw(b, "{");
    json_buf_key(b, "seeded"); json_long(b, g_drives_n);
    json_buf_raw(b, ","); json_buf_key(b, "lowered"); json_long(b, g_drives_lowered);
    json_buf_raw(b, ","); json_buf_key(b, "list"); json_buf_raw(b, "[");
    for (long i = 0; i < g_drives_n; i++) {
        char line[NOVELTY_ID_TEXT];
        novelty_id_spell(line, sizeof line, NOVELTY_DRIVE, DRIVE_AT(i)->id);
        if (i) json_buf_raw(b, ",");
        json_buf_raw(b, "{"); json_buf_key(b, "identity"); json_buf_str(b, line);
        json_buf_raw(b, ","); json_buf_key(b, "seen"); json_long(b, (long)DRIVE_AT(i)->seen);
        json_buf_raw(b, ","); json_buf_key(b, "visits"); json_long(b, (long)DRIVE_AT(i)->visits);
        json_buf_raw(b, "}");
    }
    json_buf_raw(b, "]}}");
    return !b->lost;
}

void novelty_free(void) {
    NoveltySlots_free(&g_slots); g_cap = g_used = 0;
    g_known_n = g_own_n = g_own_known_n = g_refused_texts = 0;
    free(g_scope); g_scope = NULL;
    memset(g_paid, 0, sizeof g_paid);
    memset(g_unpaid, 0, sizeof g_unpaid);
    NoveltyDrives_free(&g_drives); g_drives_n = g_drives_lowered = 0;
    NoveltyFiled_free(&g_filed); g_filed_n = g_filed_taken = 0;
    g_landed = 0.0;
}
