#include "test_forced_rows.h"

/* The rows of the `fparecjson` document (fixture/fparecjson.h): an `accept` record value read from a JSON reply
   reaches validate a suffix as unknown input, which runs its invalid world (TypeError) beside its valid one
   (the step 4 SecurityError). */
static void probes_fparecjson(const char *js, Probe *tab, int *n) {
    const char *i_why = NULL; int i_tt = 1;
    fold_row(&i_tt, &i_why, param_env_arm_is(js, "/api/fpa-pick", "got", "TypeError"),
             "no /api/fpa-pick?got=TypeError record: no arm took the reply's suffix as one validate a suffix "
             "refuses");
    const char *v_why = NULL; int v_tt = 1;
    fold_row(&v_tt, &v_why, param_env_arm_is(js, "/api/fpa-pick", "got", "SecurityError"),
             "no /api/fpa-pick?got=SecurityError record: no arm passed process accept types and reached step 4's "
             "activation check");
    const Probe rows[] = {
        { "fpa-invalid", i_tt, "/api/fpa-pick", SESS_EXPLORE, i_why },
        { "fpa-valid", v_tt, "/api/fpa-pick", SESS_EXPLORE, v_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_fparecjson);
