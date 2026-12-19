#include "test_forced_rows.h"

/* The rows of the `navdest` document (fixture/navdest.h): the navigate event's destination URL and the
   hashchange event's new URL are the address values the reply computed, so each listener's branch forks over the
   reply: the observed run answers Chrome's `ndsame` and `hcsame`, and a world where the reply differs reaches the
   other arm. */
static void probes_navdest(const char *js, Probe *tab, int *n) {
    const char *d_why = NULL, *h_why = NULL; int d_tt = 1, h_tt = 1;
    fold_row(&d_tt, &d_why, !!strstr(js, "\"/api/ndsame"),
             "NOT REACHED: there is no /api/ndsame record, so the navigate listener never answered Chrome's "
             "`ndsame`");
    fold_row(&d_tt, &d_why, !!strstr(js, "\"/api/ndother"),
             "there is no /api/ndother record: the navigate event's destination URL was bytes, so "
             "e.destination.url did not fork over the pushed route");
    fold_row(&h_tt, &h_why, !!strstr(js, "\"/api/hcsame"),
             "NOT REACHED: there is no /api/hcsame record, so the hashchange listener never answered Chrome's "
             "`hcsame`");
    fold_row(&h_tt, &h_why, !!strstr(js, "\"/api/hcother"),
             "there is no /api/hcother record: the hashchange event's newURL was bytes, so it did not fork over "
             "the assigned hash");
    const Probe rows[] = {
        { "navdest", d_tt, "/api/ndsame", SESS_EXPLORE, d_why },
        { "navdest", h_tt, "/api/hcsame", SESS_EXPLORE, h_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_navdest);
