#include "test_forced_rows.h"
#include "core/frame/navigable.h"

/* The rows of the `realmsell` document. */
static void probes_realmsell(const char *js, Probe *tab, int *n) {
    /* RAM pressure sells a parked arm that alone names a child realm, and the collection pressure owes after the
       sale frees it: the release path of a sold flow's realm, end to end. A sold holder stays on the frontier and
       is rebuilt by re-execution, whose open() makes a realm again, so the census is read for what a sale owes
       whatever the schedule: within one sample a realm was reclaimed (`childRealmsMade` above the peak). A sale
       whose realm survived would keep it live beside the one its rebuild makes, so the peak would climb with
       the realms made. `childRealmsUnheld` is no rung: it is an upper bound on what the next collection frees
       (solver/realm_holders.h), and a rebuilt holder's suspended frames, which it does not read, hold that
       holder's realm. Ladder: the realm existed, pressure sold a flow, a realm was reclaimed. */
    const char *rsell_why = NULL;
    int rsell_tt = 1;
    fold_row(&rsell_tt, &rsell_why, navigable_realm_made() >= 1,
             "NOT REACHED: no child realm was made, so the holder arm's `open()` and its read through the proxy "
             "never ran and this row says nothing about release");
    fold_row(&rsell_tt, &rsell_why, tf_census_row(js, "_cold", "soldFlows") >= 1,
             "the realm was made and RAM pressure sold no flow, so its holder was never sold: the other arm's "
             "growth did not pass the share's footprint mark after the holder parked");
    fold_row(&rsell_tt, &rsell_why,
             tf_census_row(js, "_heap", "childRealmsMade") > tf_census_row(js, "_heap", "childRealmsPeak"),
             "pressure sold the holder and `_heap.childRealmsMade` is not above `childRealmsPeak` in the same "
             "sample: no realm was reclaimed, so no collection finished after the sale");
    const Probe rows[] = {
        { "realm-sell", rsell_tt, "/api/realmsell", SESS_EXPLORE, rsell_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_realmsell);
