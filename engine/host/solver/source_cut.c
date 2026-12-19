/* Time-travel points before a source read (see source_cut.h). */
#include "solver/source_cut.h"
#include "solver/decide.h"    /* a delivery's arrival slot on the path */
#include "solver/reclaim.h"
#include "check.h"
#include <stdlib.h>
#include <string.h>

/* `standby` is the held member, NULL once shed; `srcs` the sources it stands before, owned. A cut with a standby is
   on the live list, which the shedding walks; a cut is freed when it has neither a standby nor a reference. */
struct SourceCut {
    uint64_t serial;   /* minted at the cut, never reused, so a written cut is named apart from a later one */
    Flow *standby;
    int refs;
    int served;   /* a search has held it (source_cut_hold_search) */
    char **srcs;
    int n;
    struct SourceCut *prev, *next;
};

/* A delivery log: records in delivery order, each with the sender origin the trusted zone stamped on it, its due
   point on the receiving flow's reply clock, its sender's point (the clock the edge accepted it at) and its
   occurrence, how many deliveries of the same record from the same origin the path made before it. */
struct SourceCutLog {
    char **rec, **org;
    int64_t *due, *sent;
    int *occ;
    int n;
};

static SourceCut *g_live;
static uint64_t g_cut_serials;
/* How many cuts on the live list nothing refers to: the pick asks for one every iteration, so the walk is paid only
   when there is one. */
static int g_dead_n;
static SourceCutCensus g_census;

static int strv_has(char *const *v, int n, const char *s) {
    for (int i = 0; i < n; i++)
        if (!strcmp(v[i], s)) return 1;
    return 0;
}

static void strv_push(char ***v, int *n, const char *s) {
    char **grown = reclaim_realloc(*v, (size_t)(*n + 1) * sizeof **v);

    CHECK(grown != NULL, "source_cut: OOM recording a source");
    *v = grown;
    (*v)[*n] = reclaim_strdup(s);
    CHECK((*v)[*n] != NULL, "source_cut: OOM recording a source");
    (*n)++;
}

static void strv_free(char ***v, int *n) {
    for (int i = 0; i < *n; i++) free((*v)[i]);
    free(*v);
    *v = NULL;
    *n = 0;
}

static struct SourceCutLog *log_new(void) {
    struct SourceCutLog *l = reclaim_calloc(1, sizeof *l);

    CHECK(l != NULL, "source_cut: OOM making a delivery log");
    return l;
}

static void log_push(struct SourceCutLog *l, const char *rec, const char *org, int64_t due, int64_t sent, int occ) {
    char **r = reclaim_realloc(l->rec, (size_t)(l->n + 1) * sizeof *r);
    char **o;
    int64_t *d, *p;
    int *c;

    DCHECK(rec != NULL && *rec && org != NULL && *org && due >= 0 && sent >= 0 && occ >= 0,
           "a delivery log entry was pushed with no record, no sender origin, or a negative due point, sender point "
           "or occurrence");
    CHECK(r != NULL, "source_cut: OOM growing a delivery log");
    l->rec = r;
    o = reclaim_realloc(l->org, (size_t)(l->n + 1) * sizeof *o);
    CHECK(o != NULL, "source_cut: OOM growing a delivery log");
    l->org = o;
    d = reclaim_realloc(l->due, (size_t)(l->n + 1) * sizeof *d);
    CHECK(d != NULL, "source_cut: OOM growing a delivery log");
    l->due = d;
    p = reclaim_realloc(l->sent, (size_t)(l->n + 1) * sizeof *p);
    CHECK(p != NULL, "source_cut: OOM growing a delivery log");
    l->sent = p;
    c = reclaim_realloc(l->occ, (size_t)(l->n + 1) * sizeof *c);
    CHECK(c != NULL, "source_cut: OOM growing a delivery log");
    l->occ = c;
    l->rec[l->n] = reclaim_strdup(rec);
    l->org[l->n] = reclaim_strdup(org);
    CHECK(l->rec[l->n] != NULL && l->org[l->n] != NULL, "source_cut: OOM recording a delivery");
    l->due[l->n] = due;
    l->sent[l->n] = sent;
    l->occ[l->n] = occ;
    l->n++;
}

static struct SourceCutLog *log_copy(const struct SourceCutLog *src, int from) {
    struct SourceCutLog *l = log_new();

    for (int i = from; src && i < src->n; i++) log_push(l, src->rec[i], src->org[i], src->due[i], src->sent[i], src->occ[i]);
    return l;
}

void source_cut_log_free(struct SourceCutLog *l) {
    if (!l) return;
    for (int i = 0; i < l->n; i++) { free(l->rec[i]); free(l->org[i]); }
    free(l->rec);
    free(l->org);
    free(l->due);
    free(l->sent);
    free(l->occ);
    free(l);
}

/* The arrival slot a routed record's take lands in (decide_arrival_landed): keyed by its sender origin, its text
   and its occurrence on the path, so the name holds no position and two deliveries of one message are two
   members. */
#define ROUTED_TAKEN "(a routed record was delivered — no predicate was asked)"
static uint64_t routed_what(const char *org, const char *rec, int occ) {
    uint64_t h = 14695981039346656037ULL;

    for (const unsigned char *p = (const unsigned char *)org; *p; p++) h = (h ^ *p) * 1099511628211ULL;
    h = (h ^ 0x1f) * 1099511628211ULL;
    for (const unsigned char *p = (const unsigned char *)rec; *p; p++) h = (h ^ *p) * 1099511628211ULL;
    h = (h ^ 0x1f) * 1099511628211ULL;
    for (int k = 0; k < 4; k++) h = (h ^ (uint8_t)((unsigned)occ >> (8 * k))) * 1099511628211ULL;
    return h;
}

static int log_occurrences(const struct SourceCutLog *l, const char *rec, const char *org) {
    int n = 0;

    for (int i = 0; l && i < l->n; i++) n += !strcmp(l->rec[i], rec) && !strcmp(l->org[i], org);
    return n;
}

uint64_t source_cut_routed_key(const Flow *f, const char *record, const char *origin) {
    return routed_what(origin, record, log_occurrences(f->deliv_log, record, origin));
}

void source_cut_note_delivery(const char *record, const char *origin, int64_t due, int64_t sent) {
    Flow *f = flow_running();
    int occ;

    DCHECK(f != NULL && record != NULL && *record, "a routed delivery was noted with no flow running or no record");
    occ = log_occurrences(f->deliv_log, record, origin);
    if (!f->deliv_log) f->deliv_log = log_new();
    log_push(f->deliv_log, record, origin, due, sent, occ);
    decide_arrival_landed(ROUTED_TAKEN, routed_what(origin, record, occ));
    /* A held record is delivered once: its entry is spent, and the rest keep delivery order. */
    for (int i = 0; f->hold_on && f->hold && i < f->hold->n; i++)
        if (!strcmp(f->hold->rec[i], record) && !strcmp(f->hold->org[i], origin) && f->hold->occ[i] == occ) {
            struct SourceCutLog *h = f->hold;

            free(h->rec[i]);
            free(h->org[i]);
            for (int k = i + 1; k < h->n; k++) {
                h->rec[k - 1] = h->rec[k]; h->org[k - 1] = h->org[k];
                h->due[k - 1] = h->due[k]; h->sent[k - 1] = h->sent[k]; h->occ[k - 1] = h->occ[k];
            }
            h->n--;
            g_census.holds_met++;
            break;
        }
}

struct SourceCutLog *source_cut_log_freeze(const Flow *f) {
    return log_copy(f->deliv_log, 0);
}

void source_cut_hold_install(Flow *arm, const Flow *standby, const struct SourceCutLog *log, int path_len) {
    int had = standby->deliv_log ? standby->deliv_log->n : 0;

    /* A snapshot of a stub's replay holds the stub's hold, which the fork copied onto the arm; the arm walks the
       frozen path instead, so the frozen log decides what it waits for. */
    DCHECK(arm->hold_on == standby->hold_on && source_cut_log_n(arm->hold) == source_cut_log_n(standby->hold) &&
               arm->hold_end == standby->hold_end,
           "an arm's delivery hold was installed twice, or over one its fork did not copy from the snapshot");
    DCHECK(log == NULL || log->n >= had,
           "a frozen path's delivery log is shorter than the snapshot's own history — the path extends the "
           "snapshot's history, so its log extends the snapshot's");
    for (int i = 0; log && i < had; i++)
        DCHECK(!strcmp(log->rec[i], standby->deliv_log->rec[i]) && log->occ[i] == standby->deliv_log->occ[i],
               "a frozen path's delivery log disagrees with the snapshot's history below the snapshot");
    source_cut_log_free(arm->hold);
    arm->hold = log_copy(log, had);
    arm->hold_end = path_len;
    arm->hold_on = 1;
}

int source_cut_delivery_ready(const Flow *f, const char *record, const char *origin) {
    DCHECK(f == flow_running(), "a delivery's readiness was asked of a flow that is not running — the record read "
                                "is the running flow's");
    /* A flow replaying a record it holds no frozen log for (a drive's or a sibling's prefix) takes the delivery
       where that record took it, and past the record's end once it holds none. */
    if (!f->hold_on)
        return !decide_arrival_ahead(ROUTED_TAKEN, routed_what(origin, record,
                                                               log_occurrences(f->deliv_log, record, origin)));
    /* The earliest held delivery of this record from this origin, whose slot names it by its occurrence. */
    for (int i = 0; f->hold && i < f->hold->n; i++)
        if (!strcmp(f->hold->rec[i], record) && !strcmp(f->hold->org[i], origin)) {
            DCHECK(f->hold->occ[i] == log_occurrences(f->deliv_log, record, origin),
                   "a held delivery's occurrence is not the count the replay's own log has reached — the hold and "
                   "the log are one path's deliveries in one order");
            return !decide_arrival_ahead(ROUTED_TAKEN, routed_what(origin, record, f->hold->occ[i]));
        }
    return decide_cursor() >= f->hold_end;
}

void source_read_note(const char *src) {
    Flow *f = flow_running();

    if (!f || !src || source_read_has(f, src)) return;
    strv_push(&f->src_read, &f->src_read_n, src);
}

int source_read_has(const Flow *f, const char *src) {
    return strv_has(f->src_read, f->src_read_n, src);
}

static int cut_covers(const SourceCut *c, const char *src) { return strv_has(c->srcs, c->n, src); }

SourceCut *source_cut_of(const Flow *f, const char *src) {
    for (int i = f->cuts_n - 1; i >= 0; i--)
        if (cut_covers(f->cuts[i], src)) return f->cuts[i];
    return NULL;
}

int source_cut_ask(const char *const *srcs, int n) {
    Flow *f = flow_running();

    DCHECK(n > 0 && srcs != NULL, "a read asked for a cut before no source");
    /* Only a member that can open a search wants a snapshot of its own history: a candidate delivers its source, a
       drive's searches stand on a chain of drives the cut cannot seat (solve.c's residual), and a standby never
       runs. A peer's operation or message held by this flow would be held by the standby too, which never answers
       or delivers it, so such a flow reads without a cut. A drive the cold tier rebuilt is no drive until its
       replay builds its first call (flow.h's `orphan_want`, `orphan_claim_at`): the prefix it replays is the
       page's own run, which read here with a cut, so it reads with one too. */
    if (!f || f->cand_src || f->standby_of || (f->orphan && !(f->orphan_want && f->orphan_claim_at == 0))) return 0;
    /* A rebuilt member below its parked coordinate re-executes reads its recording made: one the recording cut is
       covered by the cut the stub kept (source_cut_flow_cold), and one it read without a cut is read so again. A
       standby minted here would be an arm off the prefix, which only the recording's own decisions make. */
    if (flow_in_prefix(f)) {
        DCHECK(f->cut_due_n == 0, "a rebuilt member below its parked coordinate stands parked for a cut — its sale "
                                  "dropped the ask and its replay asks none");
        return 0;
    }
    /* A flow running another agent too resumes whichever agent the scheduler selects first, so a park for the
       window agent's read is not the next thing it does: it reads without a cut. */
    if (f->n_agents > 1) return 0;
    if (f->cut_due) {
        /* The machine was re-entered without the park this ask asked for: no snapshot was taken at this read, so
           none precedes it, and the lineage reads without one. */
        strv_free(&f->cut_due, &f->cut_due_n);
        g_census.unparked++;
        return 0;
    }
    /* A document a peer references takes cuts too: what the peer routes while a standby is held waits on the
       standby's queues for the arms forked off it (engine_route, engine_perform). */
    if (flow_deliver_pending(f) || flow_perform_pending(f) || flow_owes_answer(f)) return 0;
    for (int i = 0; i < n; i++)
        if (!source_read_has(f, srcs[i]) && !source_cut_of(f, srcs[i]) && !strv_has(f->cut_due, f->cut_due_n, srcs[i]))
            strv_push(&f->cut_due, &f->cut_due_n, srcs[i]);
    return f->cut_due_n > 0;
}

int source_cut_due(const Flow *f) { return f->cut_due_n > 0; }

void source_cut_leave(Flow *f, Flow *standby) {
    SourceCut *c;

    DCHECK(f != NULL && standby != NULL && f->cut_due_n > 0 && standby->standby_of == NULL,
           "a cut was made for a flow with no read parked on one, or over a member that is already a standby");
    c = reclaim_calloc(1, sizeof *c);
    CHECK(c != NULL, "source_cut: OOM making a cut");
    c->serial = ++g_cut_serials;
    c->standby = standby;
    c->srcs = f->cut_due;
    c->n = f->cut_due_n;
    f->cut_due = NULL;
    f->cut_due_n = 0;
    c->next = g_live;
    if (g_live) g_live->prev = c;
    g_live = c;
    standby->standby_of = c;
    /* The standby opens no search, so it holds no reference to the lineage's earlier cuts: one would keep each of
       them alive for as long as this one is. */
    for (int i = 0; i < standby->cuts_n; i++) source_cut_drop(standby->cuts[i]);
    free(standby->cuts);
    standby->cuts = NULL;
    standby->cuts_n = 0;
    flow_set_held(standby);
    /* The parent's reference; it performs the read once it resumes. */
    {
        SourceCut **grown = reclaim_realloc(f->cuts, (size_t)(f->cuts_n + 1) * sizeof *grown);

        CHECK(grown != NULL, "source_cut: OOM giving a lineage its cut");
        f->cuts = grown;
        f->cuts[f->cuts_n++] = c;
        c->refs = 1;
    }
    g_census.taken++;
    if (g_census.taken - g_census.shed > g_census.held_peak) g_census.held_peak = g_census.taken - g_census.shed;
}

void source_cut_fork(Flow *sib, const Flow *parent) {
    DCHECK(sib->src_read_n == 0 && sib->cuts_n == 0 && sib->cut_due_n == 0 && sib->standby_of == NULL,
           "a fork's arm already carried time-travel state before inheriting its parent's");
    for (int i = 0; i < parent->src_read_n; i++) strv_push(&sib->src_read, &sib->src_read_n, parent->src_read[i]);
    DCHECK(sib->deliv_log == NULL && sib->hold == NULL, "a fork's arm already carried a delivery log");
    if (parent->deliv_log) sib->deliv_log = log_copy(parent->deliv_log, 0);
    /* An arm of an arm replays the same frozen path, so it waits for the same deliveries. */
    if (parent->hold_on) {
        sib->hold = log_copy(parent->hold, 0);
        sib->hold_end = parent->hold_end;
        sib->hold_on = 1;
    }
    if (parent->cand_src || parent->standby_of || parent->cuts_n == 0) return;
    sib->cuts = reclaim_malloc((size_t)parent->cuts_n * sizeof *sib->cuts);
    CHECK(sib->cuts != NULL, "source_cut: OOM giving an arm its lineage's cuts");
    for (int i = 0; i < parent->cuts_n; i++) {
        sib->cuts[i] = parent->cuts[i];
        source_cut_hold(sib->cuts[i]);
    }
    sib->cuts_n = parent->cuts_n;
}

static void cut_unlink(SourceCut *c) {
    if (c->prev) c->prev->next = c->next;
    else g_live = c->next;
    if (c->next) c->next->prev = c->prev;
    c->prev = c->next = NULL;
}

static void cut_free(SourceCut *c) {
    DCHECK(c->refs == 0 && c->standby == NULL, "a cut was freed while a member or search still referred to it");
    strv_free(&c->srcs, &c->n);
    free(c);
}

void source_cut_flow_cold(Flow *f) {
    DCHECK(f->standby_of == NULL, "a held snapshot was sold — a standby is shed, never sold");
    strv_free(&f->cut_due, &f->cut_due_n);
}

void source_cut_flow_rebuild(Flow *f) {
    DCHECK(f->standby_of == NULL && f->cut_due_n == 0,
           "a rebuilt stub holds a snapshot's place or an ask its sale dropped (source_cut_flow_cold)");
    strv_free(&f->src_read, &f->src_read_n);
}

struct SourceCutLog *source_cut_rebuild_hold(Flow *f, int path_len) {
    struct SourceCutLog *log = f->deliv_log, *held;

    DCHECK(path_len >= 0 && (f->hold_on || (f->hold == NULL && f->hold_end == 0)),
           "a stub's deliveries were held for a replay of a negative length, or over a hold's log with no hold");
    if (!log) return NULL;
    f->deliv_log = NULL;
    /* The history's deliveries first, then what an arm's hold already waited for: the queue's own order. */
    held = log_copy(log, 0);
    for (int i = 0; f->hold && i < f->hold->n; i++) log_push(held, f->hold->rec[i], f->hold->org[i], f->hold->due[i], f->hold->sent[i],
                                                         f->hold->occ[i]);
    source_cut_log_free(f->hold);
    f->hold = held;
    if (!f->hold_on || f->hold_end < path_len) f->hold_end = path_len;
    f->hold_on = 1;
    return log;
}

void source_cut_flow_release(Flow *f) {
    strv_free(&f->src_read, &f->src_read_n);
    source_cut_log_free(f->deliv_log);
    f->deliv_log = NULL;
    source_cut_log_free(f->hold);
    f->hold = NULL;
    f->hold_on = 0;
    strv_free(&f->cut_due, &f->cut_due_n);
    for (int i = 0; i < f->cuts_n; i++) source_cut_drop(f->cuts[i]);
    free(f->cuts);
    f->cuts = NULL;
    f->cuts_n = 0;
    if (f->standby_of) {
        SourceCut *c = f->standby_of;

        DCHECK(c->standby == f, "a standby was released from a cut that names another member");
        f->standby_of = NULL;
        c->standby = NULL;
        cut_unlink(c);
        g_census.shed++;
        if (c->refs == 0) {
            g_dead_n--;
            cut_free(c);
        }
    }
}

void source_cut_hold(SourceCut *c) {
    DCHECK(c != NULL && c->refs > 0, "a cut was held that nothing refers to — it may already have been shed");
    c->refs++;
}

void source_cut_hold_search(SourceCut *c) {
    source_cut_hold(c);
    if (!c->served) g_census.served++;
    c->served = 1;
}

void source_cut_drop(SourceCut *c) {
    DCHECK(c != NULL && c->refs > 0, "a cut was dropped more times than it was held");
    if (--c->refs > 0) return;
    if (c->standby == NULL) cut_free(c);
    else g_dead_n++;
}

Flow *source_cut_standby(const SourceCut *c) { return c->standby; }

SourceCut *source_cut_rebuilt(char *const *srcs, int n, int served) {
    SourceCut *c = reclaim_calloc(1, sizeof *c);

    DCHECK(n > 0 && (served == 0 || served == 1), "a cut was rebuilt over no source, or with a served mark not a bit");
    CHECK(c != NULL, "source_cut: OOM rebuilding a cut");
    c->serial = ++g_cut_serials;
    c->refs = 1;
    c->served = served;
    for (int i = 0; i < n; i++) strv_push(&c->srcs, &c->n, srcs[i]);
    return c;
}

void source_cut_restore(Flow *f, char *const *read, int nr, SourceCut *const *cuts, int nc, char *const *due, int nd,
                        const char *const *log, const char *const *log_org, const int64_t *log_due,
                        const int64_t *log_sent, const int *log_occ, int nl, int hold_on, int hold_end,
                        const char *const *held, const char *const *held_org, const int64_t *held_due,
                        const int64_t *held_sent, const int *held_occ, int nh) {
    DCHECK(f->src_read_n == 0 && f->cuts_n == 0 && f->cut_due_n == 0 && f->deliv_log == NULL && f->hold == NULL &&
               !f->hold_on && f->standby_of == NULL,
           "a member's sources were restored over sources it already holds");
    DCHECK(hold_on || (hold_end == 0 && nh == 0), "a member's sources were restored with held deliveries and no hold");
    for (int i = 0; i < nr; i++) strv_push(&f->src_read, &f->src_read_n, read[i]);
    if (nc) {
        f->cuts = reclaim_malloc((size_t)nc * sizeof *f->cuts);
        CHECK(f->cuts != NULL, "source_cut: OOM restoring a member's cuts");
    }
    for (int i = 0; i < nc; i++) {
        source_cut_hold(cuts[i]);
        f->cuts[f->cuts_n++] = cuts[i];
    }
    for (int i = 0; i < nd; i++) strv_push(&f->cut_due, &f->cut_due_n, due[i]);
    if (nl) f->deliv_log = log_new();
    for (int i = 0; i < nl; i++) log_push(f->deliv_log, log[i], log_org[i], log_due[i], log_sent[i], log_occ[i]);
    f->hold_on = hold_on;
    f->hold_end = hold_end;
    if (nh) f->hold = log_new();
    for (int i = 0; i < nh; i++) log_push(f->hold, held[i], held_org[i], held_due[i], held_sent[i], held_occ[i]);
}

Flow *source_cut_next_shed(int all, const Flow *keep) {
    DCHECK(g_dead_n >= 0, "more cuts were counted as unreferenced than were ever dropped to zero");
    if (!all && g_dead_n == 0) return NULL;
    for (SourceCut *c = g_live; c; c = c->next)
        if ((all || c->refs == 0) && c->standby != keep) return c->standby;
    return NULL;
}

uint64_t source_cut_serial(const SourceCut *c) { return c->serial; }
int source_cut_served(const SourceCut *c) { return c->served; }
int source_cut_srcs(const SourceCut *c, char *const **srcs) { *srcs = c->srcs; return c->n; }
int source_cut_log_n(const struct SourceCutLog *l) { return l ? l->n : 0; }
const char *source_cut_log_rec(const struct SourceCutLog *l, int i)
{
    DCHECK(l != NULL && i >= 0 && i < l->n, "a delivery log entry was read outside the log");
    return l->rec[i];
}
int source_cut_log_occ(const struct SourceCutLog *l, int i)
{
    DCHECK(l != NULL && i >= 0 && i < l->n, "a delivery log entry was read outside the log");
    return l->occ[i];
}
const char *source_cut_log_org(const struct SourceCutLog *l, int i)
{
    DCHECK(l != NULL && i >= 0 && i < l->n, "a delivery log entry was read outside the log");
    return l->org[i];
}
int64_t source_cut_log_due(const struct SourceCutLog *l, int i)
{
    DCHECK(l != NULL && i >= 0 && i < l->n, "a delivery log entry was read outside the log");
    return l->due[i];
}
int64_t source_cut_log_sent(const struct SourceCutLog *l, int i)
{
    DCHECK(l != NULL && i >= 0 && i < l->n, "a delivery log entry was read outside the log");
    return l->sent[i];
}

void source_cut_count_arm(void) { g_census.arms++; }

SourceCutCensus source_cut_census(void) { return g_census; }
