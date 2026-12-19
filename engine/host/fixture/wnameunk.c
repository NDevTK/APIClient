#include "test_forced_rows.h"

/* The rows of the `wnameunk` document (fixture/wnameunk.h): window.name set to an example-free unknown reads
   back as that unknown. */
static void probes_wnameunk(const char *js, Probe *tab, int *n) {
    const char *wn_why = NULL; int wn_tt = 1;
    fold_row(&wn_tt, &wn_why, param_value_is(js, "/api/wnunk", "w", "wnDAY") ||
                              param_value_is(js, "/api/wnunk", "w", "wnOTHER"),
             "NOT REACHED: no /api/wnunk record, so the name setter over an example-free unknown did not return");
    fold_row(&wn_tt, &wn_why, param_value_is(js, "/api/wnunk", "w", "wnDAY") &&
                              param_value_is(js, "/api/wnunk", "w", "wnOTHER"),
             "only one arm of the gate over the name's third part ran, so window.name did not read back as the "
             "unknown the setter was handed");
    const Probe rows[] = {
        { "wname-unknown-no-example", wn_tt, "/api/wnunk", SESS_EXPLORE, wn_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_wnameunk);
