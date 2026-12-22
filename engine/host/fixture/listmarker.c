#include "test_forced_rows.h"

/* The rows of the `listmarker` document (fixture/listmarker.h), one a statement of the page's. */
static void probes_listmarker(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "inside", "22_22_22_16.94_16.94_17.8_12.45_19.56_18.14_9.78_31.11_0_32.02_26.69_10.67_26.69_32_22_26.69_17."
          "8_17.8_43_0" },
        { "ordinal", "1.2.3_5.6_1.78.1.11.1.2_3.2.1_2.1.1.11_1.6.7_1.1.2.2_1.1.2.2_1.2_1.2_1.2_1.2_1.2.3_1.2_1.4.5_1.9"
          ".10_2.1_1.3_1.2.1_3.7.4_4.5_3.8.7_1.2.3" },
        { "height", "20._20._20.1_20.1_20.1_0._0._40._40.11_35._40.21_47.28_20._20.1_20.1_20._20.1_20._5._26.4_20.1_4"
          "0.21_26." },
        { "outside", "-16.8.-12.12_-17.7.-11.13_-16.8.-12.12_-18.5.-9.13_-19.5.-11.14_-26.4.-7.14_-21.4.-7.14_-21.18.-"
          "15.24_-17.3.-2.14_11.8.15.12_6.4.16.14_-16.13.-12.17_-16.8.-12.12_-16.8.-12.12_-16.8.-12.12_-16."
          "8.-12.12" },
    };
    static char name[COUNTOF(R)][24], addr[COUNTOF(R)][24];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "lm-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/lm/%s", R[i][0]);
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i][1]), "the measures or the ink are not Chrome's");
        rows[i] = (Probe){ name[i], t, "/api/lm/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_listmarker);
