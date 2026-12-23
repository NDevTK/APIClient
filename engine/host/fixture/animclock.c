#include "test_forced_rows.h"

/* The rows of the `animclock` document (fixture/animclock.h), one a statement of the page's. */
static void probes_animclock(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "near", "true" },
        { "moves", "true" },
        { "style", "true" },
        { "one", "true" },
        { "state", "running" },
        { "next", "true" },
        { "waapi", "true" },
        { "iter", "true" },
        { "late", "true" },
        { "each", "true" },
        { "target", "true" },
    };
    static char name[COUNTOF(R)][32], addr[COUNTOF(R)][32];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "animclock-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/acl/%s", R[i][0]);
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i][1]), "an endless animation's time is not where its frames would have put it");
        rows[i] = (Probe){ name[i], t, "/api/acl/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_animclock);
