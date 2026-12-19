#include "test_forced_rows.h"

/* The rows of the `idbnamefork` document (fixture/idbnamefork.h): open(unknown) after a stated database exists
   runs both of §5.1 step 4's worlds, the existing database's (no upgrade, its one store) and a fresh one's. */
static void probes_idbnamefork(const char *js, Probe *tab, int *n) {
    const char *e_why = NULL; int e_tt = 1;
    fold_row(&e_tt, &e_why, param_value_is(js, "/api/idbf-open", "arm", "0-1"),
             "no /api/idbf-open?arm=0-1 record: no arm took the unknown name as the existing database's, which "
             "opens at its version with its store and fires no upgradeneeded");
    const char *f_why = NULL; int f_tt = 1;
    fold_row(&f_tt, &f_why, param_value_is(js, "/api/idbf-open", "arm", "1-0"),
             "no /api/idbf-open?arm=1-0 record: no arm took the unknown name as a fresh database, which fires "
             "upgradeneeded and holds no store");
    const Probe rows[] = {
        { "idbf-equal", e_tt, "/api/idbf-open", SESS_EXPLORE, e_why },
        { "idbf-fresh", f_tt, "/api/idbf-open", SESS_EXPLORE, f_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_idbnamefork);
