#include "test_forced_rows.h"

/* The row of the `lochashset` document (fixture/lochashset.h): HTML §7.2.4's hash setter over a reply's value runs
   to its navigation and a read answers what was written, and after a literal write the fragment is the page's. */
static void probes_lochashset(const char *js, Probe *tab, int *n) {
    const char *h_why = NULL; int h_tt = 1;
    fold_row(&h_tt, &h_why, !!strstr(js, "\"/api/lochashset"),
             "NOT REACHED: there is no /api/lochashset record, so the hash setter over an unknown value aborted");
    /* The observed run's records alone: the world where step 8 bails (the attacker's fragment equals u.hash)
       reads the attacker's own fragment, `{location.hash}.slice(1)`, and is a forced world. */
    fold_row(&h_tt, &h_why, param_value_only_observed(js, "/api/lochashset", "h", "x%20y"),
             "a read after `location.hash = u.hash` did not answer Chrome's x%20y in the observed run");
    fold_row(&h_tt, &h_why, !!strstr(js, "\"/api/lochashlit"),
             "there is no /api/lochashlit record, so a read after `location.hash = 'n'` did not answer `#n`");
    fold_row(&h_tt, &h_why, !strstr(js, "\"/api/lochashother"),
             "a /api/lochashother record exists: after `location.hash = 'n'` the fragment was read as the "
             "attacker's component rather than the page's literal");
    const Probe rows[] = {
        { "lochashset", h_tt, "/api/lochashset", SESS_EXPLORE, h_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_lochashset);
