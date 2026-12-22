#include "test_forced_rows.h"

/* The rows of the `uspiter` document (fixture/uspiter.h). */
static void probes_uspiter(const char *js, Probe *tab, int *n) {
    const char *ik_why = NULL; int ik_tt = 1;
    fold_row(&ik_tt, &ik_why, !!strstr(js, "\"/api/uspi-key\""),
             "NOT REACHED: there is no /api/uspi-key record, so no for-of world yielded a pair whose name could be "
             "`next`: the iterated names do not derive from the query");
    const char *ic_why = NULL; int ic_tt = 1;
    fold_row(&ic_tt, &ic_why, !!strstr(js, "\"/api/uspi-done\""),
             "NOT REACHED: there is no /api/uspi-done record, so no for-of walk over the parsed query ended");
    fold_row(&ic_tt, &ic_why, param_value_is(js, "/api/uspi-done", "n", "0"),
             "no world ended the for-of walk with no pair: the world where the query holds no tuple is missing");
    fold_row(&ic_tt, &ic_why, param_value_is(js, "/api/uspi-done", "n", "1"),
             "no world ended the for-of walk after one pair: the walk did not fork per index");
    const Probe rows[] = {
        { "usp-iter-key", ik_tt, "/api/uspi-key", SESS_EXPLORE, ik_why },
        { "usp-iter-counts", ic_tt, "/api/uspi-done", SESS_EXPLORE, ic_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_uspiter);
