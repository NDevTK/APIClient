#include "test_forced_rows.h"

/* The rows of the `symname` document (fixture/symname.h): the driven listener's comparison of its unknown
   argument with the page's Symbol forks, so both of its arms reach the fetch. */
static void probes_symname(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;
    fold_row(&tt, &why, param_value_is(js, "/api/symname", "skip", "1"),
             "no /api/symname?skip=1 record: the arm where the unknown is the page's Symbol did not run");
    fold_row(&tt, &why, param_value_is(js, "/api/symname", "skip", "0"),
             "no /api/symname?skip=0 record: the arm where the unknown is another value did not run");
    const Probe rows[] = {
        { "symname", tt, "/api/symname", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_symname);
