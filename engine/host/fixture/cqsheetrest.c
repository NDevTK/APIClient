#include "test_forced_rows.h"
#include "solver/engine.h"

/* The row of the `cqsheetrest` document (fixture/cqsheetrest.h): the member's answer reached its record with the
   `@container` rule's width, and no turn of the document held the thread for a quantum between two offers
   (`sliceOverrunGapWork`), so the sheet's parse for the query container's style rested. */
static void probes_cqsheetrest(const char *js, Probe *tab, int *n) {
    const char *why = NULL, *at = strstr(js, "\"sliceOverrunGapWork\":");
    long gap = at ? strtol(at + strlen("\"sliceOverrunGapWork\":"), NULL, 10) : -1;
    int tt = 1;

    fold_row(&tt, &why, !!strstr(js, "\"/api/cq-sheet\""), "NOT REACHED: the member's record is absent");
    fold_row(&tt, &why, param_value_is(js, "/api/cq-sheet", "w", "77"),
             "offsetWidth did not answer the 77px CSS Conditional 5 §5.4's `@container` rule gives the element inside "
             "a 300px `inline-size` container");
    fold_row(&tt, &why, gap >= 0, "the result document carries no `sliceOverrunGapWork`");
    fold_row(&tt, &why, gap >= 0 && gap < ENGINE_QUANTUM_WORK,
             "a turn held the thread for a quantum or more between two offers: the author match of a query "
             "container's style parsed a sheet of about 180 KiB with no suspend point offered");
    const Probe rows[] = { { "container-sheet-rest", tt, "/api/cq-sheet", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, 1);
}

TF_ROWS(probes_cqsheetrest);
