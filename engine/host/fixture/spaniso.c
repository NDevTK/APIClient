#include "test_forced_rows.h"

/* The rows of the `spaniso` document (fixture/spaniso.h): the write arm ran, and the sibling read its own
   element, as a concrete 5 on every record, after the writer stored at an unknown index into the shared buffer. */
static void probes_spaniso(const char *js, Probe *tab, int *n) {
    const char *w_why = NULL; int w_tt = 1;
    fold_row(&w_tt, &w_why, !!strstr(js, "\"/api/spi-wrote\""),
             "NOT REACHED: there is no /api/spi-wrote record, so no arm stored at the unknown index");
    const char *o_why = NULL; int o_tt = 1;
    fold_row(&o_tt, &o_why, param_value_only_undriven(js, "/api/spi-read", "v", "5"),
             "a /api/spi-read record's v is not the sibling's own 5 (or there is none): the writer's span over the "
             "shared buffer reached the arm that never wrote it");
    const Probe rows[] = {
        { "spi-wrote", w_tt, "/api/spi-wrote", SESS_EXPLORE, w_why },
        { "spi-own", o_tt, "/api/spi-read", SESS_EXPLORE, o_why, .gate = "spi-wrote" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_spaniso);
