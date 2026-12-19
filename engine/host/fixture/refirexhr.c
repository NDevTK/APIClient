#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "core/wasm/module_decoder.h"
#include "core/frame/location_source.h"
#include "solver/solve.h"
#include "solver/recipe.h"

/* The re-fire-past-an-XHR document's ask (fixture_ask_refirexhr): solve_refire's answer, -1 before the ask, and
   how many `R` entries of the finding's recipe name the send's address, -1 before it is read. */
static int g_rx_a = -1, g_rx_replies = -1;

/* The re-fire-past-an-XHR document's host act, asked at rest once its search fired in `js`: the recipe's `R`
   entries for the send's address counted, and one re-fire under a session marker. */
static void fixture_ask_refirexhr(const char *js) {
    char hs[1024] = "";
    size_t len;
    char *text;
    const char *why = NULL;
    Recipe *r;

    if (g_rx_a >= 0 || !s_rooted_source(js, "innerHTML", LOCATION_HASH_SRC, hs, sizeof hs) ||
        s_stage(js, "innerHTML", hs) != S_FIRED)
        return;
    text = rf_recipe_of(js, &len);
    r = text ? recipe_read(text, len, &why) : NULL;
    g_rx_replies = 0;
    for (int i = 0; r && i < r->nreply; i++)
        g_rx_replies += !strcmp(r->reply[i].url, "https://x.test/data/jsonrest-x.json") &&
                        !strcmp(r->reply[i].method, "GET") && !strcmp(r->reply[i].grants, TF_REPLY_GRANTS);
    recipe_free(r);
    free(text);
    g_rx_a = solve_refire(hs, "innerHTML", TF_REFIRE_A);
}

/* The document's host acts, at each consultation of its exploring session. */
static void refirexhr_consult(JSContext *ctx) {
    if (!tf_exploring()) return;
    if (g_rx_a < 0) {
        char *rj = tf_result_text(ctx);

        CHECK(rj, "the fixture could not render the result document the re-fire act reads");
        fixture_ask_refirexhr(rj);
        free(rj);
    }
}

/* The rows of the `refirexhr` document (fixture/refirexhr.h): the finding fires in an XMLHttpRequest's load
   handler, its recipe names the send's reply as an `R` entry, and a re-fire of it under a session marker meets
   that entry. */
static void probes_refirexhr(const char *js, Probe *tab, int *n) {
    char hs[1024] = "";
    int hh = s_rooted_source(js, "innerHTML", LOCATION_HASH_SRC, hs, sizeof hs);
    const char *f_why = NULL, *q_why = NULL, *r_why = NULL, *wa = "postMessage(" TF_REFIRE_A ",";
    int f_tt = 1, q_tt = 1, r_tt = 1;

    fold_row(&f_tt, &f_why, hh && s_stage(js, "innerHTML", hs) == S_FIRED,
             "NOT REACHED: no fired innerHTML PoC is rooted in location.hash, so the load handler's write never fired");
    fold_row(&q_tt, &q_why, g_rx_replies == 1,
             "the finding's recipe names no `R` entry, stating the grants its send relied on, for the XMLHttpRequest its "
             "fired path consumed");
    fold_row(&r_tt, &r_why, g_rx_a == 1, "a re-fire of the finding under a session marker was not queued");
    fold_row(&r_tt, &r_why, rf_record_has(js, TF_REFIRE_A, 0, wa) == 1,
             "the re-fire of a recipe with an XMLHttpRequest's `R` entry states no poc carrying its marker's witness");
    fold_row(&r_tt, &r_why, !strstr(js, "\"diverged\":"), "the re-fire of a recipe with an XMLHttpRequest's `R` "
                                                          "entry diverged");
    const Probe rows[] = {
        { "rx-fired", f_tt, "rxOut", SESS_EXPLORE, f_why },
        { "rx-recipe-reply", q_tt, "rxOut", SESS_EXPLORE, q_why, .gate = "rx-fired" },
        { "rx-refired", r_tt, "rxOut", SESS_EXPLORE, r_why, .gate = "rx-recipe-reply" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_refirexhr);
TF_HOST(refirexhr, .docs = TF_HOST_DOCS("refirexhr"), .consult = refirexhr_consult);
