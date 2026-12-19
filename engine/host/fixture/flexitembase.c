#include "test_forced_rows.h"

/* The rows of the `flexitembase` document (fixture/flexitembase.h): css-flexbox-1 §9.4 step 8.1 over a group whose
   first member is a flex container. */
static void probes_flexitembase(const char *js, Probe *tab, int *n) {
    const char *fi_why = NULL; int fi_tt = 1;
    fold_row(&fi_tt, &fi_why, !!strstr(js, "\"/api/flexitembase\""),
             "NOT REACHED: no /api/flexitembase record, so the document aborted before its fetch");
    fold_row(&fi_tt, &fi_why, param_value_is(js, "/api/flexitembase", "n1", "8") &&
                              param_value_is(js, "/api/flexitembase", "b1", "0") &&
                              param_value_is(js, "/api/flexitembase", "h1", "35"),
             "css-flexbox-1 §9.4 step 8.1: a single-line container's flex container item is not aligned to its "
             "§8.5 baseline, or the line is not the group's two maxima summed");
    fold_row(&fi_tt, &fi_why, param_value_is(js, "/api/flexitembase", "n2", "8") &&
                              param_value_is(js, "/api/flexitembase", "b2", "0") &&
                              param_value_is(js, "/api/flexitembase", "h2", "35"),
             "css-flexbox-1 §9.4 step 8.1: the same group in a multi-line container measures otherwise");
    const Probe rows[] = {
        { "flex-item-baseline", fi_tt, "/api/flexitembase", SESS_EXPLORE, fi_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_flexitembase);
