#include "test_forced_rows.h"

/* The rows of the `looplen` document (fixture/looplen.h). */
static void probes_looplen(const char *js, Probe *tab, int *n) {
    static const char *const WANT[] = { "0.0", "1.1", "2.2", "3.3" };
    const char *why = NULL, *swhy = NULL; int tt = 1, st = 1, nv = 0;

    fold_row(&tt, &why, !!strstr(js, "\"/api/looplen\""), "NOT REACHED: no length under four finished its loops");
    fold_row(&tt, &why, param_values_outside(js, "/api/looplen", "s", WANT, (int)COUNTOF(WANT), &nv) == 0,
             "a world walked the entries further one way than the other, or past the length it had tested");
    for (int i = 1; i < (int)COUNTOF(WANT); i++)
        fold_row(&tt, &why, param_value_is(js, "/api/looplen", "s", WANT[i]),
                 "a length the page's own bound admits has no world");
    fold_row(&st, &swhy, !!strstr(js, "\"/api/loopstep\""), "NOT REACHED: the stepped value made no request");
    fold_row(&st, &swhy, !strstr(js, "------"), "a stepped value is displayed as its history of decrements");
    const Probe rows[] = { { "looplen-interval", tt, "/api/looplen", SESS_EXPLORE, why },
                           { "looplen-step", st, "/api/loopstep", SESS_EXPLORE, swhy } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_looplen);
