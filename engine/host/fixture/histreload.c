#include "test_forced_rows.h"

/* The rows of the `histreload` document (fixture/histreload.h): `history.go(0)` reloads, which the page's
   `navigate` listener observes as a "reload" navigation, and the member returns to the script that called it. */
static void probes_histreload(const char *js, Probe *tab, int *n) {
    const char *hn_why = NULL, *ha_why = NULL;
    int hn_tt = 1, ha_tt = 1;

    fold_row(&hn_tt, &hn_why, !!strstr(js, "\"/api/hl-navigate\""),
             "NOT REACHED: there is no /api/hl-navigate record, so no navigate event reached the page's listener");
    fold_row(&hn_tt, &hn_why, param_value_is(js, "/api/hl-navigate", "type", "reload"),
             "the navigate event `history.go(0)` fired is not a \"reload\" navigation (HTML §7.2.5 step 4)");
    fold_row(&ha_tt, &ha_why, !!strstr(js, "\"/api/hl-after\""),
             "the script that called `history.go(0)` did not continue past it");
    const Probe rows[] = {
        { "hl-reload-navigate", hn_tt, "/api/hl-navigate", SESS_EXPLORE, hn_why },
        { "hl-after", ha_tt, "/api/hl-after", SESS_EXPLORE, ha_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_histreload);
