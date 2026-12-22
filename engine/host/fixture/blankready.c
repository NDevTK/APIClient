#include "test_forced_rows.h"

/* The rows of the `blankready` document (fixture/blankready.h). */
static void probes_blankready(const char *js, Probe *tab, int *n) {
    const char *why = NULL, *wwhy = NULL; int tt = 1, wt = 1;

    fold_value_only(&tt, &why, js, "/api/br-src", "r", "complete", "a frame whose page is being fetched reads as loading");
    fold_value_only(&tt, &why, js, "/api/br-end", "m", "complete", "a markup frame's initial about:blank loaded again");
    fold_value_only(&tt, &why, js, "/api/br-end", "e", "complete", "an inserted frame's initial about:blank loaded again");
    fold_value_only(&wt, &wwhy, js, "/api/br-end", "w", "complete.loading.DOMContentLoaded.load.complete",
                    "document.open() on an initial about:blank did not make it load once");
    const Probe rows[] = { { "blankready", tt, "/api/br-src", SESS_EXPLORE, why },
                           { "blankready-write", wt, "/api/br-end", SESS_EXPLORE, wwhy } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_blankready);
