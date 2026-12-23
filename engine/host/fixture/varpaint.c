#include "test_forced_rows.h"

/* The rows of the `varpaint` document (fixture/varpaint.h), one a statement of the page's. */
static void probes_varpaint(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "0", "same" },
        { "1", "same" },
        { "2", "same" },
        { "3", "same" },
        { "4", "same" },
    };
    static char name[COUNTOF(R)][32], addr[COUNTOF(R)][32];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "varpaint-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/vpt/%s", R[i][0]);
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i][1]), "an element whose property is invalid at computed-value time is not laid out or painted as an unset one");
        rows[i] = (Probe){ name[i], t, "/api/vpt/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_varpaint);
