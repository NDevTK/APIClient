#include "test_forced_rows.h"
#include "fixture/scrollbarwidth.h"

/* The rows of the `scrollbarwidth` document (fixture/scrollbarwidth.h). scrollbar-width-property: the grammar,
   specified and computed values and the scroll box's sizes, as Chrome 155 reads them. scrollbar-width-fork: after
   a fork, each world reads its own arm's value. */
static void probes_scrollbarwidth(const char *js, Probe *tab, int *n) {
    const char *fk_why = NULL;
    int fk_tt = 1;

    fold_row(&fk_tt, &fk_why, param_value_is(js, "/api/scrollbarwidthfork", "r", "W"),
             "no world where the storage read pinned `w` read its own arm's value");
    fold_row(&fk_tt, &fk_why, param_value_is(js, "/api/scrollbarwidthfork", "r", "A"),
             "no world on the other arm read its own value");
    fold_row(&fk_tt, &fk_why, param_value_count(js, "/api/scrollbarwidthfork", "r") == 2,
             "the fork did not end in exactly two worlds: a BAD world read another world's value or a stale one, or "
             "a world forked before the fork paragraph reached it");
    const Probe rows[] = {
        { "scrollbar-width-property", page_verdict(js, "/api/scrollbarwidth", "SCROLLBARWIDTH"), "/api/scrollbarwidth", SESS_EXPLORE },
        { "scrollbar-width-fork", fk_tt, "/api/scrollbarwidthfork", SESS_EXPLORE, fk_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_scrollbarwidth);
