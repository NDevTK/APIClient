#include "test_forced_rows.h"

/* The rows of the `dwsplit` document (fixture/dwsplit.h): each arm of the fork finishes the five streams its
   last write left mid-token, and every body serializes as Chrome serializes the same writes. */
static void probes_dwsplit(const char *js, Probe *tab, int *n) {
    const Probe rows[] = {
        { "dwsplit-a", param_value_is(js, "/api/dwsplit", "v", "A-ok.ok.ok.ok.ok"), "/api/dwsplit", SESS_EXPLORE },
        { "dwsplit-b", param_value_is(js, "/api/dwsplit", "v", "B-ok.ok.ok.ok.ok"), "/api/dwsplit", SESS_EXPLORE },
        { "dwsplit-clean", param_value_count(js, "/api/dwsplit", "v") > 0 &&
                               param_value_count_of(js, "/api/dwsplit", "v", "A-ok.ok.ok.ok.ok") +
                               param_value_count_of(js, "/api/dwsplit", "v", "B-ok.ok.ok.ok.ok") ==
                           param_value_count(js, "/api/dwsplit", "v"), "/api/dwsplit", SESS_EXPLORE },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_dwsplit);
