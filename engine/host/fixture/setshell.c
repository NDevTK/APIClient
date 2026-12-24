#include "test_forced_rows.h"

/* The rows of the `setshell` document (fixture/setshell.h). */
static void probes_setshell(const char *js, Probe *tab, int *n) {
    static const char *const WANT[][4] = {
        { "/api/setshell", "t", "abcd", "a walk did not visit each member of its Set once, in order" },
        { "/api/setshell", "n", "4", "a Set does not have the four members of its world" },
        { "/api/setshellone", "t", "ab1cd", "the other world's walk did not visit each member of its Set once, in order" },
    };
    const char *why = NULL; int tt = 1;

    for (size_t i = 0; i < COUNTOF(WANT); i++)
        fold_row(&tt, &why, param_value_is(js, WANT[i][0], WANT[i][1], WANT[i][2]), WANT[i][3]);
    const Probe rows[] = { { "setshell", tt, "/api/setshell", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_setshell);
