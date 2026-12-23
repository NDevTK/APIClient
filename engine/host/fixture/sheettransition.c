#include "test_forced_rows.h"

/* The rows of the `sheettransition` document (fixture/sheettransition.h), Chrome 159.0.8154.112's. */
static void probes_sheettransition(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = { { "seq", "D0.L1" }, { "n", "0" }, { "o", "0" }, { "w", "200" } };
    static const char *const NAME[] = { "sheettransition-seq", "sheettransition-n", "sheettransition-o", "sheettransition-w" };

    for (int i = 0; i < (int)COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        fold_row(&t, &w, param_value_only_undriven(js, "/api/sheettransition", R[i][0], R[i][1]),
                 "a style was made of the document while its head sheet was loading, or the sheet came before the parse ended");
        const Probe row[] = { { NAME[i], t, "/api/sheettransition", SESS_EXPLORE, w } };
        probes_append(tab, n, row, 1);
    }
}

TF_ROWS(probes_sheettransition);
