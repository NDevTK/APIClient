#include "test_forced_rows.h"

/* The row of the `lexskip` document (fixture/lexskip.h): a bracket lookahead's misread leaves no throw standing
   past the script, and the program it scanned runs as Chrome runs it. */
static void probes_lexskip(const char *js, Probe *tab, int *n) {
    const char *l_why = NULL; int l_tt = 1;
    fold_row(&l_tt, &l_why, !!strstr(js, "\"/api/lexskip"),
             "NOT REACHED: there is no /api/lexskip record, so the document aborted first (a bracket lookahead's "
             "token-read throw left standing past the script)");
    fold_row(&l_tt, &l_why, param_value_only_undriven(js, "/api/lexskip", "ok", "1"),
             "the scanned function did not run as Chrome runs it (ok=1)");
    const Probe rows[] = {
        { "lexskip", l_tt, "/api/lexskip", SESS_EXPLORE, l_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_lexskip);
