#include "test_forced_rows.h"

/* The rows of the `dwfork` document: each arm of the fork reads its own written document. */
static void probes_dwfork(const char *js, Probe *tab, int *n) {
    const Probe rows[] = {
        { "dwfork-a", param_value_is(js, "/api/dwfork", "v", "DWA"), "/api/dwfork", SESS_EXPLORE },
        { "dwfork-b", param_value_is(js, "/api/dwfork", "v", "DWB"), "/api/dwfork", SESS_EXPLORE },
        { "dwfork-clean", param_value_count(js, "/api/dwfork", "v") > 0 &&
                              param_value_count_of(js, "/api/dwfork", "v", "DWA") +
                              param_value_count_of(js, "/api/dwfork", "v", "DWB") ==
                          param_value_count(js, "/api/dwfork", "v"), "/api/dwfork", SESS_EXPLORE },
        /* A written inline script runs at its end tag, inside the write (fixture/dwfork.h's second script). */
        { "dwnest-order", param_value_is(js, "/api/dwnest", "v", "seen-nolater-after"), "/api/dwnest",
          SESS_EXPLORE },
        { "dwnest-clean", param_value_count(js, "/api/dwnest", "v") > 0 &&
                              param_value_count_of(js, "/api/dwnest", "v", "seen-nolater-after") ==
                          param_value_count(js, "/api/dwnest", "v"), "/api/dwnest", SESS_EXPLORE },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_dwfork);
