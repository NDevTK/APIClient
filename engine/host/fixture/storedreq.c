#include "test_forced_rows.h"

/* The rows of the `storedreq` document (fixture/storedreq.h). */
static void probes_storedreq(const char *js, Probe *tab, int *n) {
    const StoredSend s = stored_send(js, "/api/sr-track", 1);
    const char *rs_why = NULL;
    int rs_tt = 1;
    const char *nr_why = NULL;
    int nr_tt = 1;
    const char *np_why = NULL;
    int np_tt = 1;
    int seen, marked, plain;

    fold_row(&rs_tt, &rs_why, !!strstr(js, "\"/api/sr-ref-saved\""),
             "NOT REACHED: there is no /api/sr-ref-saved record, so the load that saves `?ref=` never ran");
    rq_marks(js, "/api/sr-never", &seen, &marked, &plain);
    fold_row(&nr_tt, &nr_why, seen > 0, "NOT REACHED: there is no /api/sr-never record");
    fold_row(&np_tt, &np_why, marked == 0 && plain == seen,
             "a record rooted only in a key the page never writes carries the mark, so a precondition was read as "
             "an attacker source");
    const Probe rows[] = {
        { "sq-ref-saved", rs_tt, "srAsk", SESS_EXPLORE, rs_why },
        { "sq-track-reached", s.reached_tt, "srRef", SESS_EXPLORE, s.reached_why },
        { "sq-track-marked", s.marked_tt, "srRef", SESS_EXPLORE, s.marked_why },
        { "sq-track-open", s.open_tt, "srRef", SESS_EXPLORE, s.open_why },
        { "sq-track-verified", s.verified_tt, "srRef", SESS_EXPLORE, s.verified_why },
        { "sq-never-reached", nr_tt, "srNever", SESS_EXPLORE, nr_why },
        { "sq-never-plain", np_tt, "srNever", SESS_EXPLORE, np_why, .reach = "sq-never-reached" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_storedreq);
