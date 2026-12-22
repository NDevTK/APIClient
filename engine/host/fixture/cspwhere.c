#include "test_forced_rows.h"

/* The row of the `cspwhere` document (fixture/cspwhere.h), whose script is test_forced.c's /chunk/cspwhere.js. `~` is the
   document's origin. */
static void probes_cspwhere(const char *js, Probe *tab, int *n) {
    const char *why = NULL;
    int tt = 1;

    fold_row(&tt, &why, param_value_only_undriven(js, "/api/cwh-done", "w",
                 "beacon|~chunk/cspwhere.js|12|130,data|data|1|1,each|~chunk/cspwhere.js|1|36,eval||2|2,fn||3|1,"
                 "inline|~chunk/cspwhere.js|11|15,then|~chunk/cspwhere.js|1|36,timer|~chunk/cspwhere.js|7|26,"
                 "viaF|~chunk/cspwhere.js|1|36,xhr|~chunk/cspwhere.js|12|112"),
             "NOT REACHED, or a violation does not name the script, line and column that caused it");
    const Probe rows[] = { { "csp-violation-position", tt, "/api/cwh-done", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_cspwhere);
