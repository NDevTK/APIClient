/* solver/assumption_log.c — see assumption_log.h. */
#include "solver/assumption_log.h"
#include "solver/paged.h"
#include "solver/reclaim.h"
#include "check.h"
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

/* A fact and a set, each with the next of its hash chain (0 for the end). */
typedef struct { WitEntry e; uint64_t hash; int next; } FactRow;
typedef struct { int from, fact, next; } SetRow;
PAGED_DEFINE(FactRows, FactRow)
PAGED_DEFINE(SetRows, SetRow)
PAGED_DEFINE(LogHeads, int)
static FactRows g_facts = { PAGED_INIT(FactRow, reclaim_calloc) };
static SetRows g_sets = { PAGED_INIT(SetRow, reclaim_calloc) };
static LogHeads g_fact_heads = { PAGED_INIT(int, reclaim_calloc) }, g_set_heads = { PAGED_INIT(int, reclaim_calloc) };
static int g_facts_n, g_sets_n;
static size_t g_fact_cap, g_set_cap;   /* powers of two, 0 before the first */

static uint64_t log_mix(uint64_t h, const void *p, size_t n) {
    const unsigned char *b = p;

    while (n--) h = (h ^ *b++) * 1099511628211ull;
    return h;
}
static uint64_t fact_hash(const WitEntry *e) {
    const int f[4] = { (int)e->what, (int)e->kind, e->taken, (int)e->over };
    uint64_t h = log_mix(14695981039346656037ull, f, sizeof f);

    h = log_mix(h, e->subject, strlen(e->subject) + 1);
    return e->value ? log_mix(h, e->value, strlen(e->value) + 1) : h;
}
static uint64_t set_hash(int from, int fact) {
    const int f[2] = { from, fact };

    return log_mix(14695981039346656037ull, f, sizeof f);
}
/* The multiply leaves its low bits the weakest, so a chain is chosen by the high ones folded in. */
static size_t log_slot(uint64_t h, size_t cap) { return (size_t)(h ^ (h >> 32)) & (cap - 1); }

/* `heads` holding none, made for twice `cap` chains (64 at first). */
static size_t heads_grow(LogHeads *heads, size_t cap) {
    cap = cap ? 2 * cap : 64;
    LogHeads_free(heads);
    *heads = (LogHeads){ PAGED_INIT(int, reclaim_calloc) };
    CHECK(LogHeads_grow(heads, cap), "assumption_log: OOM growing its table");
    return cap;
}

static int fact_intern(const WitEntry *e) {
    const uint64_t h = fact_hash(e);
    FactRow *r;

    for (int i = g_fact_cap ? *LogHeads_at(&g_fact_heads, log_slot(h, g_fact_cap)) : 0; i; i = r->next) {
        r = FactRows_at(&g_facts, (size_t)i - 1);
        if (r->hash == h && wit_entry_cmp(&r->e, e) == 0) return i;
    }
    CHECK(g_facts_n < INT32_MAX && FactRows_grow(&g_facts, (size_t)g_facts_n + 1), "assumption_log: OOM adding a fact");
    r = FactRows_at(&g_facts, (size_t)g_facts_n++);
    r->e = *e;
    r->e.subject = reclaim_strdup(e->subject);
    r->e.value = e->value ? reclaim_strdup(e->value) : NULL;
    CHECK(r->e.subject && (!e->value || r->e.value), "assumption_log: OOM copying a fact");
    r->hash = h;
    if ((size_t)g_facts_n > g_fact_cap) {
        g_fact_cap = heads_grow(&g_fact_heads, g_fact_cap);
        for (int i = 1; i <= g_facts_n; i++) {
            FactRow *x = FactRows_at(&g_facts, (size_t)i - 1);
            int *head = LogHeads_at(&g_fact_heads, log_slot(x->hash, g_fact_cap));

            x->next = *head;
            *head = i;
        }
    } else {
        int *head = LogHeads_at(&g_fact_heads, log_slot(h, g_fact_cap));

        r->next = *head;
        *head = g_facts_n;
    }
    return g_facts_n;
}

int assumption_log_extend(int from, const WitEntry *e) {
    int fact;
    uint64_t h;
    SetRow *r;

    DCHECKF(from >= 0 && from <= g_sets_n && e && e->subject,
            "an assumption was added to set %d of a log of %d, or with no subject", from, g_sets_n);
    fact = fact_intern(e);
    h = set_hash(from, fact);
    for (int i = g_set_cap ? *LogHeads_at(&g_set_heads, log_slot(h, g_set_cap)) : 0; i; i = r->next) {
        r = SetRows_at(&g_sets, (size_t)i - 1);
        if (r->from == from && r->fact == fact) return i;
    }
    CHECK(g_sets_n < INT32_MAX && SetRows_grow(&g_sets, (size_t)g_sets_n + 1), "assumption_log: OOM adding a set");
    r = SetRows_at(&g_sets, (size_t)g_sets_n++);
    *r = (SetRow){ from, fact, 0 };
    if ((size_t)g_sets_n > g_set_cap) {
        g_set_cap = heads_grow(&g_set_heads, g_set_cap);
        for (int i = 1; i <= g_sets_n; i++) {
            SetRow *x = SetRows_at(&g_sets, (size_t)i - 1);
            int *head = LogHeads_at(&g_set_heads, log_slot(set_hash(x->from, x->fact), g_set_cap));

            x->next = *head;
            *head = i;
        }
    } else {
        int *head = LogHeads_at(&g_set_heads, log_slot(h, g_set_cap));

        r->next = *head;
        *head = g_sets_n;
    }
    return g_sets_n;
}

int assumption_log_facts(void) { return g_facts_n; }
int assumption_log_sets(void) { return g_sets_n; }

const WitEntry *assumption_log_fact(int fact) {
    DCHECKF(fact > 0 && fact <= g_facts_n, "fact %d was read of a log of %d", fact, g_facts_n);
    return &FactRows_at(&g_facts, (size_t)fact - 1)->e;
}

AssumptionSet assumption_log_set(int set) {
    const SetRow *r;

    DCHECKF(set > 0 && set <= g_sets_n, "set %d was read of a log of %d", set, g_sets_n);
    r = SetRows_at(&g_sets, (size_t)set - 1);
    return (AssumptionSet){ r->from, r->fact };
}

void assumption_log_free(void) {
    for (int i = 1; i <= g_facts_n; i++) {
        FactRow *r = FactRows_at(&g_facts, (size_t)i - 1);

        free(r->e.subject);
        free(r->e.value);
    }
    FactRows_free(&g_facts);
    SetRows_free(&g_sets);
    LogHeads_free(&g_fact_heads);
    LogHeads_free(&g_set_heads);
    g_facts_n = g_sets_n = 0;
    g_fact_cap = g_set_cap = 0;
}
