#include "test_forced_rows.h"

/* The rows of the `controlpaint` document (fixture/controlpaint.h): each group states how many values agreed with Chrome for
   Testing 159.0.8154.112. */
static void probes_controlpaint(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *addr, *want, *why; } R[] = {
        { "controlpaint-iframe", "/api/cp/iframe", "OK7", "a control's or an iframe's box is not Chrome's" },
        { "controlpaint-fields", "/api/cp/fields", "OK6", "a control's or an iframe's box is not Chrome's" },
        { "controlpaint-marks", "/api/cp/marks", "OK3", "a control's or an iframe's box is not Chrome's" },
        { "controlpaint-labels", "/api/cp/labels", "OK3", "a control's or an iframe's box is not Chrome's" },
    };
    Probe rows[COUNTOF(R)];
    char quoted[64];
    unsigned i;

    for (i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(quoted, sizeof quoted, "\"%s\"", R[i].addr);
        fold_row(&t, &w, !!strstr(js, quoted), "NOT REACHED: there is no record of the row's address");
        fold_row(&t, &w, param_value_is(js, R[i].addr, "v", R[i].want), R[i].why);
        rows[i] = (Probe){ R[i].row, t, "/api/cp/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_controlpaint);
