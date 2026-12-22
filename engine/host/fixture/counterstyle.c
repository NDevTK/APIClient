#include "test_forced_rows.h"

/* The row of the `counterstyle` document (fixture/counterstyle.h). */
static void probes_counterstyle(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "style", "14.2_8.9_8.9_8.9_8.9_8.9_17.8_17.8_35.6_14.2_17.8_17.8_17.8_17.8_17.8_17.8_17.8_35.6_14.2_8.9_3."
          "6_7.1_11.6_11.6_31.1_23.1_88.9_14.2_8.9_4.5_8.9_15.1_15.1_40.9_34.7_102.2_14.2_8.9_8.9_8.9_8.9_3"
          ".6_17.8_20.5_29.4_14.2_8.9_10.7_10.7_11.6_4.5_21.3_25.2_37.3_14.2_8.9_8.9_8.9_8.9_8.9_17.8_17.8_"
          "35.6_0_0_0_0_0_0_0_0_0_8_16_8_16_16_8_8_8_8_45.3_8_16_24_32_48_72_72_176_14.2_8.9_8_16_24_32_48_"
          "56_128_14.2_8.9_8_16_8.9_8.9_17.8_17.8_35.6_14.2_8.9_8_16_32_40_112_200_35.6" },
    };
    const char *why = NULL;
    int t = 1;

    fold_row(&t, &why, param_value_only_undriven(js, "/api/ctr/style", "v", R[0][1]), "a counter's text is not as wide as Chrome's");
    probes_append(tab, n, &(Probe){ "counter-style-representation", t, "/api/ctr/style", SESS_EXPLORE, why }, 1);
}

TF_ROWS(probes_counterstyle);
