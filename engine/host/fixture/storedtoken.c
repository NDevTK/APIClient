#include "test_forced_rows.h"

/* The rows of the `storedtoken` document (fixture/storedtoken.h). */
static void probes_storedtoken(const char *js, Probe *tab, int *n) {
    const StoredSend s = stored_send(js, "/api/sr-sync", 1);
    const char *ts_why = NULL;
    int ts_tt = 1;

    fold_row(&ts_tt, &ts_why, !!strstr(js, "\"/api/sr-tok-saved\""),
             "NOT REACHED: there is no /api/sr-tok-saved record, so the load that saves the fragment never ran");
    const Probe rows[] = {
        { "sq-tok-saved", ts_tt, "srTok", SESS_EXPLORE, ts_why },
        { "sq-sync-reached", s.reached_tt, "X-Sr-Tok", SESS_EXPLORE, s.reached_why },
        { "sq-sync-marked", s.marked_tt, "X-Sr-Tok", SESS_EXPLORE, s.marked_why },
        { "sq-sync-open", s.open_tt, "X-Sr-Tok", SESS_EXPLORE, s.open_why },
        { "sq-sync-verified", s.verified_tt, "X-Sr-Tok", SESS_EXPLORE, s.verified_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_storedtoken);
