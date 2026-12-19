#include "test_forced_rows.h"

/* The rows of the `flexreplaced` document (fixture/flexreplaced.h): each svg's border box, WxH; Chrome
   155.0.8059.84 and Firefox 158.0.1 give every value they expect. */
static void probes_flexreplaced(const char *js, Probe *tab, int *n) {
    static const struct { const char *key, *want, *why; } ROWS[] = {
        { "f1", "15x15", "css-flexbox-1 §9.2 arm A: the sized icon is not its declared 1em x 1em" },
        { "f2", "40x20", "css-flexbox-1 §9.2 arm B: the base size is not the cross size through the ratio" },
        { "f4", "40x20", "css-flexbox-1 §9.2 arm B: a column's base size is not the width through the ratio" },
        { "f5", "30x20", "css-flexbox-1 §4.5: the specified size suggestion does not cap the minimum" },
    };
    const char *fr_why = NULL; int fr_tt = !!strstr(js, "\"/api/flexreplaced\"");
    unsigned i;

    fold_row(&fr_tt, &fr_why, fr_tt,
             "NOT REACHED: there is no /api/flexreplaced record at all, so the document aborted before its fetch");
    for (i = 0; i < COUNTOF(ROWS); i++)
        fold_row(&fr_tt, &fr_why, param_value_is(js, "/api/flexreplaced", ROWS[i].key, ROWS[i].want), ROWS[i].why);
    const Probe rows[] = {
        { "flex-replaced-item", fr_tt, "/api/flexreplaced", SESS_EXPLORE, fr_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_flexreplaced);
