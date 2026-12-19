#include "test_forced_rows.h"
#include "core/frame/navigable.h"

/* The rows of the `realmsellclose` document: realm-sell's ladder over a popup its holder closed before parking,
   with HTML §7.5.10's destroy as the rung between the realm's making and its holder's sale. */
static void probes_realmsellclose(const char *js, Probe *tab, int *n) {
    const char *rsc_why = NULL;
    int rsc_tt = 1;
    fold_row(&rsc_tt, &rsc_why, navigable_realm_made() >= 1,
             "NOT REACHED: no child realm was made, so the holder arm's `open()` and its read through the proxy "
             "never ran and this row says nothing about release");
    fold_row(&rsc_tt, &rsc_why, tf_census_row(js, "_heap", "destroyStep9Releases") >= 1,
             "the realm was made and §7.5.10's destroy never released its Document: the holder arm's close() "
             "did not definitely close the popup, so its traversable still names the realm");
    fold_row(&rsc_tt, &rsc_why, tf_census_row(js, "_cold", "soldFlows") >= 1,
             "the popup was destroyed and RAM pressure sold no flow, so its holder was never sold");
    fold_row(&rsc_tt, &rsc_why, tf_census_row(js, "_heap", "childRealms") == 0,
             "pressure sold the destroyed popup's holder and its realm is still live in the result document's "
             "heap census: no collection finished after the sale, or something holds it from outside every "
             "flow — read `childRealmsUnheldRooted` and the @REALMROOT chain");
    const Probe rows[] = {
        { "realm-sell-close", rsc_tt, "/api/rsclose", SESS_EXPLORE, rsc_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_realmsellclose);
