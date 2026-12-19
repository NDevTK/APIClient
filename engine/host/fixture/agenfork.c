#include "test_forced_rows.h"

/* The rows of the `agenfork` document (fixture/agenfork.h). */
static void probes_agenfork(const char *js, Probe *tab, int *n) {
    /* Both arms of a branch inside an async generator body on the chain and inside its parameter binding, and
       the body's own continuation past its first yield in a forked world. */
    static const char *const arms[] = { "/api/af/body-a", "/api/af/body-b", "/api/af/param-a", "/api/af/param-b",
                                        "/api/af/after-yield" };
    const char *af_why = NULL; int af_tt = 1;
    for (size_t i = 0; i < COUNTOF(arms); i++) {
        char q[64];
        snprintf(q, sizeof q, "\"%s\"", arms[i]);
        fold_row(&af_tt, &af_why, !!strstr(js, q),
                 "NOT REACHED: an arm of a branch inside an async generator frame has no record, so that fork's "
                 "async generator record was not copied");
    }
    const Probe rows[] = {
        { "agen-frame-fork", af_tt, "/api/af/body-a", SESS_EXPLORE, af_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_agenfork);
