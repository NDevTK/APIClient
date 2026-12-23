#include "test_forced_rows.h"

/* The row of the `deferstarve` document (fixture/deferstarve.h), on the page's own run. */
static void probes_deferstarve(const char *js, Probe *tab, int *n) {
    const char *why = NULL;
    int tt = 1;

    fold_row(&tt, &why, !!strstr(js, "\"/api/dstarve\""), "NOT REACHED: the document's DOMContentLoaded made no request");
    fold_row(&tt, &why, param_unforced_is(js, "/api/dstarve", "f", "few"),
             "a frame ran before every ready deferred script: HTML §13.2.7's spin took a rendering task although one "
             "had just ended");
    const Probe row[] = { { "defer-frames-not-each", tt, "/api/dstarve", SESS_EXPLORE, why } };
    probes_append(tab, n, row, 1);
}

TF_ROWS(probes_deferstarve);
