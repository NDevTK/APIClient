#include "test_forced_rows.h"

/* The rows of the `boundpark` document (fixture/boundpark.h). */
static void probes_boundpark(const char *js, Probe *tab, int *n) {
    /* One bound body through four callback routes; each failure arm reports its route, the declined send's
       error and the bound `this`. */
    static const char *const routes[] = { "/api/boundpark/timer", "/api/boundpark/event", "/api/boundpark/then",
                                          "/api/boundpark/map" };
    const char *bp_why = NULL; int bp_tt = 1;
    for (size_t i = 0; i < COUNTOF(routes); i++) {
        char q[64];
        snprintf(q, sizeof q, "\"%s\"", routes[i]);
        fold_row(&bp_tt, &bp_why, !!strstr(js, q),
                 "NOT REACHED: a callback route has no /api/boundpark record, so its bound body never reported");
        fold_row(&bp_tt, &bp_why, param_value_is(js, routes[i], "e", "NetworkError"),
                 "XHR §3.5.6 The send() method: a bound callback's declined synchronous send did not throw a "
                 "NetworkError");
        fold_row(&bp_tt, &bp_why, param_value_is(js, routes[i], "t", "bound"),
                 "ECMAScript §10.4.1.1 [[Call]] ( thisArg, argList ): a bound callback ran with a `this` other "
                 "than its bound one");
    }
    const Probe rows[] = {
        { "bound-callback-park", bp_tt, "/api/boundpark/timer", SESS_EXPLORE, bp_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_boundpark);
