#include "test_forced_rows.h"

/* The rows of the `realmfree` document (fixture/realmfree.h): the '#rf' arm's frame realm, materialized after that
   timeline forked and destroyed with its frame, is gone after the collection. */
static void probes_realmfree(const char *js, Probe *tab, int *n) {
    const char *c_why = NULL, *z_why = NULL;
    int c_tt = 1, z_tt = 1;
    fold_row(&c_tt, &c_why, !!strstr(js, "\"/api/rf-count\""),
             "NOT REACHED: there is no /api/rf-count record, so the '#rf' arm never reached the task after its "
             "collection");
    fold_row(&z_tt, &z_why, param_value_is(js, "/api/rf-count", "n", "0"),
             "the '#rf' arm's frame realm survived the collection after its frame was removed: /api/rf-count does "
             "not carry n=0, so something still holds the destroyed Document's realm");
    const Probe rows[] = {
        { "rf-counted", c_tt, "rfArm", SESS_EXPLORE, c_why },
        { "rf-reclaimed", z_tt, "rfArm", SESS_EXPLORE, z_why, .gate = "rf-counted" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_realmfree);
