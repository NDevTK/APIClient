#include "test_forced_rows.h"

/* The rows of the `idbname` document (fixture/idbname.h): a database opened, given a store and deleted through
   names that are unknowns reports its one store after the delete succeeds. */
static void probes_idbname(const char *js, Probe *tab, int *n) {
    const char *d_why = NULL; int d_tt = 1;
    fold_row(&d_tt, &d_why, param_value_is(js, "/api/idbn-deleted", "stores", "1"),
             "no /api/idbn-deleted?stores=1 record: a database named by an unknown was not opened, given its "
             "store and deleted through that one name");
    const Probe rows[] = {
        { "idbn-deleted", d_tt, "/api/idbn-deleted", SESS_EXPLORE, d_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_idbname);
