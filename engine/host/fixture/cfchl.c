#include "test_forced_rows.h"

/* The row of the `cfchl` document (fixture/cfchl.h): a query the page wrote ahead of the attacker's fragment is
   the page's in every world, so location.search and location.pathname after the replaceState answer Chrome's
   ?tk=1 and /cf as values no world varies. */
static void probes_cfchl(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;
    fold_row(&tt, &why, !!strstr(js, "\"/api/cfchl"),
             "NOT REACHED: there is no /api/cfchl record, so replaceState to `/cf?tk=1` + location.hash aborted");
    fold_value_only(&tt, &why, js, "/api/cfchl", "s", "%3Ftk%3D1",
             "location.search after the replaceState is not Chrome's ?tk=1 in every world: the query ahead of the "
                    "attacker's fragment was read as depending on it");
    fold_value_only(&tt, &why, js, "/api/cfchl", "p", "%2Fcf",
                    "location.pathname after the replaceState is not Chrome's /cf in every world");
    fold_row(&tt, &why, param_undriven_count(js, "/api/cfchl", "h", "empty") > 0,
             "the observed run did not answer Chrome's h=empty: the fixture's address has no fragment");
    const Probe rows[] = { { "cfchl", tt, "'/cf?tk=1' + location.hash", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_cfchl);
