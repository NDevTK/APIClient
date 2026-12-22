#include "test_forced_rows.h"

/* The rows of the `listimage` document (fixture/listimage.h), one a statement of the page's. */
static void probes_listimage(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "inside", "19_22_0_19_19" },
        { "outside", "-19.7.-8.14_7.7.18.14_-16.8.-12.12_99.99.-99.-99_-19.7.-8.14_-16.8.-12.12_99.99.-99.-99_99.99.-9"
          "9.-99" },
    };
    static char name[COUNTOF(R)][24], addr[COUNTOF(R)][24];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "limg-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/limg/%s", R[i][0]);
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i][1]), "the measures or the ink are not Chrome's");
        rows[i] = (Probe){ name[i], t, "/api/limg/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_listimage);
