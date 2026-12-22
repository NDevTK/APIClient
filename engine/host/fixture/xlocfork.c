#include "test_forced_rows.h"

/* The rows of the `xlocfork` document (fixture/xlocfork.h). */
static void probes_xlocfork(const char *js, Probe *tab, int *n) {
    static const char *const AT[] = { "/api/xl-done-plain", "/api/xl-done-mark" };
    static const char *const KEPT[] = { "plain", "mark" };
    const char *why = NULL;
    int tt = 1, i;

    for (i = 0; i < 2; i++) {
        fold_row(&tt, &why, param_value_only_undriven(js, AT[i], "same", "true"),
                 "NOT REACHED, or two reads of one document's Location are two objects");
        fold_row(&tt, &why, param_value_only_undriven(js, AT[i], "kept", KEPT[i]),
                 "a path's Location is not the object it kept");
        fold_row(&tt, &why, param_value_only_undriven(js, AT[i], "read", "SecurityError"),
                 "a cross-origin Location answered `pathname`");
    }
    const Probe rows[] = { { "cross-origin-location-per-path", tt, "/api/xl-done-", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_xlocfork);
