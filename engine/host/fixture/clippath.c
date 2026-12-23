#include "test_forced_rows.h"

/* The rows of the `clippath` document (fixture/clippath.h), one a statement of the page's. */
static void probes_clippath(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "marks", "0f0%2000f%200f0%7C0f0%200f0%7C0f0%2000f%200f0%7C0f0%2000f%2000f%7C00f%200f0%200f0%7C00f%200f0%7C"
          "00f%200f0%2000f%7C0f0%2000f%200f0%7C00f%200f0%2000f%7C00f%200f0%7C00f%200f0%7C0f0%2000f%7C0f0%20"
          "00f%7C0f0%2000f%200f0%7C00f%200f0%200f0%7Cf00%200f0%2000f%7C0c3%200f0%7C0f0%2000f%7C00f%200f0%20"
          "0f0%7C0f0%200f0%7C0f0%2000f%7C0f0%2000f%7C0f0%2000f%200f0%7Cf00%200f0" },
        { "hit", "m%7Cr%7Cr%7Cr%7Cm%7Cr%7Cr%7Cr%7Cm%7Cr%7Ca%7Cr%7Cr%7CHTML%7CHTML" },
        { "support", "true%2Ctrue%2Cfalse%2Cfalse" },
    };
    static char name[COUNTOF(R)][24], addr[COUNTOF(R)][24];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "cpa-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/cpa/%s", R[i][0]);
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i][1]), "what a clip-path leaves of a box is not Chrome's");
        rows[i] = (Probe){ name[i], t, "/api/cpa/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_clippath);
