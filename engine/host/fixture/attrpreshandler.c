#include "test_forced_rows.h"

/* The rows of the `attrpreshandler` document (fixture/attrpreshandler.h). */
static void probes_attrpreshandler(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;
    fold_row(&tt, &why, !!strstr(js, "\"/api/onclickattr\""),
             "NOT REACHED: there is no /api/onclickattr record, so the document aborted before its frame");
    fold_row(&tt, &why, param_value_is(js, "/api/onclickattr", "t", "function") &&
                        param_value_is(js, "/api/onclickattr", "a", "empty"),
             "HTML §8.1.8.1: a parsed `<div onclick>` is not a handler holding the empty string");
    const Probe rows[] = {
        { "attrpres-handler", tt, "/api/onclickattr", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_attrpreshandler);
