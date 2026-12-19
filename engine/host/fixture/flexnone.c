#include "test_forced_rows.h"

/* The rows of the `flexnone` document (fixture/flexnone.h): a `display: none` child of a `column` flex
   container is no flex item, so its auto height does not ask for one. */
static void probes_flexnone(const char *js, Probe *tab, int *n) {
    const char *fn_why = NULL; int fn_tt = 1;
    fold_row(&fn_tt, &fn_why, !!strstr(js, "\"/api/flexnone\""),
             "NOT REACHED: no /api/flexnone record, so the document aborted before its fetch");
    fold_row(&fn_tt, &fn_why, param_value_is(js, "/api/flexnone", "i", "10") &&
                              param_value_is(js, "/api/flexnone", "o", "20"),
             "css-flexbox-1 §9.9.1: a `column` container whose items are one 10px box and a `display: none` "
             "child is not 10px tall, or its 5px-padded container is not 20px");
    const Probe rows[] = {
        { "flex-none-child", fn_tt, "/api/flexnone", SESS_EXPLORE, fn_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_flexnone);
