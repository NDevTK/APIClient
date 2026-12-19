#include "test_forced_rows.h"
#include "core/frame/navigable.h"

/* The rows of the `gcsale` document (fixture/gcsale.h). */
static void probes_gcsale(const char *js, Probe *tab, int *n) {
    /* The collections a sale owes visit the sold member's neighbourhood: their trials join fewer JS objects than
       were live when each was seeded, where a trial over the whole runtime joins every one. A neighbourhood can
       be most of the heap (the arm holding its own 800,000 objects is sold too), so work against the live count
       is no measure of it. Ladder: the realm existed, pressure sold its holder, the sale's collection freed it,
       and what its trials joined. */
    const char *gs_why = NULL;
    int gs_tt = 1;
    fold_row(&gs_tt, &gs_why, navigable_realm_made() >= 1,
             "NOT REACHED: no child realm was made, so the holder arm never opened its popup");
    fold_row(&gs_tt, &gs_why,
             tf_census_row(js, "_cold", "soldFlows") >= 1 && tf_census_row(js, "_heap", "gcSaleBatches") >= 1,
             "NOT REACHED: RAM pressure sold no batch in the census this row reads, so the holder was never sold");
    fold_row(&gs_tt, &gs_why, tf_census_row(js, "_heap", "childRealms") == 0,
             "pressure sold the holder and the realm is still live: the collection the sale owes did not free "
             "the cycle the sold member alone held");
    fold_row(&gs_tt, &gs_why, tf_census_row(js, "_heap", "gcScoped") >= 1,
             "NOT REACHED: no scoped collection finished, so no sale's neighbourhood was collected");
    fold_row(&gs_tt, &gs_why,
             tf_census_row(js, "_heap", "gcScopedJoined") < tf_census_row(js, "_heap", "gcScopedLive"),
             "`_heap.gcScopedJoined` is not below `_heap.gcScopedLive`: a sale's scoped trial joined every JS "
             "object live at its begin, so it walked the whole runtime to free what one sold member held");
    const Probe rows[] = {
        { "sale-collection-costs-its-neighbourhood", gs_tt, "/api/gcsale", SESS_EXPLORE, gs_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_gcsale);
