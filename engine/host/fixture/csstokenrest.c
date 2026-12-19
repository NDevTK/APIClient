#include "test_forced_rows.h"
#include "fixture/csstokenrest.h"

/* The row of the `csstokenrest` document (fixture/csstokenrest.h): the sheet's seven rules were built, and no turn
   retired a quantum with no suspend point (`sliceOverrunSeamless`). The rest unit's own dev assert
   (solver/rest_unit.c's overrun check) is the gate on a unit that charged the sheet whole. */
static void probes_csstokenrest(const char *js, Probe *tab, int *n) {
    const char *why = NULL, *sat = strstr(js, "\"sliceOverrunSeamless\":");
    long seamless = sat ? strtol(sat + strlen("\"sliceOverrunSeamless\":"), NULL, 10) : -1;
    int tt = 1;

    fold_row(&tt, &why, param_value_is(js, "/api/csstokenrest/end", "rules", "7"),
             "NOT REACHED: no /api/csstokenrest/end record naming seven rules, so the style sheet was not built whole");
    fold_row(&tt, &why, seamless == 0,
             "the result document carries no `sliceOverrunSeamless`, or a turn retired a quantum or more with no "
             "suspend point offered");
    const Probe rows[] = { { "css-token-rest", tt, "/api/csstokenrest/end", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, 1);
}

TF_ROWS(probes_csstokenrest);
