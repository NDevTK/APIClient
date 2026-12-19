#include "test_forced_rows.h"

/* The rows of the `candbase` document (fixture/candbase.h): the markup search over absent application state fires
   while the family that detected it emits on every task, from a candidate rebuilt from the baseline on its path. */
static void probes_candbase(const char *js, Probe *tab, int *n) {
    int st = s_stage(js, "innerHTML", "{state}.cbhtml");
    const char *fb_why = NULL; int fb_tt = 1;

    fold_row(&fb_tt, &fb_why, st != S_UNSEEN,
             "NOT REACHED: no innerHTML @S record carries {state}.cbhtml, so the state never reached the markup "
             "write tainted");
    fold_row(&fb_tt, &fb_why, sr_census(js, "armsSeeded") <= 0,
             "NOT REACHED: a candidate was forked off a snapshot, so this run did not rebuild one from the baseline");
    fold_row(&fb_tt, &fb_why, st == S_FIRED,
             "the innerHTML <- {state}.cbhtml search did not fire while its document's family kept emitting: its "
             "candidate rebuilt from the baseline was not served in the account of the flow that froze its path");
    const Probe rows[] = {
        { "cbase-fired", fb_tt, "'cbaseOut'", SESS_EXPLORE, fb_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_candbase);
