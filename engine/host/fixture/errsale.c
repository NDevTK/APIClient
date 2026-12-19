#include "test_forced_rows.h"

/* The rows of the `errsale` document (fixture/errsale.h): a flow sold while parked inside a report's `error`
   dispatch takes its error reporting mode with its own world. */
static void probes_errsale(const char *js, Probe *tab, int *n) {
    const char *es_why = NULL; int es_tt = 1;
    fold_row(&es_tt, &es_why, tf_census_row(js, "_cold", "soldFlows") >= 1,
             "NOT REACHED: RAM pressure sold no flow, so the arm parked inside the report's dispatch was never freed");
    fold_row(&es_tt, &es_why, (param_value_is(js, "/api/essell", "m", "free") ||
                               param_value_is(js, "/api/essell", "m", "held")) &&
                              param_value_is(js, "/api/essell", "c", "1"),
             "the surviving arm's listener did not run exactly once: HTML §8.1.4.6 step 6 skips a report while its "
             "global is in error reporting mode, so a second run means that arm's mode was cleared under it");
    const Probe rows[] = {
        { "error-report-sale", es_tt, "/api/essell", SESS_EXPLORE, es_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_errsale);
