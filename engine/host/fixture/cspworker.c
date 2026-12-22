#include "test_forced_rows.h"

/* The row of the `cspworker` document (fixture/cspworker.h). */
static void probes_cspworker(const char *js, Probe *tab, int *n) {
    const char *why = NULL;
    int tt = 1;

    fold_row(&tt, &why, param_value_only_undriven(js, "/api/cw-done", "v", "connect-src|https://other.test/cw|blob|0|true|"
                                       "enforce,fetch|TypeError"),
             "NOT REACHED, or the worker's violation is not fired at its global with the worker's url");
    const Probe rows[] = { { "csp-worker-violation", tt, "/api/cw-done", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_cspworker);
