#include "test_forced_rows.h"

/* The rows of the `storearm` document. A key this run wrote reads back the value it stored (the page's own
   requests grade `derived` at best: engine_prov_of_running_path never answers `observed`). The
   branches over a localStorage key the area lacks and over the cookies the jar lacks keep the example's arm on the
   running flow and price each other arm as an assumption (solver/decide.c's dec_subject_assumed), so the example's
   world, which throws before it has served its timer's code the price, reaches its timer's throw first. */
static void probes_storearm(const char *js, Probe *tab, int *n) {
    const TfErrEdges *obs = tf_err_edges("saBOOMsaOBS");
    const TfErrEdges *ls = tf_err_edges("saBOOMsaLS");
    const TfErrEdges *ck = tf_err_edges("saBOOMsaCK");
    const char *seen_why = NULL; int seen_tt = 1;
    const char *ord_why = NULL; int ord_tt = 1;

    fold_row(&seen_tt, &seen_why,
             emitted_record_graded_has(js, "/api/saseen", "derived", "saONE"),
             "/api/saseen has no record of the page's own world carrying saONE — HTML §12.2.1 getItem reads back "
             "the value setItem stored in this run");
    fold_row(&ord_tt, &ord_why,
             emitted_record_graded_has(js, "/api/saarm", "derived", "saOBS") &&
                 emitted_record_graded_has(js, "/api/saarm", "forced", "saLS") &&
                 emitted_record_graded_has(js, "/api/saarm", "forced", "saCK"),
             "NOT REACHED: /api/saarm does not stand at the example's arm derived and both arms against stored "
             "state forced, so the branches did not run every arm against one example");
    fold_row(&ord_tt, &ord_why, obs->first > 0 && ls->first > 0 && ck->first > 0,
             "the stream did not announce all three worlds' timer throws, so their order cannot be read");
    fold_row(&ord_tt, &ord_why, obs->first < ls->first && obs->first < ck->first,
             "an arm against a stored-state example announced its throw before the example's world — taking a "
             "localStorage key or a cookie the observed state lacks as present is an assumption, so the "
             "example's world keeps its timer's code while it has served it less than the price");
    const Probe rows[] = {
        { "store-seen-value", seen_tt, "saBOOM", SESS_EXPLORE, seen_why },
        { "store-example-first", ord_tt, "saBOOM", SESS_EXPLORE, ord_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_storearm);
