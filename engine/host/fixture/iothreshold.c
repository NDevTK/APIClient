#include "test_forced_rows.h"

/* The rows of the `iothreshold` document (fixture/iothreshold.h). */
static void probes_iothreshold(const char *js, Probe *tab, int *n) {
    const char *why = NULL;
    int tt = 1;

    fold_row(&tt, &why, !!strstr(js, "\"/api/iothreshold\""),
             "NOT REACHED: there is no /api/iothreshold record, so a callback never ran or the document aborted");
    fold_row(&tt, &why, param_value_is(js, "/api/iothreshold", "a", "F0"),
             "an edge-adjacent target under a positive threshold is reported intersecting");
    fold_row(&tt, &why, param_value_is(js, "/api/iothreshold", "b", "F200"),
             "a target whose ratio is below its observer's first threshold is reported intersecting");
    fold_row(&tt, &why, param_value_is(js, "/api/iothreshold", "c", "T0"),
             "an edge-adjacent target under threshold 0 is not reported intersecting");
    const Probe rows[] = {
        { "io-threshold-gate", tt, "/api/iothreshold", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_iothreshold);
