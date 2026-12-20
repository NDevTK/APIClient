#include "test_forced_rows.h"

/* The rows of the `symcold` document (fixture/symcold.h): the comparison of the injected state with the page's
   Symbol forks, so both of its arms reach the fetch. */
static void probes_symcold(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;
    fold_row(&tt, &why, param_value_is(js, "/api/symcold", "skip", "1"),
             "no /api/symcold?skip=1 record: the arm where the state is the page's Symbol did not run");
    fold_row(&tt, &why, param_value_is(js, "/api/symcold", "skip", "0"),
             "no /api/symcold?skip=0 record: the arm where the state is another value did not run");
    const Probe rows[] = {
        { "symcold", tt, "/api/symcold", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_symcold);
