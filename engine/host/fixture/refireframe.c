#include "test_forced_rows.h"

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
