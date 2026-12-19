#include "test_forced_rows.h"

/* The rows of the `cascforkview` document (fixture/cascforkview.h). Each world reports `scrollWidth-value`. */
static void probes_cascforkview(const char *js, Probe *tab, int *n) {
    const char *cv_why = NULL; int cv_tt = !!strstr(js, "\"/api/viewfork\"");

    fold_row(&cv_tt, &cv_why, cv_tt,
             "NOT REACHED: there is no /api/viewfork record at all, so the document aborted before its fetch");
    fold_row(&cv_tt, &cv_why, param_value_is(js, "/api/viewfork", "r", "40-wide"),
             "Selectors 4 §6.1: no `scrollWidth` world where `[data-mode=\"wide\"]` holds and pins the value to `wide`");
    fold_row(&cv_tt, &cv_why, param_value_count(js, "/api/viewfork", "r") == 2,
             "Selectors 4 §6.1: `scrollWidth`'s cascade did not end in exactly two worlds, one per arm of `[data-mode=\"wide\"]`");
    const Probe rows[] = {
        { "cascade-predicate-fork-view", cv_tt, "/api/viewfork", SESS_EXPLORE, cv_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_cascforkview);
