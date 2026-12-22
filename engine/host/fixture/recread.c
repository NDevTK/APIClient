#include "test_forced_rows.h"

/* The rows of the `recread` document (fixture/recread.h): a freeze froze a component record (`recFrozen`), the
   writing arm's, and none whose flow side equals its baseline (`recFrozenSame`) — every write here changes the value,
   so an equal pair would be a capture for a read — and each world still reads its own `q.x`. */

static void probes_recread(const char *js, Probe *tab, int *n) {
    const char *rr_why = NULL; int rr_tt = 1;

    fold_row(&rr_tt, &rr_why, tf_census_row(js, "_cold", "recFrozen") > 0,
             "NOT ARMED: no freeze froze a component record, so the writing arm's `q.x` was never captured");
    fold_row(&rr_tt, &rr_why, tf_census_row(js, "_cold", "recFrozenSame") == 0,
             "a freeze froze a component record whose flow side equals its baseline (`recFrozenSame`): in this "
             "document every write changes the value, so the entry was captured for a read");
    fold_row(&rr_tt, &rr_why, param_value_is(js, "/api/rr/w", "x", "9"),
             "NOT REACHED: the writing arm reported no /api/rr/w?x=9, so its record lost its write at a freeze");
    fold_row(&rr_tt, &rr_why, param_value_is(js, "/api/rr/r", "x", "5") && param_value_count_of(js, "/api/rr/r", "x", "9") == 0,
             "the reading arm did not report x=5 alone: the sibling's write reached a world that only read the record");
    fold_row(&rr_tt, &rr_why, param_value_is(js, "/api/rr/r", "y", "4") && param_value_is(js, "/api/rr/w", "y", "4"),
             "a world reported another `p.y` than 4: a record every arm only read came back changed");
    const Probe rows[] = {
        { "rec-read-uncaptured", rr_tt, "__tfRecReadRole", SESS_EXPLORE, rr_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_recread);
