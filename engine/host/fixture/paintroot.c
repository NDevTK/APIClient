#include "test_forced_rows.h"

/* The rows of the `paintroot` document (fixture/paintroot.h): a frame painted over a root whose `class` is
   unknown. */
static void probes_paintroot(const char *js, Probe *tab, int *n) {
    const char *pr_why = NULL; int pr_tt = 1;
    fold_row(&pr_tt, &pr_why, param_value_is(js, "/api/paintroot", "w", "prPAINTED"),
             "NOT REACHED: no /api/paintroot record, so no frame was painted over a document element whose "
             "`class` is unknown — update the rendering's step 22 built the root's cascade with no resting "
             "drive to keep the undecided class test's arm");
    const Probe rows[] = {
        { "paint-root-unknown-class", pr_tt, "/api/paintroot", SESS_EXPLORE, pr_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_paintroot);
