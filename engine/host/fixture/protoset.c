#include "test_forced_rows.h"

/* The rows of the `protoset` document (fixture/protoset.h): after Object.setPrototypeOf over an unknown record,
   its prototype is the one written. */
static void probes_protoset(const char *js, Probe *tab, int *n) {
    const char *p_why = NULL; int p_tt = 1;
    fold_row(&p_tt, &p_why, !!strstr(js, "\"/api/pro-set\""),
             "NOT REACHED: there is no /api/pro-set record, so setPrototypeOf over the unknown record aborted");
    fold_row(&p_tt, &p_why, param_value_only_undriven(js, "/api/pro-set", "same", "true"),
             "getPrototypeOf over the record did not answer the prototype the page set on every record");
    fold_row(&p_tt, &p_why, param_value_only_undriven(js, "/api/pro-set", "inst", "true"),
             "the record was not an instance of the class whose prototype the page set on it");
    const Probe rows[] = {
        { "pro-set", p_tt, "/api/pro-set", SESS_EXPLORE, p_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_protoset);
