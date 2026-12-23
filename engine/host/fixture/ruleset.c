#include "test_forced_rows.h"

/* The rows of the `ruleset` document (fixture/ruleset.h), one a statement of the page's. */
static void probes_ruleset(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "keys", "10.2.3.2.4.5.6.7.8.1.9.1.11.1.11.1.12.13.13.14.15.1.16.30.3.1.3.17" },
        { "ancestors", "12.18.1.1.1.19.1.1.1.20.1.1.1.1.1.21.1.1.1.22.1.23.25.24.1.26.28.27.1.1_auto.41.auto.40.42.43" },
        { "edits", "51.50.52.20.52.20.53.20.53.54.20.54.20.54.20.55.20" },
        { "specificity", "1.1.1.0.1.1.1.1.0.0.1.0.1.1.1.1.1.1.1.0" },
        { "quirks", "BackCompat.4.4.6.6.2.1.1" },
    };
    static char name[COUNTOF(R)][24], addr[COUNTOF(R)][24];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "rset-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/rset/%s", R[i][0]);
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i][1]), "the winning rules are not Chrome's");
        rows[i] = (Probe){ name[i], t, "/api/rset/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_ruleset);
