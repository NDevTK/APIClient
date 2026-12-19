#include "test_forced_rows.h"

/* The rows of the `importchain` document (fixture/importchain.h). */
static void probes_importchain(const char *js, Probe *tab, int *n) {
    /* A 20000-module import chain loads, links and evaluates, and the first module reads the last one's depth
       through every link. */
    const char *ic_why = NULL; int ic_tt = 1;
    fold_row(&ic_tt, &ic_why, !!strstr(js, "\"/api/importchain\""),
             "NOT REACHED: there is no /api/importchain record at all, so the import neither settled nor threw");
    fold_row(&ic_tt, &ic_why, param_value_is(js, "/api/importchain", "d", "20000"),
             "ECMAScript §16.2.1.6.1.3 Evaluate ( ): the chain's first module did not read a depth of 20000 through "
             "its imports");
    const Probe rows[] = {
        { "import-chain-depth", ic_tt, "/api/importchain", SESS_EXPLORE, ic_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_importchain);
