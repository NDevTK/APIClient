/* The acts a solving instance re-executes as recorded inputs. See act_replay.h. */
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/dom/document.h"
#include "core/dom/node.h"
#include "core/fetch/fetch.h"
#include "solver/act_replay.h"
#include "solver/decide.h"
#include "solver/engine.h"
#include "solver/flow.h"
#include "solver/reply_record.h"
#include "solver/solve.h"
#include "solver/world.h"

/* The person's acts of one world, in performed order, owned, each beside the record it was relayed as. */
typedef struct { RecipeAct *a; char **text; int n, cap; } ActList;
/* List 0 is the one relayed to this instance; the rest are resumed parks', whose worlds ended with their session. */
static ActList *g_lists;
static int g_lists_n;
/* Whether this instance re-executes the person's world, and whether that world still runs. */
static bool g_replays, g_person_live;

/* The points one path took its acts at, each with its hold (flow.h). A path appends in place while its points are all of
   them, and takes a copy where another path sharing them went on. */
typedef struct { PathPoint at; ActHold hold; } ActPoint;
struct ActTakes { int refs, n, cap; ActPoint *at; };
/* The boundary act `k` of path `f` was let through at (act_replay_point_reached), which its performance logs: the
   point the performance itself has reached by then holds the act's own work. */
static struct { const Flow *f; int k; PathPoint at; } g_open;

/* Where path `f` stands: an arm owing its re-ask stands at that ask (flow.h's FLOW_REASK_COUNTERS), since what its
   clone re-dispatches in front of it is no work of its path. */
static PathPoint point_here(const Flow *f)
{
    if (f->pc.reask_slot != 0) return (PathPoint){ f->pc.reask_path, f->pc.reask_clock, decide_cursor() };
    return (PathPoint){ engine_path_coord(f), engine_reply_clock(f), decide_cursor() };
}

/* Whether a path at `here` has reached `at`. */
static bool point_reached(PathPoint here, PathPoint at)
{
    return here.work >= at.work && here.clock >= at.clock && here.cursor >= at.cursor;
}

static ActList *list_of(int list)
{
    if (g_lists_n == 0) {
        g_lists = calloc(1, sizeof *g_lists);
        CHECK(g_lists != NULL, "act replay: OOM opening the relayed acts");
        g_lists_n = 1;
    }
    DCHECKF(list >= 0 && list < g_lists_n, "list %d of the person's acts was asked of %d", list, g_lists_n);
    return &g_lists[list];
}

void act_replay_set_person(void)
{
    DCHECK(!g_replays, "an instance was said to re-execute the person's world twice");
    g_replays = g_person_live = true;
}

/* `s` copied, malloc'd. */
static char *own(const char *s, size_t n)
{
    char *out = malloc(n + 1);

    CHECK(out != NULL, "act replay: OOM keeping a relayed act");
    memcpy(out, s, n);
    out[n] = 0;
    return out;
}

const char *act_replay_add(const char *record)
{
    DCHECK(g_replays && g_person_live,
           "the person's act was relayed to an instance that does not re-execute the person's world, or after "
           "that world ended");
    return act_replay_list_add(0, record);
}

int act_replay_list_resumed(void)
{
    ActList *grown;

    (void)list_of(0);
    grown = realloc(g_lists, (size_t)(g_lists_n + 1) * sizeof *grown);
    CHECK(grown != NULL, "act replay: OOM opening a resumed park's acts");
    g_lists = grown;
    g_lists[g_lists_n] = (ActList){ 0 };
    return g_lists_n++;
}

int act_replay_list_n(int list) { return list_of(list)->n; }

const char *act_replay_list_text(int list, int i)
{
    const ActList *l = list_of(list);

    DCHECKF(i >= 0 && i < l->n, "act %d of a list of %d was asked", i, l->n);
    return l->text[i];
}

const char *act_replay_list_add(int list, const char *record)
{
    ActList *l = list_of(list);
    char *field[6];
    const char *p = record, *why;
    RecipeAct a;
    int n = 0;

    for (;;) {
        size_t len = strcspn(p, "\t");

        if (n == 6) {
            for (int i = 0; i < n; i++) free(field[i]);
            return "an act record of more than six fields";
        }
        field[n++] = own(p, len);
        if (!p[len]) break;
        p += len + 1;
    }
    if (n != 6) {
        for (int i = 0; i < n; i++) free(field[i]);
        return "an act record of fewer than six fields";
    }
    if (!field[4][0]) {
        for (int i = 0; i < n; i++) free(field[i]);
        return "an act record whose due point is empty, which `none` states";
    }
    if (!strcmp(field[4], "none")) field[4][0] = 0;
    a = (RecipeAct){ own("person", 6), field[0], field[1], field[2], field[3], field[4], field[5] };
    why = recipe_act_refusal(&a, l->n);
    if (why != NULL) {
        free(a.by); free(a.kind); free(a.doc); free(a.target); free(a.detail); free(a.after); free(a.readiness);
        return why;
    }
    if (l->n == l->cap) {
        int cap = l->cap ? 2 * l->cap : 4;
        RecipeAct *grown = realloc(l->a, (size_t)cap * sizeof *grown);
        char **texts = realloc(l->text, (size_t)cap * sizeof *texts);

        CHECK(grown != NULL && texts != NULL, "act replay: OOM keeping a relayed act");
        l->a = grown;
        l->text = texts;
        l->cap = cap;
    }
    l->text[l->n] = own(record, strlen(record));
    l->a[l->n++] = a;
    return NULL;
}

void act_replay_person_ended(void)
{
    DCHECK(g_replays && g_person_live,
           "the person's world was said to end to an instance that does not re-execute it, or twice");
    g_person_live = false;
}

bool act_replay_person_live(void) { return g_replays && g_person_live; }

/* The acts path `f` performs, `*n` of them, and whether every act its path records is one of them (a recipe's
   entries are the person's and the tool's; the relayed list is the person's alone); NULL with `*n` 0 for none. */
static const RecipeAct *acts_of(const Flow *f, int *n, bool *all)
{
    const Recipe *r = solve_refire_recipe(f);

    *all = r != NULL;
    if (r) {
        *n = r->nact;
        return r->act;
    }
    *n = list_of(f->person.list)->n;
    return list_of(f->person.list)->a;
}

int64_t act_replay_done(const Flow *f) { return solve_refire_recipe(f) ? f->recipe_acts_n : f->person.done; }

int act_replay_next(const Flow *f)
{
    bool all;
    int n, total;

    (void)acts_of(f, &total, &all);
    n = (int)act_replay_done(f);
    DCHECKF(n <= total || all, "a path performed %d of the person's acts where %d were relayed", n, total);
    return n < total ? n : -1;
}

void act_replay_took(Flow *f)
{
    PersonPath *p = &f->person;
    struct ActTakes *t = p->takes;
    PathPoint here = point_here(f);
    bool prompt;

    if (!engine_session_forks() || solve_refire_recipe(f)) return;
    DCHECKF(p->done < act_replay_list_n(p->list), "a path performed act %d of the person's %d", p->done,
            act_replay_list_n(p->list));
    /* An unload prompt is answered where the page reaches it, inside a task and past no boundary's gate. */
    prompt = !strcmp(list_of(p->list)->a[p->done].kind, "unload-prompt");
    DCHECKF(prompt || (g_open.f == f && g_open.k == p->done),
            "act %d of the person's was performed past no boundary that let it through", p->done);
    if (!prompt) here = g_open.at;
    if (p->done < p->n) {
        const PathPoint at = t->at[p->done].at;

        DCHECKF(prompt || !flow_in_prefix(f) ||
                    (at.work == here.work && at.clock == here.clock && at.cursor == here.cursor),
                "a rebuilt member performed the person's act %d at path work %lld, reply clock %lld, slot %d, where its "
                "path did at %lld, %lld, slot %d", p->done, (long long)here.work, (long long)here.clock, here.cursor,
                (long long)at.work, (long long)at.clock, at.cursor);
        p->done++;
        return;
    }
    /* The points after this path's own are those of a path that shared them and has ended. */
    if (t != NULL && t->refs == 1) t->n = p->n;
    if (t == NULL || t->n != p->n) {
        struct ActTakes *own_t = calloc(1, sizeof *own_t);

        CHECK(own_t != NULL, "act replay: OOM logging where a path performed an act");
        own_t->refs = 1;
        own_t->n = own_t->cap = p->n;
        own_t->at = p->n ? malloc((size_t)p->n * sizeof *own_t->at) : NULL;
        CHECK(!p->n || own_t->at != NULL, "act replay: OOM logging where a path performed an act");
        if (p->n) memcpy(own_t->at, t->at, (size_t)p->n * sizeof *own_t->at);
        if (t) t->refs--;   /* another path holds it, or it would be this path's to append to */
        DCHECK(t == NULL || t->refs > 0, "a path's logged acts ran past its own with no other path holding them");
        p->takes = t = own_t;
    }
    if (t->n == t->cap) {
        t->cap = t->cap ? 2 * t->cap : 4;
        t->at = realloc(t->at, (size_t)t->cap * sizeof *t->at);
        CHECK(t->at != NULL, "act replay: OOM logging where a path performed an act");
    }
    t->at[t->n++] = (ActPoint){ here, p->hold };
    p->hold = (ActHold){ 0 };
    p->n++;
    p->done++;
}

static bool input_landed(JSContext *ctx, Flow *f, int k);

/* Whether a path that logged `h` holds answers back at its point `here`, `landed` of them being on it. */
static bool hold_stands(const ActHold *h, uint32_t landed, PathPoint here)
{
    return h->landed != 0 && landed >= h->landed - 1 && point_reached(here, h->from) &&
           (h->until.work < 0 || !point_reached(here, h->until));
}

bool act_replay_holds_answers(JSContext *ctx, Flow *f)
{
    PersonPath *p = &f->person;
    const int k = act_replay_next(f);
    const PathPoint here = point_here(f);

    if (k < 0 || p->yielded == k + 1) return false;
    if (solve_refire_recipe(f)) return input_landed(ctx, f, k);
    if (k < p->n) return hold_stands(&p->takes->at[k].hold, f->answers_landed, here);
    if (flow_replays(f) || (p->hold.landed != 0 && p->hold.until.work >= 0))
        return hold_stands(&p->hold, f->answers_landed, here);
    if (!input_landed(ctx, f, k)) return false;
    if (p->hold.landed == 0)
        p->hold = (ActHold){ .landed = (int64_t)f->answers_landed + 1, .from = here, .until = { .work = -1 } };
    return true;
}

void act_replay_yield(Flow *f)
{
    PersonPath *p = &f->person;
    const int k = act_replay_next(f);
    const PathPoint here = point_here(f), from = (k < p->n ? p->takes->at[k].hold : p->hold).from;

    DCHECKF(solve_refire_recipe(f) || !flow_in_prefix(f),
            "a replay below its recorded coordinate rests holding answers back for act %d of the %d its path took, which "
            "its recorded path took, or gave the hold up for, before resting here: path work %lld of %lld, reply clock "
            "%lld, slot %d, held since %lld, %lld, slot %d", k, p->n, (long long)here.work,
            (long long)f->resume_pc.path_work, (long long)here.clock, here.cursor, (long long)from.work,
            (long long)from.clock, from.cursor);
    if (!solve_refire_recipe(f) && k >= p->n) p->hold.until = here;
    p->yielded = k + 1;
}

bool act_replay_logged(const Flow *f) { return !solve_refire_recipe(f) && f->person.done < f->person.n; }

bool act_replay_point_reached(const Flow *f, int k, bool resting)
{
    const PersonPath *p = &f->person;

    g_open.f = f;
    g_open.k = k;
    g_open.at = point_here(f);
    if (solve_refire_recipe(f)) return true;
    if (k >= p->n) return !flow_replays(f) || (resting && !flow_in_prefix(f));
    return point_reached(g_open.at, p->takes->at[k].at) || (resting && !flow_in_prefix(f));
}

void act_replay_path_share(PersonPath *dst, const PersonPath *src, int done)
{
    DCHECK(dst->takes == NULL && dst->n == 0 && dst->done == 0 && done <= src->n,
           "a path took another's performed acts over ones it holds, or performed more than it took");
    *dst = *src;
    dst->done = done;
    dst->yielded = 0;
    if (dst->takes) dst->takes->refs++;
}

void act_replay_path_release(PersonPath *p)
{
    struct ActTakes *t = p->takes;

    if (t && --t->refs == 0) {
        free(t->at);
        free(t);
    }
    *p = (PersonPath){ 0 };
}

void act_replay_route_owed(Flow *f, const PersonPath *route)
{
    const int done = f->person.done, yielded = f->person.yielded;

    DCHECKF(f->person.n <= route->n && (f->person.n == 0 || f->person.list == route->list),
            "a candidate's snapshot took %d of the person's acts where its route took %d of list %d", f->person.n,
            route->n, route->list);
    act_replay_path_release(&f->person);
    act_replay_path_share(&f->person, route, done);
    f->person.yielded = yielded;
}

bool act_replay_parked(const Flow *f) { return !solve_refire_recipe(f) && act_replay_list_n(f->person.list) > 0; }

PathPoint act_replay_point(const PersonPath *p, int i, ActHold *hold)
{
    DCHECKF(i >= 0 && i < p->n, "point %d of the %d a path took was asked", i, p->n);
    *hold = p->takes->at[i].hold;
    return p->takes->at[i].at;
}

void act_replay_path_resumed(Flow *f, int list, ActHold hold)
{
    DCHECK(f->person.takes == NULL && f->person.list == 0, "a resumed member's person path was stated twice");
    f->person.list = list;
    f->person.hold = hold;
    f->person.takes = calloc(1, sizeof *f->person.takes);
    CHECK(f->person.takes != NULL, "act replay: OOM resuming where a path performed the person's acts");
    f->person.takes->refs = 1;
}

void act_replay_point_resumed(Flow *f, PathPoint at, ActHold hold)
{
    struct ActTakes *t = f->person.takes;

    DCHECK(t != NULL && t->refs == 1 && f->person.done == 0, "a resumed point was appended to a path not resumed");
    t->at = realloc(t->at, (size_t)(t->n + 1) * sizeof *t->at);
    CHECK(t->at != NULL, "act replay: OOM resuming where a path performed the person's acts");
    t->at[t->n++] = (ActPoint){ at, hold };
    t->cap = t->n;
    f->person.n = t->n;
}

bool act_replay_follows_person(const Flow *f)
{
    int k;

    if (solve_refire_recipe(f)) return false;
    if (f->person.list == 0) return g_replays;
    return (k = act_replay_next(f)) >= 0 && !strcmp(act_replay_at(f, k)->kind, "unload-prompt");
}

bool act_replay_awaits_person(const Flow *f)
{
    return act_replay_person_live() && f->person.list == 0 && !solve_refire_recipe(f) && act_replay_next(f) < 0;
}

const RecipeAct *act_replay_at(const Flow *f, int k)
{
    bool all;
    int n;
    const RecipeAct *acts = acts_of(f, &n, &all);

    DCHECKF(k >= 0 && k < n, "act %d of the %d a path performs was asked", k, n);
    return &acts[k];
}

int act_replay_readiness_rank(const char *r)
{
    if (!strcmp(r, "loading")) return 0;
    if (!strcmp(r, "interactive")) return 1;
    DCHECKF(!strcmp(r, "complete"), "a readiness \"%s\" that is not one of HTML §3.1.5's three", r);
    return 2;
}

/* Whether reply record `id` is of the method, URL and body digest (hex, "" for none) an `after` names. */
static bool reply_is(uint64_t id, const char *method, size_t mn, const char *url, size_t un, const char *body)
{
    ReplyRecordKey k;
    char hex[2 * REPLY_BODY_DIGEST_LEN + 1] = "";

    reply_record_key(reply_record_by_id(id), &k);
    if (k.has_body)
        for (int b = 0; b < REPLY_BODY_DIGEST_LEN; b++) {
            static const char d[] = "0123456789abcdef";

            hex[2 * b] = d[k.body_digest[b] >> 4];
            hex[2 * b + 1] = d[k.body_digest[b] & 15];
        }
    return strlen(k.method) == mn && !memcmp(k.method, method, mn) && strlen(k.url) == un &&
           !memcmp(k.url, url, un) && !strcmp(hex, body);
}

/* Whether `f`'s path was answered the reply act `k`'s `after` names, and that answer landed; its park is then
   `act_seen_slot`. True where it names no reply. */
static bool input_landed(JSContext *ctx, Flow *f, int k)
{
    const RecipeAct *a = act_replay_at(f, k);
    const char *occ, *method, *url, *body;
    const ReplyTrailRow **rows = NULL;
    long want;
    int n = 0;

    if (a->after[0] != 'R') return true;
    /* `R <occurrence> <method> <url>[ <body digest>]`, which act_replay_add's grammar check admitted. */
    occ = a->after + 2;
    want = strtol(occ, NULL, 10);
    method = strchr(occ, ' ') + 1;
    url = strchr(method, ' ') + 1;
    body = strchr(url, ' ');
    if (f->act_seen_for != k + 1) {
        f->act_seen_row = NULL;
        f->act_seen_last = 0;
        f->act_seen_n = 0;
        f->act_seen_for = k + 1;
    }
    /* The rows added since the last ask, newest first; the trail only grows along a path. */
    for (const ReplyTrailRow *t = f->trail; t != f->act_seen_row; t = reply_trail_up(t)) {
        DCHECK(t != NULL, "a path's reply trail lost the row act replay last read — a rebuild resets the reading");
        rows = realloc(rows, (size_t)(n + 1) * sizeof *rows);
        CHECK(rows != NULL, "act replay: OOM reading a path's replies");
        rows[n++] = t;
    }
    /* In arrival order, consecutive rows of one record folded and replies this engine modelled skipped, as
       solve.c's trail_replies states a path's `R` entries. */
    for (int i = n - 1; i >= 0; i--) {
        uint64_t id = reply_trail_id(rows[i]);
        JSValue v;
        bool modelled;

        if ((f->act_seen_row != NULL || i < n - 1) && id == f->act_seen_last) continue;
        f->act_seen_last = id;
        v = reply_record_reply(ctx, reply_record_by_id(id));
        modelled = !JS_IsNull(v) && fetch_reply_unobserved(ctx, v);
        JS_FreeValue(ctx, v);
        if (!modelled && reply_is(id, method, (size_t)(url - 1 - method), url,
                                  body ? (size_t)(body - url) : strlen(url), body ? body + 1 : "") &&
            f->act_seen_n++ == want)
            f->act_seen_slot = reply_trail_slot(rows[i]);
    }
    if (n > 0) f->act_seen_row = f->trail;
    free(rows);
    return f->act_seen_n > want && !pending_slot_unlanded(f->pending, f->act_seen_slot);
}

bool act_replay_input_consumed(JSContext *ctx, Flow *f, int k)
{
    return input_landed(ctx, f, k) &&
           (act_replay_at(f, k)->after[0] != 'R' || !pending_slot_stands(f->pending, f->act_seen_slot));
}

bool act_replay_activation_due(JSContext *ctx, Flow *f)
{
    int k = act_replay_next(f);
    const RecipeAct *a;

    if (k < 0) return false;
    a = act_replay_at(f, k);
    return !strcmp(a->by, "tool") && !strcmp(a->kind, "activation") && !strcmp(a->target, "document") &&
           !strcmp(a->doc, world_doc_seed_path(document_doc(ctx))) && document_fully_active(ctx) &&
           act_replay_readiness_rank(document_readiness_of(node_of(document_object(ctx)))) >=
               act_replay_readiness_rank(a->readiness) &&
           act_replay_input_consumed(ctx, f, k);
}
