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
    /* §6.6.1's two writes over a rule whose context refuses `!important`: setProperty's priority stands and
       cssText's parse refuses it, on an @position-try and a keyframe alike, as Chrome 155 answers. */
    const char *imp_why = NULL;
    int imp_tt = 1;
    fold_row(&imp_tt, &imp_why, !!strstr(js, "\"/api/positiontryimp\""),
             "NOT REACHED: no /api/positiontryimp record, so the document aborted before its second fetch");
    fold_row(&imp_tt, &imp_why, param_value_is(js, "/api/positiontryimp", "v", "PTIMPOK"),
             "a setProperty priority or a cssText `!important` on a restricted rule's block did not answer as "
             "Chrome 155 does (the record carries PTIMPBAD: with the readings that answered)");
    const Probe rows[] = {
        { "css-position-try-rule", pt_tt, "/api/positiontry", SESS_EXPLORE, pt_why },
        { "css-restricted-block-importance", imp_tt, "/api/positiontryimp", SESS_EXPLORE, imp_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_positiontry);
