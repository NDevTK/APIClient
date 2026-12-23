#include "test_forced_rows.h"

/* The rows of the `displaylockpaint` document (fixture/displaylockpaint.h), one a statement of the page's. */
static void probes_displaylockpaint(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "h", "0000ff%200000ff%200000ff" },
        { "b", "00ff00%20ffffff%20ffffff" },
        { "s", "00ffff" },
        { "a", "ffff00%20ffff00%20ffffff%200000ff" },
        { "i", "ffff00%20ffffff%20ffffff%20ffffff" },
        { "u", "00ff00%2000ff00%200000ff%20ffffff" },
        { "t", "ff00ff%20000000" },
        { "o", "0000ff%20ffffff%200000ff%20ffffff" },
    };
    static char name[COUNTOF(R)][64], addr[COUNTOF(R)][64], msg[COUNTOF(R)][800], got[700];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "displaylockpaint-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/dlockpaint/%s", R[i][0]);
        if (!param_value_only_undriven(js, addr[i], "v", R[i][1])) {
            param_undriven_values(js, addr[i], "v", got, sizeof got);
            snprintf(msg[i], sizeof msg[i], "is not Chrome's: `%s`", got);
            fold_row(&t, &w, 0, msg[i]);
        }
        rows[i] = (Probe){ name[i], t, "/api/dlockpaint/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_displaylockpaint);
