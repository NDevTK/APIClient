#include "test_forced_rows.h"

/* The rows of the `frcells` document (fixture/frcells.h): each arm's unregister answers its own [[Cells]]. */
static void probes_frcells(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;
    fold_row(&tt, &why, param_value_is(js, "/api/frcell", "v", "a-false-true") &&
                            param_value_is(js, "/api/frcell", "v", "b-false-true"),
             "NOT REACHED, or a cell crossed: each arm states `<arm>-false-true` (no cell under the other arm's token, "
             "its own cell removed), and one arm did not");
    fold_row(&tt, &why, param_value_count_of(js, "/api/frcell", "v", "a-true-true") == 0 &&
                            param_value_count_of(js, "/api/frcell", "v", "b-true-true") == 0,
             "an arm removed a cell under the other arm's token: a sibling's register reached its [[Cells]]");
    const Probe rows[] = {
        { "registry-cells-per-flow", tt, "/api/frcell", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_frcells);
