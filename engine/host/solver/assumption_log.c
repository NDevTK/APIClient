/* solver/assumption_log.c — see assumption_log.h. */
#include "solver/assumption_log.h"
#include "solver/hash_index.h"
#include "solver/paged.h"
#include "solver/reclaim.h"
#include "check.h"
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

/* A fact and a set, each with the number it is stated under, 0 while it is not. */
typedef struct { WitEntry e; int stated; } FactRow;
typedef struct { AssumptionSet s; int stated; } SetRow;
PAGED_DEFINE(FactRows, FactRow)
PAGED_DEFINE(SetRows, SetRow)
/* The facts and sets stated, each by its number in the log, in the order of the numbers they are stated under. */
PAGED_DEFINE(LogStated, int)
static FactRows g_facts = { PAGED_INIT(FactRow, reclaim_calloc) };
static SetRows g_sets = { PAGED_INIT(SetRow, reclaim_calloc) };
static HashIndex g_fact_index = HASH_INDEX_INIT, g_set_index = HASH_INDEX_INIT;
static LogStated g_facts_stated = { PAGED_INIT(int, reclaim_calloc) }, g_sets_stated = { PAGED_INIT(int, reclaim_calloc) };
static int g_facts_stated_n, g_sets_stated_n;

static uint64_t fact_hash(const WitEntry *e) {
    const int f[4] = { (int)e->what, (int)e->kind, e->taken, (int)e->over };
    uint64_t h = hash_mix_text(hash_mix(HASH_SEED, f, sizeof f), e->subject);

    return e->value ? hash_mix_text(h, e->value) : h;
}

static FactRow *fact_row(int fact) {
    DCHECKF(fact > 0 && fact <= g_fact_index.n, "fact %d was read of a log of %d", fact, g_fact_index.n);
    return FactRows_at(&g_facts, (size_t)fact - 1);
}
static SetRow *set_row(int set) {
    DCHECKF(set > 0 && set <= g_set_index.n, "set %d was read of a log of %d", set, g_set_index.n);
    return SetRows_at(&g_sets, (size_t)set - 1);
}

static int fact_intern(const WitEntry *e) {
    const uint64_t h = fact_hash(e);
    FactRow *r;
    int n;

    for (int i = hash_index_first(&g_fact_index, h); i; i = hash_index_next(&g_fact_index, i))
        if (wit_entry_cmp(&fact_row(i)->e, e) == 0) return i;
    n = hash_index_add(&g_fact_index, h);
    CHECK(FactRows_grow(&g_facts, (size_t)n), "assumption_log: OOM adding a fact");
    r = fact_row(n);
    r->e = *e;
    r->e.subject = reclaim_strdup(e->subject);
    r->e.value = e->value ? reclaim_strdup(e->value) : NULL;
    CHECK(r->e.subject && (!e->value || r->e.value), "assumption_log: OOM copying a fact");
    return n;
}

int assumption_log_extend(int from, const WitEntry *e) {
    AssumptionSet s = { from, 0 };
    uint64_t h;
    int n;

    DCHECKF(from >= 0 && from <= g_set_index.n && e && e->subject,
            "an assumption was added to set %d of a log of %d, or with no subject", from, g_set_index.n);
    s.fact = fact_intern(e);
    h = hash_mix(HASH_SEED, &s, sizeof s);
    for (int i = hash_index_first(&g_set_index, h); i; i = hash_index_next(&g_set_index, i))
        if (set_row(i)->s.from == s.from && set_row(i)->s.fact == s.fact) return i;
    n = hash_index_add(&g_set_index, h);
    CHECK(SetRows_grow(&g_sets, (size_t)n), "assumption_log: OOM adding a set");
    set_row(n)->s = s;
    return n;
}

const WitEntry *assumption_log_fact(int fact) { return &fact_row(fact)->e; }
AssumptionSet assumption_log_set(int set) { return set_row(set)->s; }

/* `row`, whose log number is `n`, stated under the next number of `stated`. */
static void log_state(LogStated *stated, int *stated_n, int n, int *row) {
    CHECK(LogStated_grow(stated, (size_t)*stated_n + 1), "assumption_log: OOM stating what a row names");
    *LogStated_at(stated, (size_t)*stated_n) = n;
    *row = ++*stated_n;
}

/* The sets `set` extends that are not stated yet are stated first, the farthest first, so a stated set's `from` is
   lower than its own number. Each set is stated once, so the walk is paid once a set. */
int assumption_log_state(int set) {
    int *todo = NULL, n = 0, cap = 0;

    for (int at = set; at && !set_row(at)->stated; at = set_row(at)->s.from) {
        if (n == cap) {
            cap = cap ? 2 * cap : 16;
            todo = reclaim_realloc(todo, (size_t)cap * sizeof *todo);
            CHECK(todo, "assumption_log: OOM stating what a row names");
        }
        todo[n++] = at;
    }
    while (n > 0) {
        SetRow *s = set_row(todo[--n]);
        FactRow *f = fact_row(s->s.fact);

        if (!f->stated) log_state(&g_facts_stated, &g_facts_stated_n, s->s.fact, &f->stated);
        log_state(&g_sets_stated, &g_sets_stated_n, todo[n], &s->stated);
    }
    free(todo);
    return set ? set_row(set)->stated : 0;
}

int assumption_log_facts_stated(void) { return g_facts_stated_n; }
int assumption_log_sets_stated(void) { return g_sets_stated_n; }

const WitEntry *assumption_log_stated_fact(int fact) {
    DCHECKF(fact > 0 && fact <= g_facts_stated_n, "stated fact %d was read of %d", fact, g_facts_stated_n);
    return assumption_log_fact(*LogStated_at(&g_facts_stated, (size_t)fact - 1));
}

AssumptionSet assumption_log_stated_set(int set) {
    AssumptionSet s;

    DCHECKF(set > 0 && set <= g_sets_stated_n, "stated set %d was read of %d", set, g_sets_stated_n);
    s = assumption_log_set(*LogStated_at(&g_sets_stated, (size_t)set - 1));
    return (AssumptionSet){ s.from ? set_row(s.from)->stated : 0, fact_row(s.fact)->stated };
}

void assumption_log_free(void) {
    for (int i = 1; i <= g_fact_index.n; i++) {
        free(fact_row(i)->e.subject);
        free(fact_row(i)->e.value);
    }
    FactRows_free(&g_facts);
    SetRows_free(&g_sets);
    LogStated_free(&g_facts_stated);
    LogStated_free(&g_sets_stated);
    hash_index_free(&g_fact_index);
    hash_index_free(&g_set_index);
    g_facts_stated_n = g_sets_stated_n = 0;
}
