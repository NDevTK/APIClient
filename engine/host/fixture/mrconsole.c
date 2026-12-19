#include "test_forced_rows.h"

/* The rows of the `mrconsole` document (fixture/mrconsole.h): console's %s/%d substitute an unknown. */
static void probes_mrconsole(const char *js, Probe *tab, int *n) {
    const char *c_why = NULL; int c_tt = 1;
    fold_row(&c_tt, &c_why, !!strstr(js, "\"/api/mrc-logged\""),
             "no /api/mrc-logged record: console.log's %s/%d over an unknown did not complete");
    const Probe rows[] = { { "mrc-logged", c_tt, "/api/mrc-logged", SESS_EXPLORE, c_why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_mrconsole);
