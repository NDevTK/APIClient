#include "test_forced_rows.h"

/* The rows of the `linkrest` document (fixture/linkrest.h): a linked style sheet more than a work quantum long
   reads back whole through CSSOM and the cascade. */
static void probes_linkrest(const char *js, Probe *tab, int *n) {
    const char *lr_why = NULL; int lr_tt = 1;
    fold_row(&lr_tt, &lr_why, !!strstr(js, "\"/api/linkrest\""),
             "NOT REACHED: no /api/linkrest record, so the document whose linked sheet is longer than a work "
             "quantum never read its sheet back");
    fold_row(&lr_tt, &lr_why, param_value_is(js, "/api/linkrest", "n", "10001") &&
                              param_value_is(js, "/api/linkrest", "f", ".lr0000") &&
                              param_value_is(js, "/api/linkrest", "w", "7px") &&
                              param_value_is(js, "/api/linkrest", "c", "7px"),
             "the linked sheet does not read back as 10001 rules from .lr0000 to one of width:7px, through CSSOM "
             "and the cascade");
    const Probe rows[] = {
        { "link-sheet-rest", lr_tt, "/api/linkrest", SESS_EXPLORE, lr_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_linkrest);
