#include "test_forced_rows.h"

/* The rows of the `witdepth` document (fixture/witdepth.h): a path two hundred pins deep reaches its last
   request. */
static void probes_witdepth(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;
    fold_row(&tt, &why, param_value_is(js, "/api/wdepth", "i", "199"),
             "NOT REACHED: no /api/wdepth record holds the deepest level's index, so the path that pins every "
             "level's unknown did not reach its last request");
    const Probe rows[] = {
        { "witness-depth-last-level", tt, "/api/wdepth", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_witdepth);
