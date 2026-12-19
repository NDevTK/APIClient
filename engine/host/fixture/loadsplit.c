#include "test_forced_rows.h"

/* The rows of the `loadsplit` document (fixture/loadsplit.h): each arm of the load's fork reads all 5,000 spans
   decoded and its own `em` count, Chrome's `A-5000-5000-1` and `B-5000-5000-0`. */
static void probes_loadsplit(const char *js, Probe *tab, int *n) {
    const Probe rows[] = {
        { "loadsplit-a", param_value_is(js, "/api/loadsplit", "v", "A-5000-5000-1"), "/api/loadsplit", SESS_EXPLORE },
        { "loadsplit-b", param_value_is(js, "/api/loadsplit", "v", "B-5000-5000-0"), "/api/loadsplit", SESS_EXPLORE },
        { "loadsplit-clean", param_value_count(js, "/api/loadsplit", "v") > 0 &&
                                 param_value_count_of(js, "/api/loadsplit", "v", "A-5000-5000-1") +
                                 param_value_count_of(js, "/api/loadsplit", "v", "B-5000-5000-0") ==
                             param_value_count(js, "/api/loadsplit", "v"), "/api/loadsplit", SESS_EXPLORE },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_loadsplit);
