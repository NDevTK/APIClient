/* The acts a solving instance re-executes as recorded inputs. See act_replay.h. */
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/dom/document.h"
#include "core/dom/node.h"
#include "core/fetch/fetch.h"
#include "solver/act_replay.h"
#include "solver/flow.h"
#include "solver/reply_record.h"
#include "solver/solve.h"
#include "solver/world.h"

/* The acts relayed, in performed order, owned; whether this instance re-executes the person's world, and whether
   that world still runs. */
static RecipeAct *g_acts;
static int g_acts_n, g_acts_cap;
static bool g_replays, g_person_live;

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
    char *field[6];
    const char *p = record, *why;
    RecipeAct a;
    int n = 0;

    DCHECK(g_replays && g_person_live,
           "the person's act was relayed to an instance that does not re-execute the person's world, or after "
           "that world ended");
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
    why = recipe_act_refusal(&a, g_acts_n);
    if (why != NULL) {
        free(a.by); free(a.kind); free(a.doc); free(a.target); free(a.detail); free(a.after); free(a.readiness);
        return why;
    }
    if (g_acts_n == g_acts_cap) {
        int cap = g_acts_cap ? 2 * g_acts_cap : 4;
        RecipeAct *grown = realloc(g_acts, (size_t)cap * sizeof *grown);

        CHECK(grown != NULL, "act replay: OOM keeping a relayed act");
        g_acts = grown;
        g_acts_cap = cap;
    }
    g_acts[g_acts_n++] = a;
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
    *n = r ? r->nact : g_replays ? g_acts_n : 0;
    return r ? r->act : g_replays ? g_acts : NULL;
}

int act_replay_next(const Flow *f)
{
    bool all;
    int n = 0, total;

    (void)acts_of(f, &total, &all);
    if (all) n = f->recipe_acts_n;
    else
        for (int i = 0; i < f->recipe_acts_n; i++) n += !strcmp(f->recipe_acts[i].by, "person");
    DCHECKF(n <= total || all, "a path performed %d of the person's acts where %d were relayed", n, total);
    return n < total ? n : -1;
}

bool act_replay_follows_person(const Flow *f) { return g_replays && !solve_refire_recipe(f); }

bool act_replay_awaits_person(const Flow *f)
{
    return act_replay_person_live() && !solve_refire_recipe(f) && act_replay_next(f) < 0;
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

bool act_replay_input_consumed(JSContext *ctx, Flow *f, int k)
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
                                  body ? (size_t)(body - url) : strlen(url), body ? body + 1 : ""))
            f->act_seen_n++;
    }
    if (n > 0) f->act_seen_row = f->trail;
    free(rows);
    return f->act_seen_n > want;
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
