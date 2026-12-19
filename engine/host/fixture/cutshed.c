#include "test_forced_rows.h"

/* The rows of the `cutshed` document (fixture/cutshed.h). The allocator's refusals reach the pager while the
   boot's snapshot is held, and the pager sheds it; engine_frontier_census asserts at every census that the shed
   is one of the refusal edge's five counted exits. Ladder: a snapshot was taken, the edge shed one. */

static void probes_cutshed(const char *js, Probe *tab, int *n) {
    const char *cs_why = NULL; int cs_tt = 1;

    fold_row(&cs_tt, &cs_why, tf_census_row(js, "_sourceCuts", "taken") > 0,
             "NOT REACHED: no snapshot was taken before the boot's read of location.hash");
    fold_row(&cs_tt, &cs_why, tf_census_row(js, "_cold", "pagedAsks") > 0,
             "a snapshot was held and the allocator never refused this instance, so the pager was never asked");
    fold_row(&cs_tt, &cs_why, tf_census_row(js, "_cold", "pagedShed") > 0,
             "the pager was asked and shed no snapshot: every refusal was answered another way");
    const Probe rows[] = {
        { "cut-shed", cs_tt, "csOut", SESS_EXPLORE, cs_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_cutshed);
