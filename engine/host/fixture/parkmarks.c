#include <stdio.h>
#include <string.h>

#include "test_forced_rows.h"

/* The rows of the `parkmarks` document (fixture/parkmarks.h). */
static void probes_parkmarks(const char *js, Probe *tab, int *n) {
    const char *why = NULL, *cold = strstr(js, "\"_cold\":{"), *rebuilt = cold ? strstr(cold, "\"rebuilt\":") : NULL;
    int tt = 1;

    fold_row(&tt, &why, rebuilt != NULL && strncmp(rebuilt, "\"rebuilt\":0", 11) != 0,
             "NOT REACHED: RAM pressure rebuilt no member, so no request followed a park");
    fold_row(&tt, &why, param_value_is(js, "/api/pm-held", "at", "11"),
             "NOT REACHED: the arm over the hash did not run its timers to the last request");
    for (int at = 0; at < 12; at++) {
        char lit[8];

        snprintf(lit, sizeof lit, "%d", at);
        fold_row(&tt, &why, !param_unforced_is(js, "/api/pm-held", "at", lit),
                 "a request of the arm the hash's example contradicts was stated as the page's own act");
    }
    const Probe rows[] = { { "park-marks", tt, "/api/pm-held", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_parkmarks);
