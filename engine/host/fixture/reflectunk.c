#include "test_forced_rows.h"

/* The row of the `reflectunk` document (fixture/reflectunk.h). */
static void probes_reflectunk(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;

    fold_row(&tt, &why, param_value_is(js, "/api/ru/has", "v", "yes") && param_value_is(js, "/api/ru/has", "v", "no"),
             "Reflect.has over an unknown object did not run both arms");
    fold_row(&tt, &why, param_value_is(js, "/api/ru/in", "v", "yes") && param_value_is(js, "/api/ru/in", "v", "no"),
             "`in` over an unknown object did not run both arms");
    const Probe rows[] = { { "reflectunk", tt, "/api/ru/has", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_reflectunk);
