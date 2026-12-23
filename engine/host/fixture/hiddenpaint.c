#include "test_forced_rows.h"

/* The rows of the `hiddenpaint` document (fixture/hiddenpaint.h), one a statement of the page's. */
static void probes_hiddenpaint(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "marks", "00ff00%7C0000ff%2000ff00%7C00ff00%2000ff00%2000ff00%7C00ff00%2000ff00%7C00ff00%200000ff%7C0000ff"
          "%2000ff00%7C0000ff%2000ff00%7C0000ff%2000ff00%7Cff0000%2000ff00%7C00ff00%200000ff%7C00ff00%7C00f"
          "f00%2000ff00%7C0000ff%2000ff00%7C00ff00%7C00ff00%200000ff%2000ff00%7C0000ff%2000ff00%7C00ff00%7C"
          "0000ff%200000ff%7C00ff00%7Cff0000%7Cff0000%7C00ff00%7C0000ff%7C0000ff%7C0000ff%7C00ff00%7C00ff00"
          "%7C0000ff%7C0000ff%2000ff00" },
        { "computed", "visible%7Cvisible%7Chidden%7Chidden%7Chidden" },
        { "hit", "u%7Cw%7Cr%7CHTML" },
    };
    static char name[COUNTOF(R)][24], addr[COUNTOF(R)][24];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "visp-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/visp/%s", R[i][0]);
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i][1]), "what a hidden box paints is not Chrome's");
        rows[i] = (Probe){ name[i], t, "/api/visp/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_hiddenpaint);
