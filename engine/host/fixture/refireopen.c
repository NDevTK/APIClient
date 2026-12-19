#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "core/wasm/module_decoder.h"
#include "core/frame/location_source.h"
#include "solver/solve.h"
#include "solver/recipe.h"

/* The re-fire-of-an-open document's ask (fixture_ask_refireopen): solve_refire's answer (-1 before the ask), and
   whether the finding's recipe holds the attacker's open as its one `A` entry (-1 before it is read). */
static int g_rfo_a = -1, g_rfo_open = -1;

/* The re-fire-of-an-open document's host act, asked at rest once its search fired in `js`: the recipe's `A` entries
   read, and one re-fire under a session marker. */
static void fixture_ask_refireopen(const char *js) {
    char hs[1024] = "";
    size_t len;
    char *text;
    const char *why = NULL, *rec, *at;
    size_t span;
    Recipe *r;

    if (g_rfo_a >= 0 || !s_rooted_source(js, "innerHTML", LOCATION_HASH_SRC, hs, sizeof hs) ||
        s_stage(js, "innerHTML", hs) != S_FIRED)
        return;
    /* The finding's own recipe: its record's, not another finding's that the result states first. */
    rec = s_record(js, "innerHTML", hs, &span);
    at = rec ? strstr(rec, "\"recipe\":\"") : NULL;
    text = at && at < rec + span ? rf_recipe_of(rec, &len) : NULL;
    r = text ? recipe_read(text, len, &why) : NULL;
    g_rfo_open = r && r->nact == 1 && !strcmp(r->act[0].by, "attacker") && !strcmp(r->act[0].kind, "open");
    recipe_free(r);
    free(text);
    g_rfo_a = solve_refire(hs, "innerHTML", TF_REFIRE_A);
}

/* The document's host acts, at each consultation of its exploring session. */
static void refireopen_consult(JSContext *ctx) {
    if (!tf_exploring()) return;
    if (g_rfo_a < 0) {
        char *rj = tf_result_text(ctx);

        CHECK(rj, "the fixture could not render the result document the re-fire act reads");
        fixture_ask_refireopen(rj);
        free(rj);
    }
}

/* The rows of the `refireopen` document (fixture/refireopen.h): the finding fires in the window the attacker opened
   again, its recipe states that open as an `A` entry, and a re-fire of it performs the open from the recipe and
   fires on its path. */
static void probes_refireopen(const char *js, Probe *tab, int *n) {
    char hs[1024] = "";
    int hh = s_rooted_source(js, "innerHTML", LOCATION_HASH_SRC, hs, sizeof hs);
    const char *f_why = NULL, *o_why = NULL, *r_why = NULL, *wa = "postMessage(" TF_REFIRE_A ",";
    int f_tt = 1, o_tt = 1, r_tt = 1;

    fold_row(&f_tt, &f_why, hh && s_stage(js, "innerHTML", hs) == S_FIRED,
             "NOT REACHED: no fired innerHTML PoC is rooted in location.hash, so no reopened load wrote the saved "
             "fragment");
    fold_row(&o_tt, &o_why, g_rfo_open == 1, "the finding's recipe does not hold the attacker's open as its `A` entry");
    fold_row(&r_tt, &r_why, g_rfo_a == 1, "a re-fire of the finding under a session marker was not queued");
    fold_row(&r_tt, &r_why, rf_record_has(js, TF_REFIRE_A, 0, wa) == 1 && rf_record_has(js, TF_REFIRE_A, 1, wa) == 1,
             "the re-fire of a recipe with an attacker's open states no poc and attack carrying its own marker");
    fold_row(&r_tt, &r_why, !strstr(js, "\"diverged\":"), "the re-fire of a recipe with an attacker's open diverged");
    const Probe rows[] = {
        { "rfo-fired", f_tt, "rfoOut", SESS_EXPLORE, f_why },
        { "rfo-recipe-open", o_tt, "rfoOut", SESS_EXPLORE, o_why, .gate = "rfo-fired" },
        { "rfo-refired", r_tt, "rfoOut", SESS_EXPLORE, r_why, .gate = "rfo-recipe-open" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_refireopen);
TF_HOST(refireopen, .docs = TF_HOST_DOCS("refireopen"), .consult = refireopen_consult);
