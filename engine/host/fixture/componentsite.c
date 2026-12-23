#include "test_forced_rows.h"

/* The rows of the `componentsite` document (fixture/componentsite.h), one a statement of the page's. */
static void probes_componentsite(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "parts", "1.2.90.3.5.90.90.90.91.92.15.11.10.80.80_7_5.2.90.90.5.90.90.90.91.92.15.80.80.5.80" },
        { "selector", "%3A%3Apart(a)%7C%3A%3Apart(a%20b)%7C-%7C-%7C-%7Ca%20%3A%3Apart(a)%7C-%7C-%7C%3Ais()%7C-%7C%3Ahos"
          "t%3A%3Apart(a)%7C%3A%3Apart(A)%7C%3A%3Apart(a)%3Ahover%3A%3Abefore%7C-%7C%3A%3Apart(a)%3Achecked"
          "%7C%3A%3Apart(a)%3Anot(%3Afocus)%7C-%7C-" },
        { "import", "1111.1111.1111.0010.0000" },
        { "order", "300_10_50.0_10_100.300_0_50.100_10_200.100_0_200.50_0_60.0_0_50.0_20_50.0_0_96.0_0_138" },
    };
    static char name[COUNTOF(R)][24], addr[COUNTOF(R)][24];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "csite-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/csite/%s", R[i][0]);
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i][1]), "a component site's page is not styled, copied or placed as Chrome's");
        rows[i] = (Probe){ name[i], t, "/api/csite/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_componentsite);
