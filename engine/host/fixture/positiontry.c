#include "test_forced_rows.h"

/* The rows of the `positiontry` document (fixture/positiontry.h): CSS Anchor Positioning 1 §6.4's @position-try
   rule and §8.1's CSSPositionTryRule and CSSPositionTryDescriptors, read as Chrome 155 reads them. */
static void probes_positiontry(const char *js, Probe *tab, int *n) {
    const char *pt_why = NULL;
    int pt_tt = 1;
    fold_row(&pt_tt, &pt_why, !!strstr(js, "\"/api/positiontry\""),
             "NOT REACHED: no /api/positiontry record, so the document aborted before its fetch");
    fold_row(&pt_tt, &pt_why, param_value_is(js, "/api/positiontry", "v", "PTOK"),
             "an @position-try rule's CSSOM did not answer as Chrome 155 does (the record carries PTBAD: with the "
             "readings that answered)");
    const Probe rows[] = {
        { "css-position-try-rule", pt_tt, "/api/positiontry", SESS_EXPLORE, pt_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_positiontry);
