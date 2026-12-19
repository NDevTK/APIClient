#include "test_forced_rows.h"

/* The rows of the `flexanonbase` document (fixture/flexanonbase.h): css-flexbox-1 §8.5's baseline from §4's
   anonymous item. */
static void probes_flexanonbase(const char *js, Probe *tab, int *n) {
    const char *fa_why = NULL; int fa_tt = 1;
    fold_row(&fa_tt, &fa_why, !!strstr(js, "\"/api/flexanonbase\""),
             "NOT REACHED: no /api/flexanonbase record, so the document aborted before its fetch");
    fold_row(&fa_tt, &fa_why, param_value_is(js, "/api/flexanonbase", "d1", "0") &&
                              param_value_is(js, "/api/flexanonbase", "d2", "0"),
             "css-flexbox-1 §8.5: an inline-flex container whose only item is anonymous text does not stand at "
             "the height of the same container with the text in an element item");
    const Probe rows[] = {
        { "flex-anonymous-baseline", fa_tt, "/api/flexanonbase", SESS_EXPLORE, fa_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_flexanonbase);
