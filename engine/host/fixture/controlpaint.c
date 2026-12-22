#include "test_forced_rows.h"

/* The rows of the `controlpaint` document (fixture/controlpaint.h): each group's values, as Chrome for Testing
   159.0.8154.112 answers them. */
static void probes_controlpaint(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *addr, *want, *why; } R[] = {
        { "controlpaint-iframe", "/api/cp/iframe", "304,154,300,150,2_300,150,300,150,0_304,154,300,150,2_300,150,300,150,0_310,160,300,150,5_inset_104,54,100,50,2",
          "a control's or an iframe's box is not Chrome's" },
        { "controlpaint-fields", "/api/cp/fields", "207,23,199,19,4_207,23,199,19,4_207,23,199,19,4_72,23,64,19,4_201,40,199,38,1_66,57,64,55,1",
          "a control's or an iframe's box is not Chrome's" },
        { "controlpaint-marks", "/api/cp/marks", "13,13,13,13,0_13,13,13,13,0_30,20,30,20,0",
          "a control's or an iframe's box is not Chrome's" },
        { "controlpaint-labels", "/api/cp/labels", "36,23,32,19,2_36,23,32,19,2_57,21,55,19,1",
          "a control's or an iframe's box is not Chrome's" },
    };
    Probe rows[COUNTOF(R)];
    char quoted[256];
    unsigned i;

    for (i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(quoted, sizeof quoted, "\"%s\"", R[i].addr);
        fold_row(&t, &w, !!strstr(js, quoted), "NOT REACHED: there is no record of the row's address");
        /* The unforced run's request, whose address holds each environment fact's example. */
        snprintf(quoted, sizeof quoted, "https://x.test%s?v=%s", R[i].addr, R[i].want);
        fold_row(&t, &w, tf_seen_unforced(quoted), R[i].why);
        rows[i] = (Probe){ R[i].row, t, "/api/cp/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_controlpaint);
