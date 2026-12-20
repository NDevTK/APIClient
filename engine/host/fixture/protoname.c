#include "test_forced_rows.h"

/* The rows of the `protoname` document (fixture/protoname.h): the driven listener's `instanceof` over its unknown
   argument forks, so both of its arms reach the fetch. */
static void probes_protoname(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;
    fold_row(&tt, &why, param_value_is(js, "/api/protoname", "foo", "1"),
             "no /api/protoname?foo=1 record: the arm where the unknown's chain holds Foo.prototype did not run");
    fold_row(&tt, &why, param_value_is(js, "/api/protoname", "foo", "0"),
             "no /api/protoname?foo=0 record: the arm where the unknown's chain does not hold it did not run");
    const Probe rows[] = {
        { "protoname", tt, "/api/protoname", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_protoname);
