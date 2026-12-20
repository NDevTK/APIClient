#include "test_forced_rows.h"

/* The rows of the `realmname` document (fixture/realmname.h): the driven listener's comparison of its unknown
   argument with the frame realm's builtin forks, so both of its arms reach the fetch. */
static void probes_realmname(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;
    fold_row(&tt, &why, param_value_is(js, "/api/realmname", "apply", "1"),
             "no /api/realmname?apply=1 record: the arm where the unknown is the frame's builtin did not run");
    fold_row(&tt, &why, param_value_is(js, "/api/realmname", "apply", "0"),
             "no /api/realmname?apply=0 record: the arm where the unknown is another value did not run");
    const Probe rows[] = {
        { "realmname", tt, "/api/realmname", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_realmname);
