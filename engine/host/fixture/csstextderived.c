#include "test_forced_rows.h"

/* The rows of the `csstextderived` document (fixture/csstextderived.h): CSSOM §6.6.1's cssText setter over a
   value derived from environment unknowns. */
static void probes_csstextderived(const char *js, Probe *tab, int *n) {
    const char *ct_why = NULL; int ct_tt = 1;
    fold_row(&ct_tt, &ct_why, !!strstr(js, "\"/api/csstext\""),
             "NOT REACHED: no /api/csstext record, so the document aborted before its fetch");
    fold_row(&ct_tt, &ct_why, param_value_is(js, "/api/csstext", "p", "relative") &&
                              param_value_is(js, "/api/csstext", "c", "7px"),
             "CSSOM §6.6.1: a cssText over a derived value did not declare the `position` its example parses to, "
             "or a concrete cssText did not declare its `left`");
    fold_row(&ct_tt, &ct_why,
             emitted_record_has(js, "/api/csstext", "\"name\":\"l\",\"location\":\"query\",\"valueClass\":\"unknown\"") &&
             emitted_record_has(js, "/api/csstext", "\"name\":\"g\",\"location\":\"query\",\"valueClass\":\"unknown\"") &&
             emitted_record_has(js, "/api/csstext", "\"name\":\"c\",\"location\":\"query\",\"valueClass\":\"concrete\""),
             "CSSOM §6.6.1: `left` set by a cssText over a derived value read back as a plain string, or the "
             "concrete one read back as an unknown");
    const Probe rows[] = {
        { "csstext-derived-value", ct_tt, "/api/csstext", SESS_EXPLORE, ct_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_csstextderived);
