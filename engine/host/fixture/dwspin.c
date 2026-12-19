#include "test_forced_rows.h"

/* The row of the `dwspin` document (fixture/dwspin.h): the order its last script reported on the page's own run,
   Chrome 153.0.8010.12's. */
static void probes_dwspin(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;

    fold_row(&tt, &why, !!strstr(js, "\"/api/dwspin\""), "NOT REACHED: the page's last script made no request");
    fold_row(&tt, &why, param_value_only_undriven(js, "/api/dwspin", "seq", "w.M.W.n"),
             "HTML §13.2.7's execute the pending parsing-blocking scripts: the outer parser did not spin the event "
             "loop for a parsing-blocking script a write at nesting level 1 made (M after W), or the writing program "
             "did not run on past the write (w)");
    const Probe row[] = { { "dwspin-order", tt, "/api/dwspin", SESS_EXPLORE, why } };
    probes_append(tab, n, row, 1);
}

TF_ROWS(probes_dwspin);
