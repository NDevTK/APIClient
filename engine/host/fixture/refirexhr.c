#include "test_forced_rows.h"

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
