#include "test_forced_rows.h"

/* The rows of the `owedsale` document (fixture/owedsale.h): a flow sold while the host owes it an answer
   leaves the scheduler's owed set. */
static void probes_owedsale(const char *js, Probe *tab, int *n) {
    const char *os_why = NULL; int os_tt = 1;
    fold_row(&os_tt, &os_why, tf_census_row(js, "_cold", "soldFlows") >= 1,
             "NOT REACHED: RAM pressure sold no flow, so the arm blocked on the held host read was never freed");
    fold_row(&os_tt, &os_why, param_value_is(js, "/api/osdone", "a", "free"),
             "the growing arm did not finish after the blocked arm was sold");
    const Probe rows[] = {
        { "owed-sale", os_tt, "/api/osdone", SESS_EXPLORE, os_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_owedsale);
