#include "test_forced_rows.h"

/* The rows of the `armnode` document (fixture/armnode.h): every arm ran, and the arm forked under a non-root node
   was minted its fork-tree node after its fork, at its first dispatch, while the census counted it standing with
   none. */
static void probes_armnode(const char *js, Probe *tab, int *n) {
    const char *an_why = NULL; int an_tt = 1;
    long minted = tf_census_row(js, "_cold", "armNodesMinted"), unminted = tf_census_row(js, "_cold", "armsUnminted");

    fold_row(&an_tt, &an_why, minted >= 0 && unminted >= 0,
             "the census carries no `armNodesMinted` or `armsUnminted`");
    fold_row(&an_tt, &an_why, param_value_is(js, "/api/an-arm", "w", "boot") &&
                                  param_value_is(js, "/api/an-arm", "w", "top") &&
                                  param_value_is(js, "/api/an-arm", "w", "below"),
             "NOT REACHED: no /api/an-arm record of one of the worlds boot, top and below, so the arm forked under "
             "the top-level arm did not run within the session");
    fold_row(&an_tt, &an_why, minted > 0,
             "the arm forked under a non-root node ran with no node minted after its fork (`armNodesMinted`): its "
             "node was minted at the fork, so a never-dispatched arm still holds an account");
    const Probe rows[] = {
        { "arm-node-at-dispatch", an_tt, "anTop", SESS_EXPLORE, an_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_armnode);
