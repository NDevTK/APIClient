#include "test_forced_rows.h"

/* The rows of the `idbindexfork` document (fixture/idbindexfork.h): index() over an unknown name runs one world per
   index of the store and the NotFoundError world. */
static void probes_idbindexfork(const char *js, Probe *tab, int *n) {
    const char *a_why = NULL; int a_tt = 1;
    fold_row(&a_tt, &a_why, param_value_is(js, "/api/idbx-index", "got", "byA"),
             "no /api/idbx-index?got=byA record: no arm took the unknown name as the store's index 'byA'");
    const char *b_why = NULL; int b_tt = 1;
    fold_row(&b_tt, &b_why, param_value_is(js, "/api/idbx-index", "got", "byB"),
             "no /api/idbx-index?got=byB record: no arm took the unknown name as the store's index 'byB'");
    const char *m_why = NULL; int m_tt = 1;
    fold_row(&m_tt, &m_why, param_value_is(js, "/api/idbx-index", "got", "NotFoundError"),
             "no /api/idbx-index?got=NotFoundError record: no arm took the unknown name as naming no index");
    const Probe rows[] = {
        { "idbx-bya", a_tt, "/api/idbx-index", SESS_EXPLORE, a_why },
        { "idbx-byb", b_tt, "/api/idbx-index", SESS_EXPLORE, b_why },
        { "idbx-missing", m_tt, "/api/idbx-index", SESS_EXPLORE, m_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_idbindexfork);
