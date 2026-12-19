#include "test_forced_rows.h"

/* The rows of the `replypath` document (fixture/replypath.h). reply-path-point: the `fast` arm, answered at
   once, and the `late` arm, answered only after its busy sibling ran, take their replies after the same number
   of their own message tasks, and that number is above one, so the reply waited on each flow's own path. */
static void probes_replypath(const char *js, Probe *tab, int *n) {
    const char *rp_why = NULL;
    int rp_tt = 1;
    char fast[64], late[64];
    const int nf = param_undriven_values(js, "/api/rpathnfast", "n", fast, sizeof fast);
    const int nl = param_undriven_values(js, "/api/rpathnlate", "n", late, sizeof late);

    fold_row(&rp_tt, &rp_why, g_tf_rp.held >= 1 && g_tf_rp.paid >= 1 && nf >= 1 && nl >= 1,
             "NOT REACHED: the `late` arm's request was not held and paid, or an arm recorded no count");
    fold_row(&rp_tt, &rp_why, !strchr(fast, ',') && !strchr(late, ',') && !strcmp(fast, late),
             "the `fast` and `late` arms took their replies after different numbers of their own tasks (or one "
             "arm recorded several), so where a reply lands depends on when the host paid it or what its "
             "sibling ran");
    fold_row(&rp_tt, &rp_why, atoi(fast) > 1,
             "the reply landed after at most one task of its flow, so it did not wait for its due point on the "
             "flow's path");
    const Probe rows[] = {
        { "reply-path-point", rp_tt, "/api/rpathnfast", SESS_EXPLORE, rp_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_replypath);
