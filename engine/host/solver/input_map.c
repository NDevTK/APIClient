/* solver/input_map.c — the text of an address component for the tests a path made of values computed from it (see
   input_map.h). */
#include <ctype.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "solver/input_map.h"
#include "solver/reclaim.h"

const char INPUT_PROBE[] =
    "1abcdefghijklmnopqrstuvwxyz=2&3=4&5=6&7,8,9,0;A;B;C/D/E/F:G:H|I|J-K-L.M.N_O_P~Q!R*S(T)U@V$WXYZ";

static char *own(const char *s)
{
    char *out = s ? reclaim_strdup(s) : NULL;

    CHECK(!s || out, "input map: OOM keeping a tested value");
    return out;
}

char *input_probe_read(char lead)
{
    const size_t first = lead != 0;
    char *read = reclaim_malloc(first + sizeof INPUT_PROBE);

    CHECK(read, "input map: OOM spelling the probe's read");
    read[0] = lead;
    memcpy(read + first, INPUT_PROBE, sizeof INPUT_PROBE);
    return read;
}

bool input_is_probe(const char *read) { return !strcmp(read, INPUT_PROBE) || (*read && !strcmp(read + 1, INPUT_PROBE)); }

void input_piece_own(InputPiece *p)
{
    const char **ne = p->f.n_not_equal ? reclaim_malloc((size_t)p->f.n_not_equal * sizeof *ne) : NULL;

    CHECK(ne || !p->f.n_not_equal, "input map: OOM keeping what a value was not");
    for (int i = 0; i < p->f.n_not_equal; i++) ne[i] = own(p->f.not_equal[i]);
    p->f.not_equal = ne;
    p->f.equals = own(p->f.equals);
}

static void ask_free(InputAsk *a)
{
    for (int k = 0; k < a->n; k++) {
        InputPiece *p = &a->p[k];

        for (int j = 0; j < p->f.n_not_equal; j++) free((char *)p->f.not_equal[j]);
        free((void *)p->f.not_equal);
        free((char *)p->f.equals);
        concolic_compose_free(p->compose);
        free(p->ident); free(p->composed);
    }
    free(a->p); free(a->base); free(a->src);
}

InputProbe *input_probe_new(void)
{
    InputProbe *p = reclaim_calloc(1, sizeof *p);

    CHECK(p, "input map: OOM beginning a probe");
    p->made.by = (HashIndex)HASH_INDEX_INIT;
    p->tested.by = (HashIndex)HASH_INDEX_INIT;
    return p;
}

void input_probe_add(InputProbe *p, InputAsk a)
{
    InputAsk *grown = reclaim_realloc(p->ask, (size_t)(p->n + 1) * sizeof *grown);

    CHECK(grown, "input map: OOM taking a component's tests");
    p->ask = grown;
    p->ask[p->n++] = a;
}

static void seen_free(InputSeenList *l)
{
    for (int i = 0; i < l->n; i++) { free(l->v[i].ident); free(l->v[i].text); free(l->v[i].held); free(l->v[i].base); }
    free(l->v);
    hash_index_free(&l->by);
    l->v = NULL;
    l->n = l->cap = 0;
}

void input_probe_settle(InputProbe *p)
{
    p->settled = true;
    seen_free(&p->made);
    seen_free(&p->tested);
}

void input_probe_free(InputProbe *p)
{
    if (!p) return;
    input_probe_settle(p);
    for (int i = 0; i < p->n; i++) ask_free(&p->ask[i]);
    free(p->ask);
    free(p);
}

static InputSeen *seen_of(const InputSeenList *l, const char *ident, uint64_t site)
{
    const uint64_t h = hash_mix(hash_mix_text(HASH_SEED, ident), &site, sizeof site);

    for (int i = hash_index_first(&l->by, h); i; i = hash_index_next(&l->by, i))
        if (l->v[i - 1].site == site && !strcmp(l->v[i - 1].ident, ident)) return &l->v[i - 1];
    return NULL;
}

/* The entry of `ident` at `site` (0 for a value computed), added where the list has none. */
static InputSeen *seen_entry(InputSeenList *l, const char *ident, uint64_t site)
{
    InputSeen *s = seen_of(l, ident, site);

    if (s) return s;
    if (l->n == l->cap) {
        l->cap = l->cap ? 2 * l->cap : 32;
        l->v = reclaim_realloc(l->v, (size_t)l->cap * sizeof *l->v);
        CHECK(l->v, "input map: OOM listing what a probe's run computed");
    }
    l->v[l->n++] = (InputSeen){ .ident = own(ident), .site = site };
    hash_index_add(&l->by, hash_mix(hash_mix_text(HASH_SEED, ident), &site, sizeof site));
    return &l->v[l->n - 1];
}

void input_probe_composed(InputProbe *p, const char *ident, const char *const *fields, int n)
{
    const char *best = NULL;
    char *held;
    InputSeen *s;

    if (p->settled) return;
    for (int i = 0; i < n; i++) {
        s = seen_of(&p->made, fields[i], 0);
        if (s && s->text && (!best || strlen(s->text) > strlen(best))) best = s->text;
    }
    if (!best) return;
    held = own(best);
    s = seen_entry(&p->made, ident, 0);
    free(s->held);
    s->held = held;
}

void input_probe_made(InputProbe *p, const char *ident, const char *text, double number)
{
    InputSeen *s;

    if (p->settled) return;
    s = seen_entry(&p->made, ident, 0);
    free(s->text);
    s->text = own(text);
    s->is_number = !text;
    s->number = number;
}

void input_probe_tested(InputProbe *p, const char *base, const char *ident, uint64_t site)
{
    const InputSeen *s = p->settled ? NULL : seen_of(&p->made, ident, 0);
    InputSeen *t;

    if (!s || (!s->text && !s->is_number)) return;
    t = seen_entry(&p->tested, ident, site);
    if (t->base) return;   /* the first of a loop's */
    t->base = own(base);
    t->text = own(s->text);
    t->held = own(s->held);
    t->is_number = s->is_number;
    t->number = s->number;
}

/* What a probe's run made of the value piece `q` of the component `base` tests: the value of that very identity, else the first
   one tested at the same place, since what a value is made of may depend on the path. NULL for none. */
static const InputSeen *seen_at(const InputProbe *p, const char *base, const InputPiece *q)
{
    const InputSeen *at = NULL;

    for (int i = 0; i < p->tested.n; i++) {
        const InputSeen *s = &p->tested.v[i];

        if (strcmp(s->base, base)) continue;
        if (!strcmp(s->ident, q->ident)) return s;
        if (!at && s->site == q->site) at = s;
    }
    return at;
}

/* The tests of one text the probe's run made: `text`, borrowed, and the facts over it. */
typedef struct { const char *text; InputFact *f; int n; } Group;
/* Units [i, j) of the component replaced by `by`, owned. */
typedef struct { size_t i, j; char *by; } Edit;
typedef struct {
    const char *read;   /* the component's read under the probe */
    char lead;
    Edit *e;
    int n;
    bool by_unit, whole;   /* a value takes units from here and there; what follows the last edit stays */
} Plan;

static bool same_unit(char a, char b) { return tolower((unsigned char)a) == tolower((unsigned char)b); }

/* The longest run of units of `t` that are neighbours in `read`, in its order (`dir` 1) or the other way (-1), holding a
   letter or digit, since a separator says no place: its start in each and its length, 0 for none. */
typedef struct { size_t t, at, n; int dir; } Run;
static Run longest_run(const char *t, const char *read)
{
    const size_t tn = strlen(t), rn = strlen(read);
    Run best = { 0, 0, 0, 1 };

    for (int dir = 1; dir >= -1; dir -= 2)
        for (size_t a = 0; a < tn; a++) {
            if (!isalnum((unsigned char)t[a])) continue;
            for (size_t p = 0; p < rn; p++) {
                size_t back = 0, on = 1;

                if (!same_unit(t[a], read[p])) continue;
                while (back < a && (dir > 0 ? back < p : p + back + 1 < rn) &&
                       same_unit(t[a - back - 1], read[dir > 0 ? p - back - 1 : p + back + 1]))
                    back++;
                while (a + on < tn && (dir > 0 ? p + on < rn : on <= p) && same_unit(t[a + on], read[dir > 0 ? p + on : p - on]))
                    on++;
                if (back + on > best.n)
                    best = (Run){ a - back, dir > 0 ? p - back : p + 1 - on, back + on, dir };
            }
            if (best.n == tn) return best;
        }
    return best;
}

static void plan_edit(Plan *p, size_t i, size_t j, char *by)
{
    Edit *e = reclaim_realloc(p->e, (size_t)(p->n + 1) * sizeof *e);
    int k = p->n;

    CHECK(e, "input map: OOM composing a component");
    p->e = e;
    for (; k > 0 && e[k - 1].i > i; k--) e[k] = e[k - 1];
    e[k] = (Edit){ i, j, by };
    p->n++;
}

static char *reversed(char *s)
{
    for (size_t i = 0, n = strlen(s); i < n / 2; i++) { char c = s[i]; s[i] = s[n - 1 - i]; s[n - 1 - i] = c; }
    return s;
}

/* Units [i, j) of the read with the plan's edits made, and with nothing after the last of them where `cut`. */
static char *plan_text(const Plan *p, size_t i, size_t j, bool cut)
{
    size_t need = j - i + 1, o = 0, at = i;
    char *out;

    for (int k = 0; k < p->n; k++) need += strlen(p->e[k].by);
    out = reclaim_malloc(need);
    CHECK(out, "input map: OOM composing a component");
    for (int k = 0; k < p->n; k++) {
        if (p->e[k].i < i || p->e[k].j > j) continue;
        memcpy(out + o, p->read + at, p->e[k].i - at);
        o += p->e[k].i - at;
        memcpy(out + o, p->e[k].by, strlen(p->e[k].by));
        o += strlen(p->e[k].by);
        at = p->e[k].j;
    }
    if (!cut || at == i) { memcpy(out + o, p->read + at, j - at); o += j - at; }
    out[o] = 0;
    return out;
}

/* `mid` between the units of `t` before and after its run. */
static char *around_run(const char *t, Run r, const char *mid)
{
    const size_t post = strlen(t) - r.t - r.n, n = strlen(mid);
    char *out = reclaim_malloc(r.t + n + post + 1);

    CHECK(out, "input map: OOM composing a tested value");
    memcpy(out, t, r.t);
    memcpy(out + r.t, mid, n);
    memcpy(out + r.t + n, t + r.t + r.n, post + 1);
    return out;
}

/* A value each of whose units is one of the component's or the page's own: the asked text unit by unit, each put where the
   probe says its place is. */
static bool plan_units(Plan *p, const Group *g)
{
    char *want = input_text_of(g->f, g->n, 0);
    const size_t n = strlen(g->text);
    bool ok = want && strlen(want) == n;

    for (size_t k = 0; ok && k < n; k++) {
        const char *at = strchr(p->read, g->text[k]);
        const size_t u = at ? (size_t)(at - p->read) : 0;
        bool taken = false;

        if (!at || strchr(at + 1, g->text[k])) { ok = want[k] == g->text[k]; continue; }
        for (int e = 0; e < p->n && ok; e++)
            if (p->e[e].i <= u && u < p->e[e].j) { taken = true; ok = p->e[e].j == u + 1 && p->e[e].by[0] == want[k]; }
        if (ok && !taken) {
            char one[2] = { want[k], 0 };

            plan_edit(p, u, u + 1, own(one));
        }
    }
    free(want);
    p->by_unit = true;
    return ok;
}

/* Puts what the facts of `g` ask into the plan; false where its value is no map of the component's units, or an edit made
   for another value stands against it. */
static bool plan_group(Plan *p, const Group *g)
{
    const Run r = longest_run(g->text, p->read);
    const size_t j = r.at + r.n;
    int inner = 0;
    char *want, *whole;
    bool ok;

    if (!r.n || (r.n == 1 && strlen(g->text) > 1)) return plan_units(p, g);
    for (int k = 0; k < p->n; k++) {
        if (p->e[k].j <= r.at || p->e[k].i >= j) continue;
        if (p->e[k].i < r.at || p->e[k].j > j) return false;
        inner++;
    }
    for (int cut = 1; inner && cut >= 0; cut--) {
        char *mid = plan_text(p, r.at, j, cut), *value = around_run(g->text, r, r.dir < 0 ? reversed(mid) : mid);

        ok = input_facts_hold(g->f, g->n, value);
        free(mid);
        free(value);
        if (ok) { p->whole |= !cut; return true; }
    }
    if (inner) return false;
    want = input_text_of(g->f, g->n, r.at == 0 && r.dir > 0 && !r.t ? p->lead : 0);
    if (!want) return false;
    if (strlen(want) >= strlen(g->text) - r.n && !strncmp(want, g->text, r.t) &&
        !strcmp(want + strlen(want) - (strlen(g->text) - r.t - r.n), g->text + r.t + r.n)) {
        memmove(want, want + r.t, strlen(want + r.t) + 1);
        want[strlen(want) - (strlen(g->text) - r.t - r.n)] = 0;
    } else {
        whole = around_run(g->text, r, want);
        ok = input_facts_hold(g->f, g->n, whole);
        free(whole);
        if (!ok) { free(want); return false; }
    }
    plan_edit(p, r.at, j, r.dir < 0 ? reversed(want) : want);
    return true;
}

/* The planned component: what follows the last edit is left out, and where every edit begins behind a separator the page only
   counted the separators before it, so a word between two of those keeps one unit. */
static char *plan_read(const Plan *p)
{
    const size_t n = strlen(p->read), first = p->lead != 0;
    char *out = plan_text(p, 0, n, !p->whole), *t = out + first;
    const char *s = out + first;
    char before = 0;
    bool counted = !p->by_unit && !p->whole;

    for (int k = 0; k < p->n; k++) counted = counted && p->e[k].i > first && !isalnum((unsigned char)p->read[p->e[k].i - 1]);
    if (!counted || p->n != 1) return out;
    for (const char *stop = out + p->e[0].i; s < stop; s++) {
        const char c = *s;

        if (!isalnum((unsigned char)c) || !isalnum((unsigned char)before)) *t++ = c;
        before = c;
    }
    memmove(t, s, strlen(s) + 1);
    return out;
}

static int group_cmp(const void *a, const void *b)
{
    const size_t x = strlen(((const Group *)a)->text), y = strlen(((const Group *)b)->text);

    return (x > y) - (x < y);
}

/* The component for the tests of `a`, or for those against the visit alone. */
static char *solve_tests(const InputProbe *pr, const InputAsk *a, const char *read, bool against)
{
    Group *g = reclaim_calloc((size_t)a->n, sizeof *g);
    InputFact *f = reclaim_malloc((size_t)a->n * (size_t)a->n * sizeof *f);
    Plan p = { .read = read, .lead = a->lead };
    char *out = NULL;
    int n = 0;
    bool ok = true, some = false;   /* `some`: a test against the visit is among them */

    CHECK(g && f, "input map: OOM grouping a component's tests");
    for (int k = 0; k < a->n && ok; k++) {
        const InputPiece *q = &a->p[k];
        const InputSeen *s = seen_at(pr, a->base, q);
        const char *text = s ? s->text ? s->text : s->held : NULL;
        InputFact fact = q->f;
        int at = 0;

        if (against && !q->against) continue;
        if (!text) continue;
        /* An arm the engine holds no domain fact of says nothing of the text. */
        if (!(ok = q->searched || fact.truth >= 0 || fact.equals || fact.n_not_equal || fact.has_lo || fact.has_hi)) break;
        some |= q->against;
        if (q->searched) {
            if (!q->composed) { ok = false; break; }
            fact.equals = q->composed;
        }
        if (s->text) fact.read = fact.has_lo || fact.has_hi ? INPUT_NUMBER : INPUT_TEXT;   /* §7.2.12 compares a String so */
        else fact.read = s->number == (double)strlen(text) ? INPUT_LENGTH : INPUT_NUMBER;
        while (at < n && strcmp(g[at].text, text)) at++;
        if (at == n) g[n++] = (Group){ text, f + (size_t)at * (size_t)a->n, 0 };
        g[at].f[g[at].n++] = fact;
    }
    ok = ok && some;
    qsort(g, (size_t)n, sizeof *g, group_cmp);
    for (int k = 0; k < n && ok; k++) ok = plan_group(&p, &g[k]);
    if (ok && p.n) out = plan_read(&p);
    for (int k = 0; k < p.n; k++) free(p.e[k].by);
    free(p.e);
    free(f);
    free(g);
    return out;
}

char *input_ask_solve(const InputProbe *p, const InputAsk *a)
{
    const size_t first = a->lead != 0;
    char *read = input_probe_read(a->lead), *out = solve_tests(p, a, read, false);

    if (!out) out = solve_tests(p, a, read, true);
    free(read);
    if (out && !out[first]) { free(out); return NULL; }   /* the empty component is the visit's own */
    return out;
}
