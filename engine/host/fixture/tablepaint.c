#include "test_forced_rows.h"

/* The rows of the `tablepaint` document (fixture/tablepaint.h), one a statement of the page's. */
static void probes_tablepaint(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "marks", "00f%20fff%20fff%200f0%7Cf00%200f0%20f00%2000f%7Cf00%20fff%20fff%20f00%20fff%7C00f%20f00%2000f%7C"
          "ff0%2000f%20f00%7Cf00%2000f%20f00%7C00f%200f0%200f0%2000f%7Cf00%200f0%200f0%20f00%200f0%200f0%20"
          "0f0%200f0%7C00f%200f0%20f00%2000f%20f00%7C00f%20f00%2000f%20f00%7C00f%2000f%20f00%2000f%7C00f%20"
          "0f0%200f0%2000f%7C0f0%20f00%200f0%2000f%7Cf00%200f0%20f00%200f0%7C0f0%2000f%20f00%7Cf00%200f0%20"
          "f00%7Cf00%2000f%7C00f%200f0" },
    };
    static char name[COUNTOF(R)][24], addr[COUNTOF(R)][24];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "tpt-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/tpt/%s", R[i][0]);
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i][1]), "a table's backgrounds and borders are not Chrome's");
        rows[i] = (Probe){ name[i], t, "/api/tpt/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_tablepaint);
