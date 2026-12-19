#include "test_forced_rows.h"

/* The rows of the `dwload` document (fixture/dwload.h): what its last script reported on the page's own run,
   every value Chrome 153.0.8010.12's. */
static void probes_dwload(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *param, *want, *why; } R[] = {
        { "dwload-inline", "i", "i",
          "HTML §8.4.3: markup a parser-executed script wrote was not parsed before the write returned" },
        { "dwload-pause", "seq", "w:undefined:nop.W.n:number:p",
          "HTML §13.2.6.4.8: a written parsing-blocking script did not pause the write (w: neither the script nor "
          "the paragraph after it before the write returns), or the outer parser did not run it before the next "
          "script (W, then n: both)" },
    };

    for (int i = 0; i < (int)COUNTOF(R); i++) {
        const char *why = NULL; int tt = 1;
        fold_row(&tt, &why, !!strstr(js, "\"/api/dwload\""), "NOT REACHED: the page's last script made no request");
        fold_row(&tt, &why, param_value_only_undriven(js, "/api/dwload", R[i].param, R[i].want), R[i].why);
        const Probe row[] = { { R[i].row, tt, "/api/dwload", SESS_EXPLORE, why } };
        probes_append(tab, n, row, 1);
    }
}

TF_ROWS(probes_dwload);
