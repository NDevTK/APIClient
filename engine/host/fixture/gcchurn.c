#include "test_forced_rows.h"

/* The rows of the `gcchurn` document (fixture/gcchurn.h). */
static void probes_gcchurn(const char *js, Probe *tab, int *n) {
    /* A collection finishes and frees the WeakRef's cycle while the page allocates cycles at every task. */
    const char *gc_why = NULL; int gc_tt = 1;
    fold_row(&gc_tt, &gc_why, !!strstr(js, "\"/api/gcchurn\""),
             "NOT REACHED: there is no /api/gcchurn record, so the page did not finish its 100 tasks of churn");
    fold_row(&gc_tt, &gc_why, param_value_is(js, "/api/gcchurn", "kept", "400000"),
             "the live set was not the document's 400000 objects when the churn ended");
    fold_row(&gc_tt, &gc_why, tf_census_row(js, "_heap", "gcFreed") >= 40000,
             "`_heap.gcFreed` is under one task's 40000 churn objects, so no collection finished freeing churn "
             "while the page kept allocating");
    const Probe rows[] = {
        { "cycle-collected-under-churn", gc_tt, "/api/gcchurn", SESS_EXPLORE, gc_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_gcchurn);
