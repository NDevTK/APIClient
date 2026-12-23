#include <stdio.h>
#include <string.h>

#include "test_forced_rows.h"

/* The rows of the `agentcompile` document (fixture/agentcompile.h). */
static void probes_agentcompile(const char *js, Probe *tab, int *n) {
    const char *why = NULL, *cold = strstr(js, "\"_cold\":{"), *rebuilt = cold ? strstr(cold, "\"rebuilt\":") : NULL;
    int tt = 1;

    fold_row(&tt, &why, rebuilt != NULL && strncmp(rebuilt, "\"rebuilt\":0", 11) != 0,
             "NOT REACHED: RAM pressure rebuilt no member, so no replay passed a held compile beside a worker");
    fold_row(&tt, &why, param_value_is(js, "/api/ac-rows", "n", "4"),
             "NOT REACHED: no world loaded the four scripts");
    for (int k = 0; k < 4; k++) {
        char lit[8];

        snprintf(lit, sizeof lit, "%d", k);
        fold_row(&tt, &why, param_value_is(js, "/api/ac-arm", "k", lit),
                 "an arm of a script's read of the fragment did not run");
    }
    const Probe rows[] = { { "agent-compile-replay", tt, "/api/ac-rows", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_agentcompile);
