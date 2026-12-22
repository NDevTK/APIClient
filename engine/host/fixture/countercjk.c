#include "test_forced_rows.h"

/* The row of the `countercjk` document (fixture/countercjk.h). */
static void probes_countercjk(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "cjk", "16_16_16_32_32_48_64_64_64_64_64_208_304_48_16_16_32_48_48_48_64_64_64_80_64_208_304_64_16_16_16"
          "_32_32_48_64_64_64_64_64_208_304_48_16_16_32_48_48_48_64_64_64_80_64_208_304_64_14.7_14.7_29.5_4"
          "4.2_44.2_44.2_44.2_58.9_44.2_63.3_48.6_141.4_288.6_107.5_16_16_16_32_32_48_32_32_32_36.5_36.5_13"
          "6.9_296.9_95.3_16_16_32_48_48_48_48_64_48_68.5_52.5_152.9_312.9_111.3" },
    };
    const char *why = NULL;
    int t = 1;

    fold_row(&t, &why, param_value_only_undriven(js, "/api/ctr/cjk", "v", R[0][1]), "a counter's text is not as wide as Chrome's");
    probes_append(tab, n, &(Probe){ "counter-style-cjk", t, "/api/ctr/cjk", SESS_EXPLORE, why }, 1);
}

TF_ROWS(probes_countercjk);
