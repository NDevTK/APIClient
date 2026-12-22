#include "test_forced_rows.h"

/* The row of the `counterauthor` document (fixture/counterauthor.h). */
static void probes_counterauthor(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "author", "8_16_24_8_24_16_11.6_10.7_11.6_11.6_6.2_8.9_12.5_17.8_8.9_8.9_8.9_17.8_8.9_8.9_17.8_28.5_8.9_28."
          "5_14.2_9.8_8.9_8.9_35.6_35.6_44.5_11.6_8.9_11.6_17.8_11.6_11.6_8.9_8.9_8.9_26.7_24.9_8.9_8.9_8.9"
          "_32_26.7_68.5_41.8_8.9_32.9_8.9_55.1_8.9_44.5_37.4_8.9_8.9_5.3_8.9_10.7_21.3_26.7_11.6_12.1_14.2"
          "_16_24_8_8.9_16_22.2_32" },
    };
    const char *why = NULL;
    int t = 1;

    fold_row(&t, &why, param_value_only_undriven(js, "/api/ctr/author", "v", R[0][1]), "a counter's text is not as wide as Chrome's");
    probes_append(tab, n, &(Probe){ "counter-style-author", t, "/api/ctr/author", SESS_EXPLORE, why }, 1);
}

TF_ROWS(probes_counterauthor);
