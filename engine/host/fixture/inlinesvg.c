#include "test_forced_rows.h"

/* The rows of the `inlinesvg` document (fixture/inlinesvg.h), one a statement of the page's. */
static void probes_inlinesvg(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "once", "ffffff%200000ff%20ffffff" },
        { "block", "ffffff%200000ff%200000ff" },
        { "flex", "ffffff%2000ffff%200000ff" },
        { "line", "ffffff%200000ff" },
        { "round", "00ff00%2000ff00%200000ff" },
        { "visible", "0000ff%200000ff" },
        { "border", "ffffff%200000ff%2000ff00" },
        { "over", "00ff00%2000ff00%200000ff" },
        { "none", "00ff00%2000ff00" },
    };
    static char name[COUNTOF(R)][64], addr[COUNTOF(R)][64], msg[COUNTOF(R)][800], got[700];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "inlinesvg-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/isvg/%s", R[i][0]);
        if (!param_value_only_undriven(js, addr[i], "v", R[i][1])) {
            param_undriven_values(js, addr[i], "v", got, sizeof got);
            snprintf(msg[i], sizeof msg[i], "an svg in a page is not painted as Chrome paints it: `%s`", got);
            fold_row(&t, &w, 0, msg[i]);
        }
        rows[i] = (Probe){ name[i], t, "/api/isvg/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_inlinesvg);
