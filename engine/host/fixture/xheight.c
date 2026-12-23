#include "test_forced_rows.h"

/* The rows of the `xheight` document (fixture/xheight.h), one a statement of the page's. */
static void probes_xheight(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "a", "1056.64px%2011.71875%200%2060" },
        { "b", "917.969px%2012.40625%200%2060" },
        { "c", "1093.75px%2011.53125%200%2060" },
        { "d", "1086px%2012.5625%200%2060" },
        { "m", "false,true" },
    };
    static char name[COUNTOF(R)][32], addr[COUNTOF(R)][32], msg[COUNTOF(R)][800], got[700];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "xheight-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/xheight/%s", R[i][0]);
        if (!param_value_only_undriven(js, addr[i], "v", R[i][1])) {
            param_undriven_values(js, addr[i], "v", got, sizeof got);
            snprintf(msg[i], sizeof msg[i], "is not Chrome's: `%s`", got);
            fold_row(&t, &w, 0, msg[i]);
        }
        rows[i] = (Probe){ name[i], t, "/api/xheight/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_xheight);
