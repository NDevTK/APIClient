#include "test_forced_rows.h"

/* The rows of the `linksheet` document (fixture/linksheet.h), every value Chrome 159.0.8154.112's. */
static void probes_linksheet(const char *js, Probe *tab, int *n) {
    const char *why = NULL, *fwhy = NULL; int tt = 1, ft = 1;

    fold_value_only(&tt, &why, js, "/api/linksheet", "seq", "n.own.ls2.css.SecurityError.1.s0.n.n",
                    "a link's `sheet` is not its associated style sheet, or its rules are readable where the "
                    "origin-clean flag is unset");
    fold_row(&ft, &fwhy, param_value_is(js, "/api/linksheetend", "y", "s4"),
             "the arm that kept the link does not read its sheet");
    fold_row(&ft, &fwhy, param_value_is(js, "/api/linksheetend", "y", "n3"),
             "the arm that removed the link still reads its sheet, or the Document lists it");
    const Probe rows[] = { { "linksheet-read", tt, "/api/linksheet?seq", SESS_EXPLORE, why },
                           { "linksheet-fork", ft, "/api/linksheetend", SESS_EXPLORE, fwhy } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_linksheet);
