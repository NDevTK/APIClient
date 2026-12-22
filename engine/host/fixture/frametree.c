#include "test_forced_rows.h"

/* The row of the `frametree` document (fixture/frametree.h). */
static void probes_frametree(const char *js, Probe *tab, int *n) {
#define FT_BOTH "abc.abcd.abcde.abcdef.abdef.abdefg.aegbfd.aegbfd.true.aegbfd.aegbfd."
    const char *why = NULL; int tt = 1;

    fold_row(&tt, &why, param_value_is(js, "/api/ft", "o", FT_BOTH "aegbfd"),
             "window[i] does not list the frames in the order they were created");
    fold_row(&tt, &why, param_env_arm_is(js, "/api/ft", "o", FT_BOTH "egbfd"),
             "the world that removed a frame lists it, or the other world lost it");
    const Probe rows[] = { { "frametree", tt, "/api/ft", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_frametree);
