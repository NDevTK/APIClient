#include "test_forced_rows.h"

/* The row of the `orphantimer` document (fixture/orphantimer.h): the interval's third task ran and the uncalled
   function was driven. A seed held until no timer is active is never offered on this page, because its interval
   is re-armed by every task it runs. */
static void probes_orphantimer(const char *js, Probe *tab, int *n) {
    const char *why = NULL;
    int tt = 1;

    fold_row(&tt, &why, param_value_is(js, "/api/ot/tick", "n", "3"),
             "NOT REACHED: no /api/ot/tick?n=3 record, so the interval did not run its third task");
    fold_row(&tt, &why, !!strstr(js, "\"/api/ot/drive\""),
             "no /api/ot/drive record: the function nothing calls was never driven while the page's interval was "
             "active, so the orphan seed waited for a clock that never stops");
    const Probe rows[] = { { "orphan-under-timer", tt, "otNeverCalled", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, 1);
}

TF_ROWS(probes_orphantimer);
