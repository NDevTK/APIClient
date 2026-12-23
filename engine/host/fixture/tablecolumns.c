#include "test_forced_rows.h"

/* The rows of the `tablecolumns` document (fixture/tablecolumns.h), one a statement of the page's. */
static void probes_tablecolumns(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "widths", "40-40.200-200.40-560.40-560.40-360.200-200.200-200.80-80.100-100-300.60-30-60.383-97-20.250-250."
          "200-300.40-153-307.164-92-244.40-30-60.150-150.67-33_100.40-60_100.160-80-160_240-160" },
        { "declared", "67-33_100.133-67_200.40-60_100.120-280.40-93.267-133.133-133-133.80-80-5.129-258-13.50-100-5.0-2"
          "00.185-185.40-40.710-300.40-40.40-560.100-20.40-20.100-20" },
        { "spans", "150-20.100-20.100-100-5.100-30-5.120-120-160.100_100_100.120-280_120_120.40-20.60-20.30-60-5_100"
          "-5.20-230-10_260-10.250-50_200-50.133-213-53_400.83-196-30_310.80-20.30-20.0-300.0-290-10" },
        { "nested", "80.70.70" },
    };
    static char name[COUNTOF(R)][24], addr[COUNTOF(R)][24];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "tcol-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/tcol/%s", R[i][0]);
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i][1]), "an automatic table's columns are not as wide as Chrome's");
        rows[i] = (Probe){ name[i], t, "/api/tcol/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_tablecolumns);
