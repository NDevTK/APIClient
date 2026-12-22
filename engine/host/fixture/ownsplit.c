#include "test_forced_rows.h"

/* The rows of the `ownsplit` document (fixture/ownsplit.h). */
static void probes_ownsplit(const char *js, Probe *tab, int *n) {
    const char *why = NULL, *ewhy = NULL; int one = 1, end = 1;

    fold_row(&end, &ewhy, !!strstr(js, "\"/api/osend\""), "NOT REACHED: no world finished the parsers");
    fold_row(&one, &why, !!strstr(js, "\"_observedSplits\":{}"),
             "the page's own run split over a value the seed load holds: `_observedSplits` names the values whose "
             "example was lost");
    const Probe rows[] = { { "ownsplit-end", end, "/api/osend", SESS_EXPLORE, ewhy },
                           { "ownsplit-one", one, "_observedSplits", SESS_EXPLORE, why, .reach = "ownsplit-end" } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_ownsplit);
