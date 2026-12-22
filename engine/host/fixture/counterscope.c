#include "test_forced_rows.h"

/* The row of the `counterscope` document (fixture/counterscope.h). */
static void probes_counterscope(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "scope", "17_25_33_18_17_17_17_30_38_25_17_49_57_33_33_65_65_65_18_18_17_8_18_17_25_49_41_17_29.5_37.5_25_"
          "17_25_23_23_23_18_49_57_57" },
    };
    const char *why = NULL;
    int t = 1;

    fold_row(&t, &why, param_value_only_undriven(js, "/api/ctr/scope", "v", R[0][1]), "a counter's text is not as wide as Chrome's");
    probes_append(tab, n, &(Probe){ "counter-scope", t, "/api/ctr/scope", SESS_EXPLORE, why }, 1);
}

TF_ROWS(probes_counterscope);
