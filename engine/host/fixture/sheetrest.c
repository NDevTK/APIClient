#include "test_forced_rows.h"

/* The rows of the `sheetrest` document (fixture/sheetrest.h): a sheet whose parse suspends inside its last
   rule's declaration block answers the sheet an unsuspended parse does. */
static void probes_sheetrest(const char *js, Probe *tab, int *n) {
    const char *sr_why = NULL; int sr_tt = 1;
    fold_row(&sr_tt, &sr_why, !!strstr(js, "\"/api/sheetrest\""),
             "NOT REACHED: no /api/sheetrest record, so the document whose sheet parse suspends inside its last "
             "rule's block did not run its script");
    fold_row(&sr_tt, &sr_why, param_value_is(js, "/api/sheetrest", "n", "1") &&
                              param_value_is(js, "/api/sheetrest", "d", "1001") &&
                              param_value_is(js, "/api/sheetrest", "w", "7px") &&
                              param_value_is(js, "/api/sheetrest", "c", "7px"),
             "the sheet whose parse suspended inside its one rule's block does not read back as one rule of 1001 "
             "declarations ending in width:7px, through CSSOM and the cascade");
    const Probe rows[] = {
        { "sheet-parse-rest-in-block", sr_tt, "/api/sheetrest", SESS_EXPLORE, sr_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_sheetrest);
