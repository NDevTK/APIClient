#include "test_forced_rows.h"

/* The rows of the `gridnames` document (fixture/gridnames.h): placement against named grid lines. */
static void probes_gridnames(const char *js, Probe *tab, int *n) {
    const char *gn_why = NULL; int gn_tt = 1;
    fold_row(&gn_tt, &gn_why, !!strstr(js, "\"/api/gridnames\""),
             "NOT REACHED: no /api/gridnames record, so a grid whose track list names its lines was not laid out");
    fold_row(&gn_tt, &gn_why, param_value_is(js, "/api/gridnames", "a", "50,200") &&
                              param_value_is(js, "/api/gridnames", "b", "50,200") &&
                              param_value_is(js, "/api/gridnames", "c", "0,300") &&
                              param_value_is(js, "/api/gridnames", "d", "100,100"),
             "placement against css-grid-1 §7.2.2's named lines did not give a=50,200 b=50,200 c=0,300 "
             "d=100,100: `content` names content-start/content-end, `full` the outer pair, and repeat()'s "
             "trailing and leading names share a line");
    const Probe rows[] = {
        { "grid-named-lines", gn_tt, "/api/gridnames", SESS_EXPLORE, gn_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_gridnames);
