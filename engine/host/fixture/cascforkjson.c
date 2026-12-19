#include "test_forced_rows.h"

/* The rows of the `cascforkjson` document (fixture/cascforkjson.h). Each world reports #t's width. */
static void probes_cascforkjson(const char *js, Probe *tab, int *n) {
    const char *cj_why = NULL; int cj_tt = !!strstr(js, "\"/api/cfmember\"");

    fold_row(&cj_tt, &cj_why, cj_tt,
             "NOT REACHED: there is no /api/cfmember record at all, so the document aborted before its fetch");
    fold_row(&cj_tt, &cj_why, param_value_is(js, "/api/cfmember", "w", "50"),
             "Selectors 4 §6.1: no world where `[data-theme=\"dark\"]` holds over a record member whose type set admits an Object");
    fold_row(&cj_tt, &cj_why, param_value_is(js, "/api/cfmember", "w", "30"),
             "Selectors 4 §6.1: no world where `[data-theme=\"light\"]` holds over that member");
    fold_row(&cj_tt, &cj_why, param_value_is(js, "/api/cfmember", "w", "10"),
             "Selectors 4 §6.1: no world where neither equality holds");
    fold_row(&cj_tt, &cj_why, param_value_count_of(js, "/api/cfmember", "w", "90") == 0,
             "Selectors 4 §6.1: a world where the attribute equals both `dark` and `light`, so the holding `=` determined no string the later test read");
    const Probe rows[] = {
        { "cascade-predicate-fork-member", cj_tt, "/api/cfmember", SESS_EXPLORE, cj_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_cascforkjson);
