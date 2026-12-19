#include "test_forced_rows.h"

/* The rows of the `flexfloat` document. */
static void probes_flexfloat(const char *js, Probe *tab, int *n) {
    /* css-flexbox-1 §3: a floated flex item is placed by flex layout, after the 30px item before it
       (fixture/flexfloat.h). */
    const char *ffloat_why = NULL; int ffloat_tt = 1;
    fold_row(&ffloat_tt, &ffloat_why, !!strstr(js, "\"/api/flexfloat\""),
             "NOT REACHED: there is no /api/flexfloat record at all — the document aborted placing the flex item "
             "as a float, whose containing block chain never meets the context root");
    fold_row(&ffloat_tt, &ffloat_why, param_value_is(js, "/api/flexfloat", "x", "30"),
             "css-flexbox-1 §3: the floated flex item does not start where the first flex item ends");
    const Probe rows[] = {
        { "flex-item-float-ignored", ffloat_tt, "/api/flexfloat", SESS_EXPLORE, ffloat_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_flexfloat);
