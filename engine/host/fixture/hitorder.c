#include "test_forced_rows.h"

/* The row of the `hitorder` document (fixture/hitorder.h): the hit test's tree-order tie-break between two
   block boxes of one stacking context answers Chrome's frontmost box, and
   the document's answer inside a closed shadow tree is its host. */
static void probes_hitorder(const char *js, Probe *tab, int *n) {
    const char *why = NULL;
    int tt = 1;

    fold_row(&tt, &why, !!strstr(js, "\"/api/hitorder"),
             "NOT REACHED: there is no /api/hitorder record, so the document aborted before its load listener's "
             "fetch");
    fold_row(&tt, &why, param_value_is(js, "/api/hitorder", "inner", "hi"),
             "the hit test at (10, 10) did not answer the inner block, which CSS 2.1 §9.9.1's tree order paints "
             "after its parent");
    fold_row(&tt, &why, param_value_is(js, "/api/hitorder", "outer", "ho"),
             "the hit test at (150, 80) did not answer the outer block, which tree order paints after the body");
    fold_row(&tt, &why, param_value_is(js, "/api/hitorder", "host", "hh"),
             "the element at a point inside a closed shadow tree is not its host");
    const Probe rows[] = {
        { "hitorder-tree-order", tt, "/api/hitorder", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_hitorder);
