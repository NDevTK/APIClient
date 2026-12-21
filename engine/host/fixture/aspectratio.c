#include "test_forced_rows.h"
#include "fixture/aspectratio.h"

/* The rows of the `aspectratio` document (fixture/aspectratio.h). aspect-ratio-layout: the grammar, the computed
   value and every built layout arm, as Chrome 155 reads them. aspect-ratio-fork: after a fork, each world lays
   out its own arm. */
static void probes_aspectratio(const char *js, Probe *tab, int *n) {
    const char *fk_why = NULL;
    int fk_tt = 1;

    fold_row(&fk_tt, &fk_why, param_value_is(js, "/api/aspectratiofork", "r", "W"),
             "no world where the storage read pinned `w` laid out its own `2` as 200x100");
    fold_row(&fk_tt, &fk_why, param_value_is(js, "/api/aspectratiofork", "r", "A"),
             "no world on the other arm laid out its own `4 / 1` as 200x50");
    fold_row(&fk_tt, &fk_why, param_value_count(js, "/api/aspectratiofork", "r") == 2,
             "the fork did not end in exactly two worlds: a BAD world laid out another world's ratio or a stale "
             "size, or a world forked before the fork paragraph reached it");
    const Probe rows[] = {
        { "aspect-ratio-layout", page_verdict(js, "/api/aspectratio", "ASPECTRATIO"), "/api/aspectratio", SESS_EXPLORE },
        { "aspect-ratio-fork", fk_tt, "/api/aspectratiofork", SESS_EXPLORE, fk_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_aspectratio);
