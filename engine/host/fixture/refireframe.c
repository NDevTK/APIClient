#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "core/wasm/module_decoder.h"
#include "core/frame/location_source.h"
#include "solver/solve.h"
#include "solver/recipe.h"

/* The re-fire-past-a-frame document's ask (fixture_ask_refireframe): solve_refire's answer, -1 before the ask, and
   how many `R` entries of the finding's recipe name the frame's document load, -1 before it is read. */
static int g_rff_a = -1, g_rff_replies = -1;

/* The re-fire-past-a-frame document's host act, asked at rest once its search fired in `js`: the recipe's `R`
   entries for the frame's `navigate` request counted, and one re-fire under a session marker. */
static void fixture_ask_refireframe(const char *js) {
    char hs[1024] = "";
    size_t len;
    char *text;
    const char *why = NULL;
    Recipe *r;

    if (g_rff_a >= 0 || !s_rooted_source(js, "innerHTML", LOCATION_HASH_SRC, hs, sizeof hs) ||
        s_stage(js, "innerHTML", hs) != S_FIRED)
        return;
    text = rf_recipe_of(js, &len);
    r = text ? recipe_read(text, len, &why) : NULL;
    g_rff_replies = 0;
    for (int i = 0; r && i < r->nreply; i++)
        g_rff_replies += !strcmp(r->reply[i].url, "https://x.test/rfframe.html") &&
                         !strcmp(r->reply[i].mode, "navigate") && r->reply[i].status == 200 &&
                         !strcmp(r->reply[i].grants, TF_REPLY_GRANTS);
    recipe_free(r);
    free(text);
    g_rff_a = solve_refire(hs, "innerHTML", TF_REFIRE_A);
}

/* The document's host acts, at each consultation of its exploring session. */
static void refireframe_consult(JSContext *ctx) {
    if (!tf_exploring()) return;
    if (g_rff_a < 0) {
        char *rj = tf_result_text(ctx);

        CHECK(rj, "the fixture could not render the result document the re-fire act reads");
        fixture_ask_refireframe(rj);
        free(rj);
    }
}

/* The rows of the `refireframe` document (fixture/refireframe.h): the finding fires in a same-origin iframe's load
   handler, its recipe names the frame's document load as an `R` entry, and a re-fire of it under a session marker
   meets that entry. */
static void probes_refireframe(const char *js, Probe *tab, int *n) {
    char hs[1024] = "";
    int hh = s_rooted_source(js, "innerHTML", LOCATION_HASH_SRC, hs, sizeof hs);
    const char *f_why = NULL, *q_why = NULL, *r_why = NULL, *wa = "postMessage(" TF_REFIRE_A ",";
    int f_tt = 1, q_tt = 1, r_tt = 1;

    fold_row(&f_tt, &f_why, hh && s_stage(js, "innerHTML", hs) == S_FIRED,
             "NOT REACHED: no fired innerHTML PoC is rooted in location.hash, so the frame's load handler never wrote");
    fold_row(&q_tt, &q_why, g_rff_replies == 1,
             "the finding's recipe names no `R` entry, stating the grants its send relied on, for the document load its "
             "fired path consumed");
    fold_row(&r_tt, &r_why, g_rff_a == 1, "a re-fire of the finding under a session marker was not queued");
    fold_row(&r_tt, &r_why, rf_record_has(js, TF_REFIRE_A, 0, wa) == 1,
             "the re-fire of a recipe with a document load's `R` entry states no poc carrying its marker's witness");
    fold_row(&r_tt, &r_why, !strstr(js, "\"diverged\":"), "the re-fire of a recipe with a document load's `R` "
                                                          "entry diverged");
    const Probe rows[] = {
        { "rff-fired", f_tt, "zqFrameSink", SESS_EXPLORE, f_why },
        { "rff-recipe-reply", q_tt, "zqFrameSink", SESS_EXPLORE, q_why, .gate = "rff-fired" },
        { "rff-refired", r_tt, "zqFrameSink", SESS_EXPLORE, r_why, .gate = "rff-recipe-reply" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_refireframe);
TF_HOST(refireframe, .docs = TF_HOST_DOCS("refireframe"), .consult = refireframe_consult);
