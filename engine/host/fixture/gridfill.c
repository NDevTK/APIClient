#include "test_forced_rows.h"

/* The rows of the `gridfill` document (fixture/gridfill.h): each group states how many values agreed with Chrome for
   Testing 159.0.8154.112. */
static void probes_gridfill(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *addr, *want, *why; } R[] = {
        { "gridfill-abs", "/api/gridfill/abs", "OK8", "the rows do not fill the grid as Chrome's do" },
        { "gridfill-column", "/api/gridfill/column", "OK5", "the rows do not fill the grid as Chrome's do" },
        { "gridfill-row", "/api/gridfill/row", "OK4", "the rows do not fill the grid as Chrome's do" },
        { "gridfill-area", "/api/gridfill/area", "OK3", "the rows do not fill the grid as Chrome's do" },
        { "gridfill-item", "/api/gridfill/item", "OK2", "the rows do not fill the grid as Chrome's do" },
    };
    Probe rows[COUNTOF(R)];
    char quoted[96];
    unsigned i;

    for (i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(quoted, sizeof quoted, "\"%s\"", R[i].addr);
        fold_row(&t, &w, !!strstr(js, quoted), "NOT REACHED: there is no record of the row's address");
        /* The unforced run's request: a comparison over an environment fact forks, and its equal arm would agree
           whatever the value. */
        snprintf(quoted, sizeof quoted, "https://x.test%s?v=%s", R[i].addr, R[i].want);
        fold_row(&t, &w, tf_seen_unforced(quoted), R[i].why);
        rows[i] = (Probe){ R[i].row, t, "/api/gridfill/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_gridfill);
