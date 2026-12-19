#include "test_forced_rows.h"

/* The rows of the `mrkeys` document (fixture/mrkeys.h): each Math.random() call is its own unknown, so two calls are two property keys
   and one value is one. */
static void probes_mrkeys(const char *js, Probe *tab, int *n) {
    const char *k_why = NULL; int k_tt = 1;
    fold_row(&k_tt, &k_why, !!strstr(js, "\"/api/mrk-keys\""),
             "NOT REACHED: there is no /api/mrk-keys record, so the document aborted naming its random keys");
    fold_row(&k_tt, &k_why, param_value_is(js, "/api/mrk-keys", "n", "2"),
             "the two closure-style keys over two Math.random() calls did not make two own properties");
    fold_row(&k_tt, &k_why, param_value_is(js, "/api/mrk-keys", "ex", "3"),
             "the expando written on two objects through one value did not read back as one key each");
    const Probe rows[] = { { "mrk-keys", k_tt, "/api/mrk-keys", SESS_EXPLORE, k_why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_mrkeys);
