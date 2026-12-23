#include "test_forced_rows.h"

/* The rows of the `shadowhide` document (fixture/shadowhide.h), one a statement of the page's. */
static void probes_shadowhide(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "none", "transitioncancel%3Ap%20transitioncancel%3As%20transitioncancel%3Al%20animationcancel%3Aai%201%2C"
          "3%2C0%2C0" },
    };
    static char name[COUNTOF(R)][32], addr[COUNTOF(R)][32];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "shadowhide-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/shd/%s", R[i][0]);
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i][1]), "what display none on a shadow host cancels is not Chrome's");
        rows[i] = (Probe){ name[i], t, "/api/shd/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_shadowhide);
