#include "test_forced_rows.h"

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
