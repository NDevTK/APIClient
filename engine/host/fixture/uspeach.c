#include "test_forced_rows.h"

/* The rows of the `uspeach` document (fixture/uspeach.h). */
static void probes_uspeach(const char *js, Probe *tab, int *n) {
    const char *fe_why = NULL; int fe_tt = 1;
    fold_row(&fe_tt, &fe_why, !!strstr(js, "\"/api/uspf-val\""),
             "NOT REACHED: there is no /api/uspf-val record, so no forEach world handed the callback a value that "
             "could be `on`");
    const char *ky_why = NULL; int ky_tt = 1;
    fold_row(&ky_tt, &ky_why, param_value_is(js, "/api/uspk-first", "done", "yes"),
             "no world's keys().next() answered done: the empty query's world is missing");
    fold_row(&ky_tt, &ky_why, param_value_is(js, "/api/uspk-first", "done", "no"),
             "no world's keys().next() answered a key: the walk did not fork at index 0");
    const Probe rows[] = {
        { "usp-foreach-value", fe_tt, "/api/uspf-val", SESS_EXPLORE, fe_why },
        { "usp-keys-fork", ky_tt, "/api/uspk-first", SESS_EXPLORE, ky_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_uspeach);
