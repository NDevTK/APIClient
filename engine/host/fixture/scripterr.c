#include "test_forced_rows.h"

/* The rows of the `scripterr` document (fixture/scripterr.h): the order its window `load` listener reported on the
   page's own run, every value Chrome 153.0.8010.12's. */
static void probes_scripterr(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *param, *want, *why; } R[] = {
        { "scripterr-deferred", "seq", "E.Em.K.D",
          "HTML §4.12.1.1 execute the script element step 4 did not fire `error` at a deferred script whose load "
          "failed before the next deferred script ran (K) and DOMContentLoaded (D)" },
        { "scripterr-inorder", "dyn", "E.Em.K",
          "HTML §4.12.1.1 execute the script element step 4 did not fire `error` at an in-order inserted script "
          "whose load failed before the next one ran (K)" },
    };

    for (int i = 0; i < (int)COUNTOF(R); i++) {
        const char *why = NULL; int tt = 1;
        fold_row(&tt, &why, !!strstr(js, "\"/api/scripterr\""),
                 "NOT REACHED: the window's load listener made no request");
        fold_row(&tt, &why, param_value_only_undriven(js, "/api/scripterr", R[i].param, R[i].want), R[i].why);
        const Probe row[] = { { R[i].row, tt, "/api/scripterr", SESS_EXPLORE, why } };
        probes_append(tab, n, row, 1);
    }
}

TF_ROWS(probes_scripterr);
