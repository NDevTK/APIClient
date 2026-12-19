#include "test_forced_rows.h"

/* The rows of the `cascfork` document (fixture/cascfork.h). Each world reports `#t width-#u width-value`. */
static void probes_cascfork(const char *js, Probe *tab, int *n) {
    const char *cf_why = NULL; int cf_tt = !!strstr(js, "\"/api/cascfork\"");

    fold_row(&cf_tt, &cf_why, cf_tt,
             "NOT REACHED: there is no /api/cascfork record at all, so the document aborted before its fetch");
    fold_row(&cf_tt, &cf_why, param_value_is(js, "/api/cascfork", "r", "50-20-dark"),
             "Selectors 4 §6.1: no world where `[data-theme=\"dark\"]` holds, pins the value to `dark`, and decides `^=\"d\"` on it");
    fold_row(&cf_tt, &cf_why, param_value_is(js, "/api/cascfork", "r", "30-7-light"),
             "Selectors 4 §6.1: no world where `[data-theme=\"light\"]` holds and pins the value to `light`");
    fold_row(&cf_tt, &cf_why, param_value_count(js, "/api/cascfork", "r") == 4,
             "Selectors 4 §6.1: the cascade did not end in exactly four worlds (dark, light, and the unpinned value under each arm of `^=\"d\"`): a fifth is a world where both equalities held or a replayed answer forked again");
    const Probe rows[] = {
        { "cascade-predicate-fork", cf_tt, "/api/cascfork", SESS_EXPLORE, cf_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_cascfork);
