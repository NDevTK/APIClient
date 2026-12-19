#include "test_forced_rows.h"

/* The rows of the `workererror` and `workererror-cancel` documents (fixture/workererror.h): HTML §8.1.4.6
   report an exception steps 7.2 and 5 for a dedicated worker's uncaught throw. Read over the records the page's
   own control flow made, because orphan driving calls each listener with no event behind it. */
static void probes_workererror(const char *js, Probe *tab, int *n) {
    const char *a_why = NULL; int a_tt = 1;
    fold_row(&a_tt, &a_why, param_undriven_count(js, "/api/we-onerror", "ee", NULL) > 0,
             "NOT REACHED: no undriven /api/we-onerror record, so step 7.2's task never fired `error` at the Worker");
    fold_row(&a_tt, &a_why, param_undriven_count(js, "/api/we-onerror", "ee", "true") > 0 &&
                            param_undriven_count(js, "/api/we-onerror", "can", "true") > 0,
             "the event at the Worker is not a cancelable ErrorEvent (step 7.2.2)");
    fold_row(&a_tt, &a_why, param_undriven_count(js, "/api/we-onerror", "msg", "true") > 0 &&
                            param_undriven_count(js, "/api/we-onerror", "file", "true") > 0 &&
                            param_undriven_count(js, "/api/we-onerror", "line", "true") > 0,
             "the event at the Worker does not carry the worker's message, filename and line (errorInfo)");
    fold_row(&a_tt, &a_why, param_value_only_undriven(js, "/api/we-onerror", "err", "true"),
             "the event at the Worker carries a non-null `error`: step 7.1 nulls errorInfo[error] before 7.2");
    const char *c_why = NULL; int c_tt = 1;
    fold_row(&c_tt, &c_why, param_undriven_count(js, "/api/we-window", "msg", "true") > 0,
             "NOT REACHED: no undriven /api/we-window?msg=true, so step 7.2.3 did not report the uncancelled "
             "worker error at the owner's window");
    fold_row(&c_tt, &c_why, param_value_only_undriven(js, "/api/we-window", "err", "true"),
             "the owner's window `error` carries a non-null `error`: step 7.2.3 reports with omitError true");
    fold_row(&c_tt, &c_why, tf_err_listed(js, "pageErrors", "weTHROWN"),
             "`pageErrors` names no weTHROWN: the owner's report of the uncancelled worker error wrote no console "
             "line (step 7.3)");
    const char *b_why = NULL; int b_tt = 1;
    fold_row(&b_tt, &b_why, param_value_only_undriven(js, "/api/wc-onerror", "canceled", "true"),
             "NOT REACHED: no undriven /api/wc-onerror?canceled=true, so the Worker's `error` was not fired or "
             "not cancelable");
    fold_row(&b_tt, &b_why, param_undriven_count(js, "/api/wc-window", "msg", NULL) == 0,
             "an undriven /api/wc-window record: the owner's window saw an `error` for a worker error the owner "
             "cancelled at the Worker (step 7.2.3 runs only when notHandled)");
    fold_row(&b_tt, &b_why, !tf_err_listed(js, "pageErrors", "wcTHROWN"),
             "`pageErrors` names wcTHROWN: a console line was written for a worker error the owner cancelled");
    const Probe rows[] = {
        { "we-worker-onerror", a_tt, "/api/we-onerror", SESS_EXPLORE, a_why },
        { "we-owner-report", c_tt, "/api/we-window", SESS_EXPLORE, c_why },
        { "we-cancel-silent", b_tt, "/api/wc-onerror", SESS_EXPLORE, b_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_workererror);
