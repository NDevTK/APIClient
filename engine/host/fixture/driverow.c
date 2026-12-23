#include <string.h>

#include "test_forced_rows.h"

/* The rows of the `driverow` document (fixture/driverow.h). */
static void probes_driverow(const char *js, Probe *tab, int *n) {
    const long unrun = tf_census_row(js, "_wfq", "neverPicked");
    const char *owhy = NULL, *why = NULL;
    int ot = 1, tt = 1;

    fold_row(&ot, &owhy, !!strstr(js, "\"/api/driverow/own\""), "the page's own run did not reach its last timer's request");
    fold_row(&tt, &why, !!strstr(js, "\"/api/driverow/f"), "NOT REACHED: no uncalled function was driven");
    fold_row(&tt, &why, unrun >= 0 && unrun <= 16,
             "more than a few members stand never picked: a boundary's drives were made ahead of the order");
    const Probe rows[] = { { "driverow-own", ot, "/api/driverow/own", SESS_EXPLORE, owhy },
                           { "driverow-lazy", tt, "/api/driverow/f?i=", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_driverow);
