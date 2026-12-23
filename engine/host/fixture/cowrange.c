#include "test_forced_rows.h"

/* The rows of the `cowrange` document (fixture/cowrange.h): a live range or iterator moves only with its
   own timeline's mutations. */
static void probes_cowrange(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;
    fold_row(&tt, &why, param_value_is(js, "/api/cowrange", "v", "a-1-2") &&
                            param_value_is(js, "/api/cowrange", "v", "b-1-2"),
             "NOT REACHED, or a range moved by a sibling's removal: each arm states `<arm>-1-2` (its range moved "
             "once, by its own removal), and one did not");
    fold_row(&tt, &why, param_value_count_of(js, "/api/cowrange", "v", "a-0-2") == 0 &&
                            param_value_count_of(js, "/api/cowrange", "v", "b-0-2") == 0,
             "an arm's range was moved by the removal the other arm performed");
    int it = 1;
    const char *why_it = NULL;
    fold_row(&it, &why_it, param_value_is(js, "/api/cowrange", "w", "a-DIV") &&
                               param_value_is(js, "/api/cowrange", "w", "b-B"),
             "NOT REACHED, or an iterator missed its own arm's removal: `a-DIV` and `b-B` are the two answers");
    fold_row(&it, &why_it, param_value_count_of(js, "/api/cowrange", "w", "b-DIV") == 0,
             "an arm's iterator was moved by the removal the other arm performed");
    const Probe rows[] = {
        { "live-range-registry-per-flow", tt, "/api/cowrange", SESS_EXPLORE, why },
        { "live-iterator-set-per-flow", it, "/api/cowrange", SESS_EXPLORE, why_it },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_cowrange);
