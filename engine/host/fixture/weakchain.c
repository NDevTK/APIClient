#include "test_forced_rows.h"

/* The rows of the `weakchain` document (fixture/weakchain.h). */
static void probes_weakchain(const char *js, Probe *tab, int *n) {
    /* The release of a 300000-symbol weak-key chain completes and the program runs on to its fetch. */
    const char *wc_why = NULL; int wc_tt = 1;
    fold_row(&wc_tt, &wc_why, !!strstr(js, "\"/api/weakchain\""),
             "NOT REACHED: there is no /api/weakchain record at all, so the program did not survive the release of "
             "its weak-key chain");
    fold_row(&wc_tt, &wc_why, param_value_is(js, "/api/weakchain", "d", "300000"),
             "the chain was not the document's 300000 symbols long");
    const Probe rows[] = {
        { "weak-key-chain-release", wc_tt, "/api/weakchain", SESS_EXPLORE, wc_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_weakchain);
