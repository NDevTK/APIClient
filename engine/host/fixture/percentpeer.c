#include "test_forced_rows.h"

/* The rows of the `percentpeer` document (fixture/percentpeer.h). */
static void probes_percentpeer(const char *js, Probe *tab, int *n) {
    static const char *const WANT[][3] = {
        { "a", "80", "a stretched item is not as tall as its line" },
        { "b", "40", "half of a stretched item is not half of its line" },
        { "c", "30", "an item of a column is not as tall as what is in it" },
        { "d", "0", "a percentage of an indefinite height is not auto" },
        { "e", "60", "a stretched column is not as tall as its line" },
        { "g", "7", "a percentage in a row of a column is not that of the row" },
    };
    const char *why = NULL; int tt = 1;

    for (size_t i = 0; i < COUNTOF(WANT); i++)
        fold_row(&tt, &why, param_value_is(js, "/api/percentpeer", WANT[i][0], WANT[i][1]), WANT[i][2]);
    const Probe rows[] = { { "percentpeer", tt, "/api/percentpeer", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_percentpeer);
