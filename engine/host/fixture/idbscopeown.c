#include "test_forced_rows.h"

/* The rows of the `idbscopeown` document (fixture/idbscopeown.h): a page-defined slice's result has no declared
   type, so transaction() over it runs §3.2.25's sequence arm (both stores) beside its string arm. */
static void probes_idbscopeown(const char *js, Probe *tab, int *n) {
    const char *p_why = NULL; int p_tt = 1;
    fold_row(&p_tt, &p_why, param_value_is(js, "/api/idbso-tx", "got", "alpha_beta"),
             "no /api/idbso-tx?got=alpha_beta record: the page-defined slice's result took no sequence arm, so a "
             "type was stated for a call whose callee no definition fixes");
    const char *s_why = NULL; int s_tt = 1;
    fold_row(&s_tt, &s_why, param_value_is(js, "/api/idbso-tx", "got", "alpha"),
             "no /api/idbso-tx?got=alpha record: no arm took the page-defined slice's result as the one name");
    const Probe rows[] = {
        { "idbso-pair", p_tt, "/api/idbso-tx", SESS_EXPLORE, p_why },
        { "idbso-name", s_tt, "/api/idbso-tx", SESS_EXPLORE, s_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_idbscopeown);
