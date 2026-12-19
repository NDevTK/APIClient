#include "test_forced_rows.h"
#include "solver/engine.h"

/* The row of the `decrest` document (fixture/decrest.h): the program's answer reached its record, and no turn of the
   document held the thread for a quantum between two offers (`sliceOverrunGapWork`), so the decode of the
   script's reply rested inside its 2,097,152 bytes. */
static void probes_decrest(const char *js, Probe *tab, int *n) {
    const char *why = NULL, *at = strstr(js, "\"sliceOverrunGapWork\":");
    long gap = at ? strtol(at + strlen("\"sliceOverrunGapWork\":"), NULL, 10) : -1;
    int tt = 1;

    fold_row(&tt, &why, !!strstr(js, "\"/api/dec-rest\""), "NOT REACHED: the program's record is absent");
    fold_row(&tt, &why, param_value_is(js, "/api/dec-rest", "n", "2097152"),
             "the program's answer is not the literal's 2,097,152 characters");
    fold_row(&tt, &why, gap >= 0, "the result document carries no `sliceOverrunGapWork`");
    fold_row(&tt, &why, gap >= 0 && gap < ENGINE_QUANTUM_WORK,
             "a turn held the thread for a quantum or more between two offers: the decode of a classic script's "
             "reply of 2,097,152 bytes ran with no suspend point offered");
    const Probe rows[] = { { "decode-rest", tt, "/api/dec-rest", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, 1);
}

TF_ROWS(probes_decrest);
