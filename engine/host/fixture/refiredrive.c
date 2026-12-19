#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "core/wasm/module_decoder.h"
#include "core/frame/location_source.h"
#include "solver/solve.h"
#include "solver/recipe.h"

/* The re-fire-under-a-drive document's ask (fixture_ask_refiredrive): solve_refire's answer, -1 before the ask, and
   how many `O` entries the finding's recipe read back with, -1 before it is read. */
static int g_rd_a = -1, g_rd_drives = -1;

/* The re-fire-under-a-drive document's host act, asked at rest once its search fired in `js`: the recipe's `O`
   entries counted, and one re-fire under a session marker. */
static void fixture_ask_refiredrive(const char *js) {
    char hs[1024] = "";
    size_t len;
    char *text;
    const char *why = NULL;
    Recipe *r;

    if (g_rd_a >= 0 || !s_rooted_source(js, "innerHTML", LOCATION_HASH_SRC, hs, sizeof hs) ||
        s_stage(js, "innerHTML", hs) != S_FIRED)
        return;
    text = rf_recipe_of(js, &len);
    r = text ? recipe_read(text, len, &why) : NULL;
    g_rd_drives = r ? r->ndrive : 0;
    recipe_free(r);
    free(text);
    g_rd_a = solve_refire(hs, "innerHTML", TF_REFIRE_A);
}

/* The document's host acts, at each consultation of its exploring session. */
static void refiredrive_consult(JSContext *ctx) {
    if (!tf_exploring()) return;
    if (g_rd_a < 0) {
        char *rj = tf_result_text(ctx);

        CHECK(rj, "the fixture could not render the result document the re-fire act reads");
        fixture_ask_refiredrive(rj);
        free(rj);
    }
}

/* The rows of the `refiredrive` document (fixture/refiredrive.h): the finding fires under its click listener's
   drive, its recipe holds that drive as an `O` entry, and a re-fire of it under a session marker seats the drive
   and fires on the recipe's path. */
static void probes_refiredrive(const char *js, Probe *tab, int *n) {
    char hs[1024] = "";
    int hh = s_rooted_source(js, "innerHTML", LOCATION_HASH_SRC, hs, sizeof hs);
    const char *f_why = NULL, *o_why = NULL, *r_why = NULL, *wa = "postMessage(" TF_REFIRE_A ",";
    int f_tt = 1, o_tt = 1, r_tt = 1;

    fold_row(&f_tt, &f_why, hh && s_stage(js, "innerHTML", hs) == S_FIRED && s_field(js, "innerHTML", hs,
                                                                                      "\"kind\":\"click\""),
             "NOT REACHED: no fired innerHTML PoC rooted in location.hash states the click act its write runs in");
    fold_row(&o_tt, &o_why, g_rd_drives >= 1,
             "the finding's recipe holds no `O` entry, though its fired path called the click listener's drive");
    fold_row(&r_tt, &r_why, g_rd_a == 1, "a re-fire of the finding under a session marker was not queued");
    fold_row(&r_tt, &r_why, rf_record_has(js, TF_REFIRE_A, 0, wa) == 1 && rf_record_has(js, TF_REFIRE_A, 1, wa) == 1,
             "the re-fire of a recipe with an `O` entry states no poc and attack carrying its own marker's witness");
    fold_row(&r_tt, &r_why, !strstr(js, "\"diverged\":"), "the re-fire of a recipe with an `O` entry diverged");
    const Probe rows[] = {
        { "rd-fired", f_tt, "rdOut", SESS_EXPLORE, f_why },
        { "rd-recipe-drive", o_tt, "rdOut", SESS_EXPLORE, o_why, .gate = "rd-fired" },
        { "rd-refired", r_tt, "rdOut", SESS_EXPLORE, r_why, .gate = "rd-recipe-drive" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_refiredrive);
TF_HOST(refiredrive, .docs = TF_HOST_DOCS("refiredrive"), .consult = refiredrive_consult);
