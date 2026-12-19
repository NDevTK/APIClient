#include "test_forced_rows.h"

/* The rows of the `travnav` document (fixture/travnav.h): `history.back()` fires a cancelable traverse navigate
   event, and canceling it leaves the document at the pushed entry. */
static void probes_travnav(const char *js, Probe *tab, int *n) {
    const char *ev_why = NULL; int ev_tt = 1;
    const char *cx_why = NULL; int cx_tt = 1;

    fold_row(&ev_tt, &ev_why, !!strstr(js, "\"/api/travnav\""),
             "NOT REACHED: no /api/travnav record, so no navigate event reached the listener on history.back()");
    fold_row(&ev_tt, &ev_why, param_value_only_all(js, "/api/travnav", "t", "traverse") &&
                              param_value_only_all(js, "/api/travnav", "c", "true") &&
                              param_value_only_all(js, "/api/travnav", "s", "true"),
             "HTML §7.4.6.1 step 5: history.back()'s navigate event is not a cancelable same-document "
             "\"traverse\" (§7.2.6.10.4 inner steps 8-9)");
    fold_row(&cx_tt, &cx_why, !!strstr(js, "\"/api/travnavend\""),
             "NOT REACHED: no /api/travnavend record, so the document's later read never ran");
    fold_value_only(&cx_tt, &cx_why, js, "/api/travnavend", "h", "%23b",
             "HTML §7.4.6.1 step 5: a traversal whose navigate event was canceled was applied anyway — the document "
                    "left the pushed entry's #b");
    const Probe rows[] = {
        { "travnav-event", ev_tt, "/api/travnav", SESS_EXPLORE, ev_why },
        { "travnav-cancel", cx_tt, "/api/travnavend", SESS_EXPLORE, cx_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_travnav);
