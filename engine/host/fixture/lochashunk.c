#include "test_forced_rows.h"

/* The row of the `lochashunk` document (fixture/lochashunk.h): HTML §7.2.4's hash setter over values computed
   from the attacker's fragment runs to both of Chrome's answers, luhsame for `location.hash = location.hash`
   and luhchange for a member parsed out of the fragment. */
static void probes_lochashunk(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;
    fold_row(&tt, &why, !!strstr(js, "\"/api/luhsame"),
             "NOT REACHED: there is no /api/luhsame record, so `location.hash = location.hash` did not bail out "
             "in any world, or the document aborted first");
    fold_row(&tt, &why, !!strstr(js, "\"/api/luhchange"),
             "there is no /api/luhchange record: `location.hash` given a member parsed out of the fragment did not "
             "navigate in any world, or a world that navigated aborted installing its address");
    const Probe rows[] = { { "lochashunk", tt, "/api/luhsame", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_lochashunk);
