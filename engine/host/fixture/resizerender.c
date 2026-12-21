#include "test_forced_rows.h"
#include "fixture/resizerender.h"

/* The rows of the `resizerender` document (fixture/resizerender.h). resize-render-property: the grammar,
   specified and computed values and the user agent's values, as Chrome 155 reads them. resize-render-fork:
   after a fork, each world reads its own arm. */
static void probes_resizerender(const char *js, Probe *tab, int *n) {
    const char *fk_why = NULL;
    int fk_tt = 1;

    fold_row(&fk_tt, &fk_why, param_value_is(js, "/api/rzrenderfork", "r", "W"),
             "no world where the storage read pinned `w` read its own `vertical`");
    fold_row(&fk_tt, &fk_why, param_value_is(js, "/api/rzrenderfork", "r", "A"),
             "no world on the other arm read its own `auto` computed as `both`");
    fold_row(&fk_tt, &fk_why, param_value_count(js, "/api/rzrenderfork", "r") == 2,
             "the fork did not end in exactly two worlds: a BAD world read another world's value or a stale one, or "
             "a world forked before the fork paragraph reached it");
    const Probe rows[] = {
        { "resize-render-property", page_verdict(js, "/api/rzrender", "RESIZERENDER"), "/api/rzrender", SESS_EXPLORE },
        { "resize-render-fork", fk_tt, "/api/rzrenderfork", SESS_EXPLORE, fk_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_resizerender);
