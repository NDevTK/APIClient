#include "test_forced_rows.h"
#include "fixture/touchaction.h"

/* The rows of the `touchaction` document (fixture/touchaction.h). touch-action-property: the grammar, specified
   and computed values, as Chrome 155 reads them. touch-action-fork: after a fork, each world reads its own arm. */
static void probes_touchaction(const char *js, Probe *tab, int *n) {
    const char *fk_why = NULL;
    int fk_tt = 1;

    fold_row(&fk_tt, &fk_why, param_value_is(js, "/api/tactionfork", "r", "W"),
             "no world where the storage read pinned `w` read its own `pan-x pan-y`");
    fold_row(&fk_tt, &fk_why, param_value_is(js, "/api/tactionfork", "r", "A"),
             "no world on the other arm read its own `none`");
    fold_row(&fk_tt, &fk_why, param_value_count(js, "/api/tactionfork", "r") == 2,
             "the fork did not end in exactly two worlds: a BAD world read another world's value or a stale one, or "
             "a world forked before the fork paragraph reached it");
    const Probe rows[] = {
        { "touch-action-property", page_verdict(js, "/api/taction", "TOUCHACTION"), "/api/taction", SESS_EXPLORE },
        { "touch-action-fork", fk_tt, "/api/tactionfork", SESS_EXPLORE, fk_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_touchaction);
