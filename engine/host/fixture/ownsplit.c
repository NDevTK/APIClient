#include "test_forced_rows.h"

/* The rows of the `ownsplit` document (fixture/ownsplit.h). */
static void probes_ownsplit(const char *js, Probe *tab, int *n) {
    const char *why = NULL, *ewhy = NULL, *lwhy = NULL; int one = 1, end = 1, left = 1;

    fold_row(&end, &ewhy, !!strstr(js, "\"/api/osend\""), "NOT REACHED: no world finished the parsers");
    fold_row(&one, &why, !!strstr(js, "\"_observedSplits\":{}"),
             "the page's own run split over a value the seed load holds: `_observedSplits` names the values whose "
             "example was lost");
    fold_row(&left, &lwhy, !!strstr(js, "\"_observedLeft\":{}"),
             "the page's own run went on in no world of its own: `_observedLeft` names the decision where it left");
    fold_row(&left, &lwhy, param_value_is(js, "/api/osend", "caught", "5"),
             "the page's own run read, wrote or called past a TypeError a browser throws");
    const Probe rows[] = { { "ownsplit-end", end, "/api/osend", SESS_EXPLORE, ewhy },
                           { "ownsplit-one", one, "osPairs", SESS_EXPLORE, why, .reach = "ownsplit-end" },
                           { "ownsplit-throws", left, "__osState", SESS_EXPLORE, lwhy, .reach = "ownsplit-end" } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_ownsplit);
