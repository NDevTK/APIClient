#include "test_forced_rows.h"
#include "fixture/transitionstart.h"

/* The rows of the `transitionstart` document (fixture/transitionstart.h). transition-before-change: the elements a
   style change event starts transitions on, and the reads that are one, as Chrome 155's.
   transition-before-change-fork: each world starts, or does not start, its own transition. */
static void probes_transitionstart(const char *js, Probe *tab, int *n) {
    const char *fk_why = NULL;
    int fk = 1;

    fold_row(&fk, &fk_why, param_value_is(js, "/api/transitionstartfork", "r", "R"),
             "no world where the storage read pinned `r` started the transition its own event named");
    fold_row(&fk, &fk_why, param_value_is(js, "/api/transitionstartfork", "r", "X"),
             "no world on the other arm changed `opacity` and started nothing");
    fold_row(&fk, &fk_why, param_value_count(js, "/api/transitionstartfork", "r") == 2,
             "the fork did not end in exactly two worlds: a BAD world read another world's transitions");
    const Probe rows[] = {
        { "transition-before-change", page_verdict(js, "/api/transitionstart", "TRANSITIONSTART"), "/api/transitionstart",
          SESS_EXPLORE },
        { "transition-before-change-fork", fk, "/api/transitionstartfork", SESS_EXPLORE, fk_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_transitionstart);
