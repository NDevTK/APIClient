#include <stdio.h>

#include "test_forced_rows.h"

/* The rows of the `keyroom` documents (fixture/keyroom.h). */
static void probes_keyroom(const char *js, Probe *tab, int *n) {
    const char *why = NULL, *swhy = NULL;
    int tt = 1, st = 1;

    for (int i = 0; i <= 11; i++) {
        char want[8];

        snprintf(want, sizeof want, "%d", i);
        fold_row(&tt, &why, param_value_is(js, "/api/keyroom", "a", want),
                 "a world was lost: some count of taken arms has no request");
    }
    fold_row(&tt, &why, param_value_is(js, "/api/keyroom", "n", "14011"),
             "a world's object does not hold the shared keys and its own eleven");
    fold_row(&st, &swhy, tf_census_row(js, "_cold", "sold") > 0,
             "NOT REACHED: the run sold no member, so its room never bound it");
    const Probe rows[] = { { "keyroom-every-arm", tt, "/api/keyroom", SESS_EXPLORE, why },
                           { "keyroom-sold", st, "/api/keyroom", SESS_EXPLORE, swhy } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_keyroom);
