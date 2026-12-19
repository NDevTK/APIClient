#include "test_forced_rows.h"

/* The rows of the `lockgrant` document (fixture/lockgrant.h): the one request is granted in its default
   exclusive mode, and query() inside the callback reports it held. */
static void probes_lockgrant(const char *js, Probe *tab, int *n) {
    const char *g_why = NULL; int g_tt = 1;
    fold_row(&g_tt, &g_why, param_value_is(js, "/api/lock-granted", "name", "res"),
             "no /api/lock-granted?name=res record: the Web Locks request was not granted");
    fold_row(&g_tt, &g_why, param_value_is(js, "/api/lock-granted", "mode", "exclusive"),
             "the granted lock's mode is not exclusive, request()'s default");
    fold_row(&g_tt, &g_why, param_value_is(js, "/api/lock-granted", "held", "1"),
             "query() inside the callback does not report the granted lock as held");
    const Probe rows[] = {
        { "lock-granted", g_tt, "/api/lock-granted", SESS_EXPLORE, g_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_lockgrant);
