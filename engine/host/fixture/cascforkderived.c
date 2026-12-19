#include "test_forced_rows.h"

/* The rows of the `cascforkderived` document (fixture/cascforkderived.h). Each world reports #u's width. */
static void probes_cascforkderived(const char *js, Probe *tab, int *n) {
    const char *cd_why = NULL; int cd_tt = !!strstr(js, "\"/api/cfderived\"");

    fold_row(&cd_tt, &cd_why, cd_tt,
             "NOT REACHED: there is no /api/cfderived record at all, so the document aborted before its fetch");
    fold_row(&cd_tt, &cd_why, param_value_is(js, "/api/cfderived", "w", "20"),
             "Selectors 4 §6.1: no world where `[data-mode=\"m-wide\"]` holds over a concatenation");
    fold_row(&cd_tt, &cd_why, param_value_is(js, "/api/cfderived", "w", "7"),
             "Selectors 4 §6.1: no world where `[data-mode=\"m-slim\"]` holds over that concatenation");
    fold_row(&cd_tt, &cd_why, param_value_is(js, "/api/cfderived", "w", "5"),
             "Selectors 4 §6.1: no world where neither equality holds");
    fold_row(&cd_tt, &cd_why, param_value_count_of(js, "/api/cfderived", "w", "90") == 0,
             "Selectors 4 §6.1: a world where the attribute equals both `m-wide` and `m-slim`, so the holding `=` determined no string the later test read");
    const Probe rows[] = {
        { "cascade-predicate-fork-derived", cd_tt, "/api/cfderived", SESS_EXPLORE, cd_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_cascforkderived);
