#include "test_forced_rows.h"
#include "fixture/logicalsize.h"

/* The rows of the `logicalsize` document (fixture/logicalsize.h). logical-size-property: the grammar, the
   serialization, the paired computed values and the used size, as Chrome 155 reads them. logical-size-fork: after
   a fork, each world lays out and reads its own arm. */
static void probes_logicalsize(const char *js, Probe *tab, int *n) {
    const char *fk_why = NULL;
    int fk_tt = 1;

    fold_row(&fk_tt, &fk_why, param_value_is(js, "/api/logicalsizefork", "r", "W"),
             "no world where the storage read pinned `w` laid its box out at its own 120px inline size");
    fold_row(&fk_tt, &fk_why, param_value_is(js, "/api/logicalsizefork", "r", "A"),
             "no world on the other arm laid its box out at its own 60px inline size");
    fold_row(&fk_tt, &fk_why, param_value_count(js, "/api/logicalsizefork", "r") == 2,
             "the fork did not end in exactly two worlds: a BAD world read another world's value or a stale one, or "
             "a world forked before the fork paragraph reached it");
    const Probe rows[] = {
        { "logical-size-property", page_verdict(js, "/api/logicalsize", "LOGICALSIZE"), "/api/logicalsize", SESS_EXPLORE },
        { "logical-size-fork", fk_tt, "/api/logicalsizefork", SESS_EXPLORE, fk_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_logicalsize);
