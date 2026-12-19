#include "test_forced_rows.h"

/* The rows of the `sbxhash` document (fixture/sbxhash.h): Chrome 155.0.8059.84 throws SecurityError for the
   sandboxed frame's `top.location.hash = x` and leaves the top-level document's URL without a fragment. */
static void probes_sbxhash(const char *js, Probe *tab, int *n) {
    const char *why = NULL;
    int tt = 1;

    fold_row(&tt, &why, !!strstr(js, "\"/api/sbxhash"),
             "NOT REACHED: there is no /api/sbxhash record, so the frame's script never reported");
    fold_row(&tt, &why, param_value_only_observed(js, "/api/sbxhash", "hash", "SecurityError"),
             "the sandboxed frame's top.location.hash did not throw SecurityError on the observed run, as Chrome 155 "
             "does (§7.4.2.2 step 6 before step 15)");
    fold_row(&tt, &why, param_value_only_observed(js, "/api/sbxhash", "top", "none"),
             "the top-level document's URL gained a fragment the sandboxed frame was refused");
    const Probe rows[] = { { "sandboxed-fragment-navigation", tt, "/api/sbxhash", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, 1);
}

TF_ROWS(probes_sbxhash);
