#include "test_forced_rows.h"

/* The rows of the `idbkpcycle` document (fixture/idbkpcycle.h): over a cyclic value, the unknown key path's
   world naming `id` and its world naming no member both run. */
static void probes_idbkpcycle(const char *js, Probe *tab, int *n) {
    const char *i_why = NULL; int i_tt = 1;
    fold_row(&i_tt, &i_why, param_value_is(js, "/api/idbkc-put", "got", "7"),
             "no /api/idbkc-put?got=7 record: no arm took the key path as the value's `id`");
    const char *f_why = NULL; int f_tt = 1;
    fold_row(&f_tt, &f_why, param_value_is(js, "/api/idbkc-put", "got", "DataError-none"),
             "no /api/idbkc-put?got=DataError-none record: no arm took the key path as naming no member of a "
             "value whose `self` paths are endless");
    const Probe rows[] = {
        { "idbkc-id", i_tt, "/api/idbkc-put", SESS_EXPLORE, i_why },
        { "idbkc-none", f_tt, "/api/idbkc-put", SESS_EXPLORE, f_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_idbkpcycle);
