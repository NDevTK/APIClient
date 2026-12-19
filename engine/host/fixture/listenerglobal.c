#include "test_forced_rows.h"

/* The rows of the `listenerglobal` document (fixture/listenerglobal.h). */
static void probes_listenerglobal(const char *js, Probe *tab, int *n) {
    const char *lg_why = NULL; int lg_tt = 1;
    fold_row(&lg_tt, &lg_why, !!strstr(js, "\"/api/lglobal\""),
             "NOT REACHED: there is no /api/lglobal record at all — the script threw before its fetch");
    fold_value_only(&lg_tt, &lg_why, js, "/api/lglobal", "v", "lg.main",
                    "DOM §2.9 Dispatching events (inner invoke step 2.8): the log is not `lg.main` — a listener whose "
             "realm's Document, or whose target's node document's, is no longer fully active ran, or the attached "
                    "child's listener or this realm's did not");
    const Probe rows[] = {
        { "listener-global-fully-active", lg_tt, "/api/lglobal", SESS_EXPLORE, lg_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_listenerglobal);
