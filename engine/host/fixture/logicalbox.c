#include "test_forced_rows.h"
#include "fixture/logicalbox.h"

/* The rows of the `logicalbox` document (fixture/logicalbox.h). logical-box-property: the grammar, the
   serialization, the paired computed values and the used box, as Chrome 155 reads them. logical-box-fork: after
   a fork, each world lays out and reads its own arm. */
static void probes_logicalbox(const char *js, Probe *tab, int *n) {
    const char *fk_why = NULL;
    int fk_tt = 1;

    fold_row(&fk_tt, &fk_why, param_value_is(js, "/api/logicalboxfork", "r", "W"),
             "no world where the storage read pinned `w` laid its box out at its own inline-start margin");
    fold_row(&fk_tt, &fk_why, param_value_is(js, "/api/logicalboxfork", "r", "A"),
             "no world on the other arm laid its box out at its own inline-end margin");
    fold_row(&fk_tt, &fk_why, param_value_count(js, "/api/logicalboxfork", "r") == 2,
             "the fork did not end in exactly two worlds: a BAD world read another world's value or a stale one, or "
             "a world forked before the fork paragraph reached it");
    const Probe rows[] = {
        { "logical-box-property", page_verdict(js, "/api/logicalbox", "LOGICALBOX"), "/api/logicalbox", SESS_EXPLORE },
        { "logical-box-fork", fk_tt, "/api/logicalboxfork", SESS_EXPLORE, fk_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_logicalbox);
