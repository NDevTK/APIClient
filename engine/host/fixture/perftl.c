#include "test_forced_rows.h"

/* The rows of the `perftl` document (fixture/perftl.h). */
static void probes_perftl(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *at, *want, *why; } R[] = {
        { "perftl-nav", "/api/pt-nav",
          "1_navigation_navigate_navigation_string_0_0_0_0_true_true_true_0_PerformanceNavigationTiming",
          "Navigation Timing §5: a document's timeline does not begin with its navigation timing entry" },
        { "perftl-legacy", "/api/pt-legacy", "true_0_0_number_0_255_timeOrigin.timing.navigation_21_navigate",
          "Navigation Timing §8: performance.timing or performance.navigation is not Chrome 159's" },
        { "perftl-throws", "/api/pt-throws", "TypeError_TypeError_TypeError",
          "Performance Timeline §4: observe() or getEntriesByType() took arguments it refuses" },
        { "perftl-res", "/api/pt-res", "1_fetch_200_application/json_13_300_erftl%23f_0_true",
          "Resource Timing §3.4: a fetch's entry does not state its request and its reply" },
        { "perftl-clear", "/api/pt-clear", "0_true",
          "Resource Timing §3.5: clearResourceTimings() did not empty the resource entries alone" },
    };
    const char *fork_why = NULL, *obs_why = NULL, *buf_why = NULL; int fork_tt = 1, obs_tt = 1, buf_tt = 1;

    for (int i = 0; i < (int)COUNTOF(R); i++) {
        const char *why = NULL; int tt = 1;
        fold_row(&tt, &why, strstr(js, R[i].at) != NULL, "NOT REACHED: the request that states this row's value was not made");
        fold_row(&tt, &why, param_value_only_undriven(js, R[i].at, "v", R[i].want), R[i].why);
        const Probe row[] = { { R[i].row, tt, R[i].at, SESS_EXPLORE, why } };
        probes_append(tab, n, row, 1);
    }
    FORK_ROW(js, &fork_tt, &fork_why, "/api/pt-fork", "v",
             "a fork after a mark: each arm lists the mark before it and its own", "m1_at_yes", "m1_at_no");
    fold_row(&obs_tt, &obs_why, param_value_is(js, "/api/pt-obs", "v", "m1"),
             "Performance Timeline §5.3: an observer behind one with an empty buffer heard nothing");
    fold_row(&buf_tt, &buf_why, param_value_is(js, "/api/pt-buffered", "v", "1_true_0"),
             "Performance Timeline §4.2.1: `buffered` did not deliver the navigation entry already made");
    fold_row(&buf_tt, &buf_why, param_value_is(js, "/api/pt-buffered", "v", "1_true_undefined"),
             "Navigation Timing §5: the entry was not queued when the document had loaded");
    const Probe rows[] = {
        { "perftl-fork", fork_tt, "/api/pt-fork", SESS_EXPLORE, fork_why },
        { "perftl-obs", obs_tt, "/api/pt-obs", SESS_EXPLORE, obs_why },
        { "perftl-buffered", buf_tt, "/api/pt-buffered", SESS_EXPLORE, buf_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_perftl);
