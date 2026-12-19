#include "test_forced_rows.h"

/* The rows of the `replytwice` document. RAM pressure sells the one arm parked on a fresh park of a pair the
   zone answered once, while the zone still owes that park's answer: the request was handed to the zone at the
   park, so the sale does not take it back, and the owed answer is written onto the records still keyed under
   the pair. Ladder: the answer was owed, pressure sold a flow, and the owed answer filled a record. */
static void probes_replytwice(const char *js, Probe *tab, int *n) {
    const char *r2_why = NULL;
    int r2_tt = 1;
    fold_row(&r2_tt, &r2_why, g_tf_r2.held >= 1,
             "NOT REACHED: no second park of /api/replytwice was shown while the first had been answered, so "
             "the holder arm never parked again on the pair and nothing was owed");
    fold_row(&r2_tt, &r2_why, tf_census_row(js, "_cold", "soldFlows") >= 1,
             "the answer was owed and RAM pressure sold no flow, so the holder's park was never dropped");
    fold_row(&r2_tt, &r2_why, g_tf_r2.owed_filled >= 1,
             "pressure sold a flow and the owed answer filled no record: the sale took back a request the zone "
             "was handed, or the answer never fell due");
    const Probe rows[] = {
        { "reply-twice", r2_tt, "/api/replytwice", SESS_EXPLORE, r2_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_replytwice);
