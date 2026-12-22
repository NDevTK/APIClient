#include "test_forced_rows.h"

/* The rows of the `freezeunk` document (fixture/freezeunk.h): a record with unknown own keys, frozen before its
   first enumeration, reports its one member frozen on the arm that holds one and none on the empty arm. */
static void probes_freezeunk(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;
    fold_row(&tt, &why, !!strstr(js, "\"/api/fz-keys\""),
             "NOT REACHED: there is no /api/fz-keys record, so the document aborted freezing the record");
    fold_row(&tt, &why, param_value_is(js, "/api/fz-keys", "n", "0"),
             "no /api/fz-keys?n=0 record: the world where the stored record holds no member did not send");
    fold_row(&tt, &why, param_value_is(js, "/api/fz-keys", "n", "1"),
             "no /api/fz-keys?n=1 record: the member of a record made non-extensible by §7.3.15 step 1 was not "
             "named by step 3's [[OwnPropertyKeys]]");
    fold_row(&tt, &why, param_value_count_of(js, "/api/fz-keys", "f", "false") == 0,
             "a /api/fz-keys?f=false record: Object.isFrozen answered false after Object.freeze, so §7.3.15 "
             "step 5 did not fix a member step 3 named");
    const Probe rows[] = {
        { "freezeunk", tt, "/api/fz-keys", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_freezeunk);
