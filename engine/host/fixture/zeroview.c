#include "test_forced_rows.h"

/* The row of the `zeroview` document (fixture/zeroview.h). */
static void probes_zeroview(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;

    fold_row(&tt, &why, param_value_is(js, "/api/zv", "r", "11111110100.11111110100.11100100101.00001011110"),
             "a media query over a viewport with no width or no height is not answered as Chrome answers it");
    const Probe rows[] = { { "zeroview", tt, "/api/zv", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_zeroview);
