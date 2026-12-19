#include "test_forced_rows.h"
#include "fixture/reachwrap.h"

/* The row of the `reachwrap` document (fixture/reachwrap.h): both arms reached their end with an element of their
   own over the whole box, and two walks reached their whole worlds over its closures, so the first to end was
   released while the other's take was open past the realm's edges. The dev release assert (quickjs.c's
   FLOW_MARKS_RELEASE) is what this row exercises: a realm that handed a reach another timeline's wrapper aborts
   the run there. */
static void probes_reachwrap(const char *js, Probe *tab, int *n) {
    const char *why = NULL;
    const char *fat = strstr(js, "\"_orphanWalksFull\":"), *eat = strstr(js, "\"_orphanWalkEntries\":");
    long long full = fat ? strtoll(fat + strlen("\"_orphanWalksFull\":"), NULL, 10) : -1;
    long long entries = eat ? strtoll(eat + strlen("\"_orphanWalkEntries\":"), NULL, 10) : -1;
    int tt = 1;

    fold_row(&tt, &why, param_value_is(js, "/api/reachwrap/end", "n", REACHWRAP_STR(REACHWRAP_N)),
             "NOT REACHED: no /api/reachwrap/end record with the whole box, so the boot program did not build it");
    fold_row(&tt, &why, param_value_is(js, "/api/reachwrap/end", "r", "1"),
             "NOT REACHED: no /api/reachwrap/end record of the `#rw` arm, so the fragment did not fork the boot "
             "program");
    fold_row(&tt, &why, param_value_is(js, "/api/reachwrap/end", "el", "p"),
             "NOT REACHED: an /api/reachwrap/end record names no element, so an arm made no node of its own");
    fold_row(&tt, &why, full >= 2 && entries >= 2 * (long long)REACHWRAP_N,
             "the result document carries no `_orphanWalksFull` or `_orphanWalkEntries`, or fewer than two walks "
             "reached their whole worlds over the box, so no take was open beside the other arm's release");
    const Probe rows[] = { { "reach-wrap-release", tt, "/api/reachwrap/end", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, 1);
}

TF_ROWS(probes_reachwrap);
