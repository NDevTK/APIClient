#include "test_forced_rows.h"

/* The rows of the `windowopenerclose` document. */
static void probes_windowopenerclose(const char *js, Probe *tab, int *n) {
    /* And over a cross-origin popup, which the incumbent is familiar with only through its opener link. */
    const char *winopclose_why = NULL;
 int winopclose_tt = 1;
    fold_row(&winopclose_tt, &winopclose_why, !!strstr(js, "\"/api/winopclose\""),
             "NOT REACHED: there is no /api/winopclose record at all, so this run did not answer the statement");
    fold_row(&winopclose_tt, &winopclose_why, param_value_is(js, "/api/winopclose", "v", "X"),
             "§7.2.2.1's close() did not close a cross-origin popup this document opened — `v` is `X` when "
             "`closed` reads true, `x` when close() was refused and `E<name>` when it threw");
    const Probe rows[] = {
        { "win-opener-close", winopclose_tt, "/api/winopclose", SESS_EXPLORE, winopclose_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_windowopenerclose);
