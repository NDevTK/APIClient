#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "core/wasm/module_decoder.h"
#include "solver/engine.h"
#include "core/frame/location_source.h"
#include "solver/solve.h"
#include "solver/recipe.h"
#include "fixture/refireact.h"

/* The re-fire-of-recorded-acts document's ask (fixture_ask_refireact): whether the person's click was relayed,
   solve_refire's answer (-1 before the ask), whether the finding's recipe holds the tool's activation and, after
   it, the person's click among its `A` entries, and whether it states no `Q` entry (each -1 before it is read). */
static int g_rfa_relayed, g_rfa_a = -1, g_rfa_acts = -1, g_rfa_unforced = -1;

/* The re-fire-of-recorded-acts document's host act, asked at rest once its search fired in `js`: the recipe's `A`
   entries read, and one re-fire under a session marker. */
static void fixture_ask_refireact(const char *js) {
    char hs[1024] = "";
    size_t len;
    char *text;
    const char *why = NULL, *rec, *at;
    size_t span;
    Recipe *r;

    if (g_rfa_a >= 0 || !s_rooted_source(js, "innerHTML", LOCATION_HASH_SRC, hs, sizeof hs) ||
        s_stage(js, "innerHTML", hs) != S_FIRED)
        return;
    /* The finding's own recipe: its record's, not another finding's that the result states first. */
    rec = s_record(js, "innerHTML", hs, &span);
    at = rec ? strstr(rec, "\"recipe\":\"") : NULL;
    text = at && at < rec + span ? rf_recipe_of(rec, &len) : NULL;
    r = text ? recipe_read(text, len, &why) : NULL;
    /* The three acts in order among the path's others: the tool's close requests are offered beside them. */
    g_rfa_acts = 0;
    g_rfa_unforced = r && r->nans == 0;
    for (int i = 0, met = 0; r && i < r->nact; i++) {
        static const struct { const char *by, *kind, *target; } want[] = {
            { "tool", "activation", "document" }, { "person", "press", "parse#4" }, { "person", "release", "parse#4" }
        };

        met += met < (int)COUNTOF(want) && !strcmp(r->act[i].by, want[met].by) &&
               !strcmp(r->act[i].kind, want[met].kind) && !strcmp(r->act[i].target, want[met].target);
        g_rfa_acts = met == (int)COUNTOF(want);
    }
    recipe_free(r);
    free(text);
    g_rfa_a = solve_refire(hs, "innerHTML", TF_REFIRE_A);
}

/* The document's host acts, at each consultation of its exploring session. */
static void refireact_consult(JSContext *ctx) {
    if (!tf_exploring()) return;
    if (!g_rfa_relayed) {
        static const char *const acts[] = { TF_REFIREACT_ACTS };

        for (size_t i = 0; i < COUNTOF(acts); i++) {
            const char *why = engine_person_act_relayed(acts[i]);

            DCHECKF(why == NULL, "the fixture's relayed act %zu was refused: %s", i, why ? why : "");
        }
        engine_person_world_ended();
        g_rfa_relayed = 1;
    }
    if (g_rfa_a < 0) {
        char *rj = tf_result_text(ctx);

        CHECK(rj, "the fixture could not render the result document the re-fire act reads");
        fixture_ask_refireact(rj);
        free(rj);
    }
}

/* Its exploring session re-executes a person's presented world. */
static void person_world_begin(void) {
    if (tf_exploring()) engine_replays_person();
}

/* The operation of HTML §6.4.1's sticky activation question (core/html/user_activation.c), which every key it forks
   under holds. */
#define RFA_STICKY_OP "sticky activation"

/* The rows of the `refireact` document (fixture/refireact.h): the finding fires after the tool's activation and the
   person's relayed click, its recipe states both as `A` entries and no forced arm though the exploring session forked
   the sticky question, and a re-fire of it, in this instance and in a fresh one, performs both from the recipe and
   fires on its path, the fresh one forking no sticky question. */
static void probes_refireact(const char *js, Probe *tab, int *n) {
    char hs[1024] = "";
    int hh = s_rooted_source(js, "innerHTML", LOCATION_HASH_SRC, hs, sizeof hs);
    const char *f_why = NULL, *a_why = NULL, *q_why = NULL, *r_why = NULL, *n_why = NULL,
               *wa = "postMessage(" TF_REFIRE_A ",", *wn = "postMessage(" TF_REFIRE_FRESH ",";
    int f_tt = 1, a_tt = 1, q_tt = 1, r_tt = 1, n_tt = 1;

    fold_row(&f_tt, &f_why, hh && s_stage(js, "innerHTML", hs) == S_FIRED,
             "NOT REACHED: no fired innerHTML PoC is rooted in location.hash, so the person's click never reached "
             "the write on an activated path");
    fold_row(&a_tt, &a_why, g_rfa_acts == 1,
             "the finding's recipe does not hold the tool's activation and, after it, the person's press and release "
             "on the button among its `A` entries");
    fold_row(&q_tt, &q_why, g_rfa_unforced == 1,
             "the finding's recipe states a forced arm: the sticky activation question its activation act entails "
             "was written as a `Q` entry");
    fold_row(&q_tt, &q_why, tf_fork_walk(js, RFA_STICKY_OP, NULL, 0) > 0,
             "the exploring session never forked the sticky activation question, so no activated arm was explored");
    fold_row(&r_tt, &r_why, g_rfa_a == 1, "a re-fire of the finding under a session marker was not queued");
    fold_row(&r_tt, &r_why, rf_record_has(js, TF_REFIRE_A, 0, wa) == 1 && rf_record_has(js, TF_REFIRE_A, 1, wa) == 1,
             "the re-fire of a recipe holding the activation and the click states no poc and attack carrying its "
             "own marker");
    fold_row(&r_tt, &r_why, !strstr(js, "\"diverged\":"),
             "the re-fire of a recipe holding the activation and the click diverged");
    fold_row(&n_tt, &n_why, rf_record_has(js, TF_REFIRE_FRESH, 0, wn) == 1 &&
                            rf_record_has(js, TF_REFIRE_FRESH, 1, wn) == 1,
             "the fresh instance's re-fire of a recipe holding the activation and the click states no poc and "
             "attack carrying its own marker");
    fold_row(&n_tt, &n_why, !strstr(js, "\"diverged\":"),
             "the fresh instance's re-fire of a recipe holding the activation and the click diverged");
    fold_row(&n_tt, &n_why, tf_fork_walk(js, RFA_STICKY_OP, NULL, 0) == 0,
             "the fresh instance's re-fire forked the sticky activation question, or states no fork census: the "
             "recipe's activation was not performed as HTML §6.4.2's notification before the page's read");
    const Probe rows[] = {
        { "rfa-fired", f_tt, "rfaOut", SESS_EXPLORE, f_why },
        { "rfa-recipe-acts", a_tt, "rfaOut", SESS_EXPLORE, a_why, .gate = "rfa-fired" },
        { "rfa-recipe-unforced", q_tt, "rfaOut", SESS_EXPLORE, q_why, .gate = "rfa-fired" },
        { "rfa-refired", r_tt, "rfaOut", SESS_EXPLORE, r_why, .gate = "rfa-recipe-acts" },
        { "rfa-fresh", n_tt, "rfaOut", SESS_REFIRE, n_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_refireact);
TF_HOST(refireact, .docs = TF_HOST_DOCS("refireact"), .begin = person_world_begin, .consult = refireact_consult);
