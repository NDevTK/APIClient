#include "test_forced_rows.h"

/* The rows of the `dialogteardown` document (fixture/dialogteardown.h): the cancel listener ran inside
   requestClose(), so the arm the session releases parked on the refusal stands between request to close the
   dialog's step 4 and step 8, and the failure arm finished the request. Reaching the row at all is the
   release writing nothing into a world. */
static void probes_dialogteardown(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;
    fold_row(&tt, &why, !!strstr(js, "\"/api/dt-cancel\""),
             "NOT REACHED: there is no /api/dt-cancel record, so requestClose() never ran the cancel listener and "
             "no flow stood inside the request when the session ended");
    fold_row(&tt, &why, param_value_is(js, "/api/dt-after", "open", "false"),
             "NOT REACHED: no /api/dt-after record states open=false, so the arm that took the network error did "
             "not finish the request and close the dialog");
    const Probe rows[] = {
        { "dt-teardown-in-cancel", tt, "function dtOnCancel", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_dialogteardown);
