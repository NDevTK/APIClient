#include "test_forced_rows.h"

/* The rows of the `weakhold` document (fixture/weakhold.h). */
static void probes_weakhold(const char *js, Probe *tab, int *n) {
    /* deref() answers the target and the cleanup callback never runs, after collections were owed. */
    const char *wh_why = NULL; int wh_tt = 1;
    fold_row(&wh_tt, &wh_why, !!strstr(js, "\"/api/whref\""),
             "NOT REACHED: there is no /api/whref record, so the page did not finish its 20 tasks");
    fold_row(&wh_tt, &wh_why,
             tf_census_row(js, "_heap", "gcCollections") + tf_census_row(js, "_heap", "gcScoped") >= 1,
             "NOT REACHED: `_heap.gcCollections` and `gcScoped` are 0, so no collection ran that could have emptied "
             "the WeakRef");
    fold_row(&wh_tt, &wh_why, param_value_is(js, "/api/whref", "v", "held1"),
             "deref() did not answer its target after collections ran");
    fold_row(&wh_tt, &wh_why, param_value_count_of(js, "/api/whref", "v", "gone") == 0,
             "deref() answered undefined: the shared collector emptied a WeakRef, so its answer is not a function "
             "of one flow's path");
    /* The callback is code the page never calls, so the orphan drive runs it over an unknown held value; only the
       registered one, `cell`, is a cleanup the collector owed. */
    fold_row(&wh_tt, &wh_why, param_value_count_of(js, "/api/whclean", "h", "cell") == 0,
             "the FinalizationRegistry's cleanup callback ran with its cell's held value: the shared collector "
             "freed a registered target");
    const Probe rows[] = {
        { "weak-targets-held", wh_tt, "/api/whref", SESS_EXPLORE, wh_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_weakhold);
