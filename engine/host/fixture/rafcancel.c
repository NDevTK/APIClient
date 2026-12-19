#include "test_forced_rows.h"

/* The rows of the `rafcancel` document (fixture/rafcancel.h). */
static void probes_rafcancel(const char *js, Probe *tab, int *n) {
    /* cancelAnimationFrame over an unknown handle reaches each world §8.12 step 3 tells apart. */
    const char *rf_why = NULL; int rf_tt = 1;
    fold_row(&rf_tt, &rf_why, !!strstr(js, "\"/api/rafcancel\""),
             "NOT REACHED: there is no /api/rafcancel record at all, so the third callback never ran");
    fold_row(&rf_tt, &rf_why, param_value_is(js, "/api/rafcancel", "ran", "1-2"),
             "the world in which the handle names no callback did not run both");
    fold_row(&rf_tt, &rf_why, param_value_is(js, "/api/rafcancel", "ran", "2"),
             "the world in which the handle is the first callback's did not remove it");
    fold_row(&rf_tt, &rf_why, param_value_is(js, "/api/rafcancel", "ran", "1"),
             "the world in which the handle is the second callback's did not remove it");
    const Probe rows[] = {
        { "unknown-animation-frame-handle-forks", rf_tt, "/api/rafcancel", SESS_EXPLORE, rf_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_rafcancel);
