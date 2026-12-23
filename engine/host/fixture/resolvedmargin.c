#include "test_forced_rows.h"

/* The rows of the `resolvedmargin` document (fixture/resolvedmargin.h), one a statement of the page's. */
static void probes_resolvedmargin(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "a", "0px%2C0px%2C0px%2C0px" },
        { "b", "0px%2C30px%2C0px%2C30px" },
        { "c", "0px%2C260px%2C0px%2C0px" },
        { "d", "0px%2C130px%2C0px%2C130px" },
        { "e", "0px%2C5px%2C0px%2C5px" },
        { "f", "0px%2C0px%2C0px%2C5px" },
        { "g", "1px%2C6px%2C1px%2C6px" },
        { "h", "0px%2C130px%2C0px%2C130px" },
        { "i", "0px%2C0px%2C0px%2C260px" },
        { "j", "3px%2C32px%2C3px%2C32px" },
    };
    static char name[COUNTOF(R)][32], addr[COUNTOF(R)][32];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "resolvedmargin-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/mar/%s", R[i][0]);
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i][1]), "a resolved margin is not Chrome's");
        rows[i] = (Probe){ name[i], t, "/api/mar/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_resolvedmargin);
