#include "test_forced_rows.h"
#include "solver/engine.h"
#include "fixture/orphanrest.h"

/* The row of the `orphanrest` document (fixture/orphanrest.h): the boot program's answer and the preferred drive
   reached their records, a walk that reached its whole world tested the ORPHANREST_N closures, and no turn of
   the document retired a quantum with no suspend point (`sliceOverrunSeamless`) or held the thread for one between
   two offers (`sliceOverrunGapWork`). The walk runs in an analysis span and retires nothing, so the two slice rows
   read the boot program's own work. */
static void probes_orphanrest(const char *js, Probe *tab, int *n) {
    const char *why = NULL, *at = strstr(js, "\"sliceOverrunGapWork\":");
    const char *fat = strstr(js, "\"_orphanWalksFull\":"), *eat = strstr(js, "\"_orphanWalkEntries\":");
    const char *sat = strstr(js, "\"sliceOverrunSeamless\":");
    long gap = at ? strtol(at + strlen("\"sliceOverrunGapWork\":"), NULL, 10) : -1;
    long seamless = sat ? strtol(sat + strlen("\"sliceOverrunSeamless\":"), NULL, 10) : -1;
    long long full = fat ? strtoll(fat + strlen("\"_orphanWalksFull\":"), NULL, 10) : -1;
    long long entries = eat ? strtoll(eat + strlen("\"_orphanWalkEntries\":"), NULL, 10) : -1;
    int tt = 1;

    fold_row(&tt, &why, param_value_is(js, "/api/orphrest/end", "n", ORPHANREST_STR(ORPHANREST_N)),
             "NOT REACHED: no /api/orphrest/end record with the box's length, so the boot program did not finish");
    fold_row(&tt, &why, !!strstr(js, "\"/api/orphrest/drive\""),
             "NOT REACHED: no /api/orphrest/drive record, so no orphan take handed over the preferred body");
    fold_row(&tt, &why, full >= 1 && entries >= ORPHANREST_N,
             "the result document carries no `_orphanWalksFull` or `_orphanWalkEntries`, or no walk ran to the end "
             "of its world's reach over the box's closures");
    fold_row(&tt, &why, gap >= 0 && seamless >= 0,
             "the result document carries no `sliceOverrunGapWork` or `sliceOverrunSeamless`");
    fold_row(&tt, &why, seamless == 0,
             "a turn retired a quantum or more with no suspend point offered: an orphan walk over the box's "
             "closures marked them in one activation");
    fold_row(&tt, &why, gap >= 0 && gap < ENGINE_QUANTUM_WORK,
             "a turn held the thread for a quantum or more between two offers");
    const Probe rows[] = { { "orphan-walk-rest", tt, "/api/orphrest/end", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, 1);
}

TF_ROWS(probes_orphanrest);
