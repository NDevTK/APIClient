#include "test_forced_rows.h"

/* The rows of the `cowport` document (fixture/cowport.h): a destroyed Document's port carries no message, and
   the disentangle stays in the timeline that destroyed it. */
static void probes_cowport(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;
    fold_row(&tt, &why, param_value_is(js, "/api/cowport", "v", "a-before"),
             "NOT REACHED: arm `a`'s frame port did not carry a message before the frame was removed");
    fold_row(&tt, &why, param_value_is(js, "/api/cowport", "v", "a-posted"),
             "NOT REACHED: arm `a` did not post through the frame's port after removing the frame");
    fold_row(&tt, &why, param_value_count_of(js, "/api/cowport", "v", "a-after") == 0,
             "a port of a destroyed Document still carried a message to its entangled port");
    const char *why2 = NULL; int tt2 = 1;
    fold_row(&tt2, &why2, param_value_is(js, "/api/cowport", "v", "b-posted"),
             "NOT REACHED: arm `b` did not post through the frame's port a second time");
    fold_row(&tt2, &why2, param_value_is(js, "/api/cowport", "v", "b-after"),
             "a sibling arm's destruction disentangled this arm's ports");
    const Probe rows[] = {
        { "port-destroy-disentangles", tt, "/api/cowport", SESS_EXPLORE, why },
        { "port-registry-per-flow", tt2, "/api/cowport", SESS_EXPLORE, why2 },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_cowport);
