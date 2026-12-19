#include "test_forced_rows.h"

/* The rows of the `contchain` document (fixture/contchain.h). */
static void probes_contchain(const char *js, Probe *tab, int *n) {
    /* The waiting arm parks inside a 100000-link continuation chain and is released with the frontier; the
       failure arm unwinds the chain with the declined send's NetworkError and reaches the fetch. */
    const char *cc_why = NULL; int cc_tt = 1;
    fold_row(&cc_tt, &cc_why, !!strstr(js, "\"/api/contchain\""),
             "NOT REACHED: there is no /api/contchain record at all, so no arm came back out of the chain");
    fold_row(&cc_tt, &cc_why, param_value_is(js, "/api/contchain", "d", "100000"),
             "the chain was not the document's 100000 handler levels deep");
    fold_row(&cc_tt, &cc_why, param_value_is(js, "/api/contchain", "out", "NetworkError"),
             "XHR §3.5.6 The send() method: the declined synchronous send did not throw a NetworkError out through the chain");
    const Probe rows[] = {
        { "continuation-chain-release", cc_tt, "/api/contchain", SESS_EXPLORE, cc_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_contchain);
