#include "test_forced_rows.h"

/* The rows of the `idbkplang` document (fixture/idbkplang.h): each world of §2.5's fork keeps the equality its
   answer admits and prunes the holding arm of the one it excludes. */
static void probes_idbkplang(const char *js, Probe *tab, int *n) {
    const char *v_why = NULL; int v_tt = 1;
    fold_row(&v_tt, &v_why, param_env_arm_is(js, "/api/idbkl-eq", "got", "ok-ab"),
             "no /api/idbkl-eq?got=ok-ab record: the valid world never held the key path equal to \"a.b\"");
    fold_row(&v_tt, &v_why, param_value_count_of(js, "/api/idbkl-eq", "got", "ok-dots") == 0,
             "a /api/idbkl-eq?got=ok-dots record: the valid world held the key path equal to \"a..b\", which "
             "§2.5 refuses");
    const char *i_why = NULL; int i_tt = 1;
    fold_row(&i_tt, &i_why, param_env_arm_is(js, "/api/idbkl-eq", "got", "SyntaxError-dots"),
             "no /api/idbkl-eq?got=SyntaxError-dots record: the SyntaxError world never held the key path equal "
             "to \"a..b\"");
    fold_row(&i_tt, &i_why, param_value_count_of(js, "/api/idbkl-eq", "got", "SyntaxError-ab") == 0,
             "a /api/idbkl-eq?got=SyntaxError-ab record: the SyntaxError world held the key path equal to "
             "\"a.b\", which §2.5 admits");
    const Probe rows[] = {
        { "idbkl-valid", v_tt, "/api/idbkl-eq", SESS_EXPLORE, v_why },
        { "idbkl-invalid", i_tt, "/api/idbkl-eq", SESS_EXPLORE, i_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_idbkplang);
