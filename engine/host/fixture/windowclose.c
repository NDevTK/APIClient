#include "test_forced_rows.h"

/* The rows of the `windowclose` document. */
static void probes_windowclose(const char *js, Probe *tab, int *n) {
    const char *winclose_why = NULL;
 int winclose_tt = 1;
    fold_row(&winclose_tt, &winclose_why, !!strstr(js, "\"/api/winclose\""),
             "NOT REACHED: there is no /api/winclose record at all, so this run did not answer the statement");
    fold_row(&winclose_tt, &winclose_why, param_value_is(js, "/api/winclose", "v", "S"),
             "§7.2.2.1's close() did not close a same-origin popup this document opened — `v` is `S` when "
             "`closed` reads true, `s` when close() was refused and `E<name>` when it threw");
    const Probe rows[] = {
        { "win-close", winclose_tt, "/api/winclose", SESS_EXPLORE, winclose_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_windowclose);
