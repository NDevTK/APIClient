#include "test_forced_rows.h"

/* The rows of the `sheetsets` document (fixture/sheetsets.h). */
static void probes_sheetsets(const char *js, Probe *tab, int *n) {
    const char *why = NULL, *fwhy = NULL; int tt = 1, ft = 1;

    fold_value_only(&tt, &why, js, "/api/sheetsets", "on", "14", "a sheet of a set that is not preferred applies, "
                                                                 "or one of the preferred set does not");
    fold_value_only(&tt, &why, js, "/api/sheetsets", "list", "ABC-B", "a titled or alternate sheet is not listed");
    fold_value_only(&tt, &why, js, "/api/sheetsets", "dis", "0", "a sheet of another set reads as disabled");
    fold_row(&ft, &fwhy, param_value_is(js, "/api/sheetsetsend", "t", "134"),
             "the arm that enabled the alternate explicitly does not apply it");
    fold_row(&ft, &fwhy, param_value_is(js, "/api/sheetsetsend", "s", "14"),
             "the arm that wrote the sheet's flag applies the alternate");
    const Probe rows[] = { { "sheetsets-read", tt, "/api/sheetsets?on", SESS_EXPLORE, why },
                           { "sheetsets-fork", ft, "/api/sheetsetsend", SESS_EXPLORE, fwhy } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_sheetsets);
