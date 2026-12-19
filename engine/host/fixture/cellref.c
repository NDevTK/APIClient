#include "test_forced_rows.h"

/* The rows of the `cellref` document (fixture/cellref.h): the writer arm reads back its own closure, and the
   sibling reads its own `base` on every record after the writer stored a closure into the shared cell through a
   reference object. */
static void probes_cellref(const char *js, Probe *tab, int *n) {
    const char *w_why = NULL; int w_tt = 1;
    fold_row(&w_tt, &w_why, param_value_is(js, "/api/cr-wrote", "v", "fn"),
             "no /api/cr-wrote?v=fn record: the arm that wrote a closure into the cell did not read it back");
    const char *o_why = NULL; int o_tt = 1;
    fold_row(&o_tt, &o_why, param_value_only_undriven(js, "/api/cr-read", "v", "base"),
             "a /api/cr-read record's v is not the sibling's own `base` (or there is none): the writer's closure, "
             "stored through a reference object's binding, reached the arm that never wrote it");
    const Probe rows[] = {
        { "cr-wrote", w_tt, "/api/cr-wrote", SESS_EXPLORE, w_why },
        { "cr-own", o_tt, "/api/cr-read", SESS_EXPLORE, o_why, .gate = "cr-wrote" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_cellref);
