#include "test_forced_rows.h"

/* The rows of the `flexratio` document (fixture/flexratio.h): css-flexbox-1 §9.4 step 7 for a replaced item. */
static void probes_flexratio(const char *js, Probe *tab, int *n) {
    const char *fr_why = NULL; int fr_tt = 1;
    fold_row(&fr_tt, &fr_why, !!strstr(js, "\"/api/flexratio\""),
             "NOT REACHED: no /api/flexratio record, so the document aborted before its fetch");
    fold_row(&fr_tt, &fr_why, param_value_is(js, "/api/flexratio", "f1", "50") &&
                              param_value_is(js, "/api/flexratio", "f2", "30"),
             "css-flexbox-1 §9.4 step 7: a 100px-wide 2:1 svg or a 60px-wide 2:1 canvas flex item is not half its "
             "width tall");
    fold_row(&fr_tt, &fr_why, param_value_is(js, "/api/flexratio", "f3", "60") &&
                              param_value_is(js, "/api/flexratio", "f4", "100"),
             "css-flexbox-1 §9.4 step 7: a 2:1 canvas flexed to 120px or a viewBox-only svg flexed to 200px is not "
             "its used main size through the ratio tall");
    const Probe rows[] = {
        { "flex-replaced-cross-size", fr_tt, "/api/flexratio", SESS_EXPLORE, fr_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_flexratio);
