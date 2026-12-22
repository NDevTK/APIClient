#include "test_forced_rows.h"

/* The rows of the `idbnameorder` document (fixture/idbnameorder.h): the arm where the unknown name is 'app' runs
   behind the queued delete of 'app' (a fresh version 1 with no store), never ahead of it; the fresh arm runs too. */
static void probes_idbnameorder(const char *js, Probe *tab, int *n) {
    const char *e_why = NULL; int e_tt = 1;
    fold_row(&e_tt, &e_why, param_value_is(js, "/api/idbo-open", "arm", "1-1-0-1"),
             "no /api/idbo-open?arm=1-1-0-1 record: no arm opened 'app' after the queued delete removed it");
    fold_row(&e_tt, &e_why, param_value_count_of(js, "/api/idbo-open", "arm", "0-2-1-1") == 0,
             "an arm opened 'app' at version 2 with its store: it ran ahead of the deleteDatabase queued before "
             "it, which Indexed Database §2.8.2's queue for that name orders first");
    const char *f_why = NULL; int f_tt = 1;
    fold_row(&f_tt, &f_why, param_value_is(js, "/api/idbo-open", "arm", "1-1-0-0"),
             "no /api/idbo-open?arm=1-1-0-0 record: no arm took the unknown name as a fresh database");
    const Probe rows[] = {
        { "idbo-equal", e_tt, "/api/idbo-open", SESS_EXPLORE, e_why },
        { "idbo-fresh", f_tt, "/api/idbo-open", SESS_EXPLORE, f_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_idbnameorder);
