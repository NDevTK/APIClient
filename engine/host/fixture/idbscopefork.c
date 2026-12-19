#include "test_forced_rows.h"

/* The rows of the `idbscopefork` document (fixture/idbscopefork.h): transaction() over an unknown store name runs
   one world per object store of the database and the NotFoundError world. */
static void probes_idbscopefork(const char *js, Probe *tab, int *n) {
    const char *a_why = NULL; int a_tt = 1;
    fold_row(&a_tt, &a_why, param_value_is(js, "/api/idbsc-tx", "got", "alpha"),
             "no /api/idbsc-tx?got=alpha record: no arm scoped the transaction to the database's store 'alpha'");
    const char *b_why = NULL; int b_tt = 1;
    fold_row(&b_tt, &b_why, param_value_is(js, "/api/idbsc-tx", "got", "beta"),
             "no /api/idbsc-tx?got=beta record: no arm scoped the transaction to the database's store 'beta'");
    const char *m_why = NULL; int m_tt = 1;
    fold_row(&m_tt, &m_why, param_value_is(js, "/api/idbsc-tx", "got", "NotFoundError"),
             "no /api/idbsc-tx?got=NotFoundError record: no arm took the unknown name as naming no store");
    const Probe rows[] = {
        { "idbsc-alpha", a_tt, "/api/idbsc-tx", SESS_EXPLORE, a_why },
        { "idbsc-beta", b_tt, "/api/idbsc-tx", SESS_EXPLORE, b_why },
        { "idbsc-missing", m_tt, "/api/idbsc-tx", SESS_EXPLORE, m_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_idbscopefork);
