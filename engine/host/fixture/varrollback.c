#include "test_forced_rows.h"

/* The rows of the `varrollback` document (fixture/varrollback.h), one a statement of the page's. */
static void probes_varrollback(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "0", "grid%7Crgb(255%2C%200%2C%200)%7C1262px%7C1px%7Cordinal" },
        { "1", "block%7C40px%7C16px" },
        { "2", "rgb(0%2C%200%2C%20255)" },
        { "3", "1264px" },
        { "4", "3px%7C3px" },
        { "5", "1px" },
        { "6", "rgb(1%2C%202%2C%203)" },
        { "7", "rgb(0%2C%200%2C%200)" },
        { "8", "7px" },
        { "9", "700" },
        { "10", "grid" },
        { "11", "16px%7C0px" },
        { "12", "block" },
        { "13", "inline" },
    };
    static char name[COUNTOF(R)][32], addr[COUNTOF(R)][32];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "varrollback-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/vrb/%s", R[i][0]);
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i][1]), "a substituted roll-back keyword did not roll the cascade back as Chrome does");
        rows[i] = (Probe){ name[i], t, "/api/vrb/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_varrollback);
