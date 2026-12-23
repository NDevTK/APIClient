#include "test_forced_rows.h"

/* The rows of the `flexcolumn` document (fixture/flexcolumn.h), one a statement of the page's. */
static void probes_flexcolumn(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "0-0", "36,24,12" },
        { "0-1", "36,24,12" },
        { "0-2", "36,24,12" },
        { "0-3", "36,24,12" },
        { "0-4", "0,0,0" },
        { "0-5", "60,30,30" },
        { "0-6", "36,24,12" },
        { "0-7", "40,20,20" },
        { "0-8", "30,15,15" },
        { "0-9", "36,24,12" },
        { "0-10", "36,24,12" },
        { "1-0", "60,36,24" },
        { "1-1", "60,30,30" },
        { "1-2", "60,30,30" },
        { "1-3", "60,36,24" },
        { "1-4", "60,30,30" },
        { "1-5", "60,30,30" },
        { "1-6", "60,36,24" },
        { "1-7", "60,30,30" },
        { "1-8", "60,15,15" },
        { "1-9", "60,24,12" },
        { "1-10", "60,36,24" },
        { "2-0", "30,24,12" },
        { "2-1", "30,24,12" },
        { "2-2", "30,24,12" },
        { "2-3", "30,24,12" },
        { "2-4", "0,0,0" },
        { "2-5", "30,15,15" },
        { "2-6", "30,24,12" },
        { "2-7", "30,20,20" },
        { "2-8", "30,15,15" },
        { "2-9", "30,24,12" },
        { "2-10", "30,24,12" },
        { "3-0", "60,30,30" },
        { "3-1", "60,30,30" },
        { "3-2", "60,30,30" },
        { "3-3", "60,36,24" },
        { "3-4", "60,30,30" },
        { "3-5", "60,30,30" },
        { "3-6", "60,30,30" },
        { "3-7", "60,30,30" },
        { "3-8", "60,15,15" },
        { "3-9", "60,18,18" },
        { "3-10", "60,30,30" },
    };
    static char name[COUNTOF(R)][32], addr[COUNTOF(R)][32];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "flexcolumn-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/fxc/%s", R[i][0]);
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i][1]), "a column flex container of automatic height is its items' hypothetical main sizes");
        rows[i] = (Probe){ name[i], t, "/api/fxc/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_flexcolumn);
