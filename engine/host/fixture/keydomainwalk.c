#include "test_forced_rows.h"
#include "test_forced_host.h"

/* The row of the `keydomainwalk` document (fixture/keydomainwalk.h): 200 unknown-key reads of a Document and a
   WindowProxy over 2,000 unnamed elements charge no walk of them, read as the run's share of `twDomWalkInput`. */

static void probes_keydomainwalk(const char *js, Probe *tab, int *n) {
    const char *why = NULL;
    int tt = 1;
    long walked = tf_result_long(js, "twDomWalkInput");

    DCHECK(g_tf_walk_at_run >= 0, "a document's rows were read before main recorded the walk census at its run");
    fold_row(&tt, &why, emitted_record_has(js, "/api/kdw-done", "\"door\":\"fetch\""),
             "NOT REACHED: no /api/kdw-done record, so the reads did not finish");
    fold_row(&tt, &why, walked >= g_tf_walk_at_run, "the result document carries no `twDomWalkInput` row, or one "
                                                    "below the census when the run began");
    walked -= g_tf_walk_at_run;
    fold_row(&tt, &why, walked >= 0 && walked < 100000,
             "the run charged 100,000 or more DOM-walk elements: an unknown-key read of a Document or a WindowProxy "
             "walked the 2,000 unnamed elements instead of asking the name index's values");
    const Probe rows[] = {
        { "keydomain-walk", tt, "kdwKey", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_keydomainwalk);
