#include "test_forced_rows.h"

/* Whether every value of br-end's `param` on a run no drive changed is "complete", and there is one. The tool also calls
   the listeners of the frames whose events never come, and what those calls push is in records marked driven. */
static int br_only_complete(const char *js, const char *param) {
    const int n = param_undriven_count(js, "/api/br-end", param, NULL);

    return n > 0 && n == param_undriven_count(js, "/api/br-end", param, "complete");
}

/* The rows of the `blankready` document (fixture/blankready.h). */
static void probes_blankready(const char *js, Probe *tab, int *n) {
    const char *why = NULL, *wwhy = NULL; int tt = 1, wt = 1;

    fold_value_only(&tt, &why, js, "/api/br-src", "r", "complete", "a frame whose page is being fetched reads as loading");
    fold_row(&tt, &why, br_only_complete(js, "m"), "a markup frame's initial about:blank loaded again");
    fold_row(&tt, &why, br_only_complete(js, "e"), "an inserted frame's initial about:blank loaded again");
    fold_value_only(&wt, &wwhy, js, "/api/br-end", "w", "complete.loading.DOMContentLoaded.load.complete",
                    "document.open() on an initial about:blank did not make it load once");
    const Probe rows[] = { { "blankready", tt, "/api/br-src", SESS_EXPLORE, why },
                           { "blankready-write", wt, "/api/br-end", SESS_EXPLORE, wwhy } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_blankready);
