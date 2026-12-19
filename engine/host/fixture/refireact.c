#include "test_forced_rows.h"

/* The rows of the `refireact` document (fixture/refireact.h): the finding fires after the tool's activation and the
   person's relayed click, its recipe states both as `A` entries, and a re-fire of it, in this instance and in a
   fresh one, performs both from the recipe and fires on its path. */
static void probes_refireact(const char *js, Probe *tab, int *n) {
    char hs[1024] = "";
    int hh = s_rooted_source(js, "innerHTML", LOCATION_HASH_SRC, hs, sizeof hs);
    const char *f_why = NULL, *a_why = NULL, *r_why = NULL, *n_why = NULL, *wa = "postMessage(" TF_REFIRE_A ",",
               *wn = "postMessage(" TF_REFIRE_FRESH ",";
    int f_tt = 1, a_tt = 1, r_tt = 1, n_tt = 1;

    fold_row(&f_tt, &f_why, hh && s_stage(js, "innerHTML", hs) == S_FIRED,
             "NOT REACHED: no fired innerHTML PoC is rooted in location.hash, so the person's click never reached "
             "the write on an activated path");
    fold_row(&a_tt, &a_why, g_rfa_acts == 1,
             "the finding's recipe does not hold the tool's activation and, after it, the person's click on the "
             "button among its `A` entries");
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
    const Probe rows[] = {
        { "rfa-fired", f_tt, "rfaOut", SESS_EXPLORE, f_why },
        { "rfa-recipe-acts", a_tt, "rfaOut", SESS_EXPLORE, a_why, .gate = "rfa-fired" },
        { "rfa-refired", r_tt, "rfaOut", SESS_EXPLORE, r_why, .gate = "rfa-recipe-acts" },
        { "rfa-fresh", n_tt, "rfaOut", SESS_REFIRE, n_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_refireact);
