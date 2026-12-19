#include "test_forced_rows.h"

/* The rows of the `startin` document (fixture/startin.h): Web IDL §3.2.25 over `(WellKnownDirectory or
   FileSystemHandle)` with an unknown member value. */
static void probes_startin(const char *js, Probe *tab, int *n) {
    const char *si_why = NULL; int si_tt = 1;
    fold_row(&si_tt, &si_why, !!strstr(js, "\"/api/startin\""),
             "NOT REACHED: no /api/startin record, so the picker's options never completed their conversion");
    fold_row(&si_tt, &si_why, param_value_is(js, "/api/startin", "r", "TypeError"),
             "Web IDL §3.2.18: the world where `startIn` is no WellKnownDirectory value did not reject with a "
             "TypeError");
    fold_row(&si_tt, &si_why, param_value_count(js, "/api/startin", "r") >
                              param_value_count_of(js, "/api/startin", "r", "TypeError"),
             "Web IDL §3.2.18: no world where `startIn` is one of the six WellKnownDirectory values reached the "
             "picker");
    const Probe rows[] = {
        { "start-in-union", si_tt, "/api/startin", SESS_EXPLORE, si_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_startin);
