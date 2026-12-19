#include "test_forced_rows.h"

/* The rows of the `idbstorefork` document (fixture/idbstorefork.h): objectStore over an unknown name runs one
   world per store in the transaction's scope and the NotFoundError world. */
static void probes_idbstorefork(const char *js, Probe *tab, int *n) {
    const char *a_why = NULL; int a_tt = 1;
    fold_row(&a_tt, &a_why, param_value_is(js, "/api/idbs-store", "got", "alpha"),
             "no /api/idbs-store?got=alpha record: no arm took the unknown name as the scope's store 'alpha'");
    const char *b_why = NULL; int b_tt = 1;
    fold_row(&b_tt, &b_why, param_value_is(js, "/api/idbs-store", "got", "beta"),
             "no /api/idbs-store?got=beta record: no arm took the unknown name as the scope's store 'beta'");
    const char *m_why = NULL; int m_tt = 1;
    fold_row(&m_tt, &m_why, param_value_is(js, "/api/idbs-store", "got", "NotFoundError"),
             "no /api/idbs-store?got=NotFoundError record: no arm took the unknown name as naming no store");
    const Probe rows[] = {
        { "idbs-alpha", a_tt, "/api/idbs-store", SESS_EXPLORE, a_why },
        { "idbs-beta", b_tt, "/api/idbs-store", SESS_EXPLORE, b_why },
        { "idbs-missing", m_tt, "/api/idbs-store", SESS_EXPLORE, m_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_idbstorefork);
