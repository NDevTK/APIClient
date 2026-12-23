#include "test_forced_rows.h"

/* The rows of the `svgimagepaint` document (fixture/svgimagepaint.h), one a statement of the page's. */
static void probes_svgimagepaint(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "marks", "0f0%20f00%2000f%7C0f0%20f00%2000f%7Cf00%2000f%200f0%200f0%7Cf00%2000f%20f00%2000f%7Cf00%2000f%7C"
          "f00%2000f%7Cf00%2000f%20f00%2000f%7C0f0%20f00%2000f%7C0f0%20f00%2000f%7C00f%20f00%20f00%200f0%20"
          "00f%2000f%200f0%7C30c%2000f%7C00f%2000f%200f0%7C0f0%20f00%7C0f0%2000f%200f0" },
    };
    static char name[COUNTOF(R)][24], addr[COUNTOF(R)][24];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "sgp-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/sgp/%s", R[i][0]);
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i][1]), "the pixels of an SVG image are not Chrome\'s");
        rows[i] = (Probe){ name[i], t, "/api/sgp/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_svgimagepaint);
