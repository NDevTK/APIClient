#include "test_forced_rows.h"

/* The rows of the `mathname` document (fixture/mathname.h): the comparison over a call on %Math% forks, so both
   of its arms reach the fetch. */
static void probes_mathname(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;
    fold_row(&tt, &why, param_value_is(js, "/api/mathname", "big", "1"),
             "no /api/mathname?big=1 record: the arm where the call's result exceeds the bound did not run");
    fold_row(&tt, &why, param_value_is(js, "/api/mathname", "big", "0"),
             "no /api/mathname?big=0 record: the arm where the call's result is within the bound did not run");
    const Probe rows[] = {
        { "mathname", tt, "/api/mathname", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_mathname);
