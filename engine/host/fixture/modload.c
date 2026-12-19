#include "test_forced_rows.h"

/* The rows of the `modload` document (fixture/modload.h): the order its window `load` listener reported on the
   page's own run, every value Chrome 153.0.8010.12's. */
static void probes_modload(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *param, *want, *why; } R[] = {
        { "modload-order", "seq", "S.A.Am.Amm.Al.Alm.B.B0.Bl.I.D.C.Cl.E.El",
          "HTML §4.12.1.1 execute the script element step 8 did not fire `load` at each module script from an "
          "external file once its run a module script returned and its microtask checkpoint drained (Am, Amm and "
          "B0 before the `load`), before the next module ran, or fired it at the inline one (XI)" },
        { "modload-tla", "tla", "after",
          "HTML §8.1.4.4 run a module script: a top-level await module's `load` waited for its evaluation promise "
          "rather than for 16.2.1.6.1.3 Evaluate ( ) to return" },
    };

    for (int i = 0; i < (int)COUNTOF(R); i++) {
        const char *why = NULL; int tt = 1;
        fold_row(&tt, &why, !!strstr(js, "\"/api/modload\""),
                 "NOT REACHED: the window's load listener made no request");
        fold_row(&tt, &why, param_value_only_undriven(js, "/api/modload", R[i].param, R[i].want), R[i].why);
        const Probe row[] = { { R[i].row, tt, "/api/modload", SESS_EXPLORE, why } };
        probes_append(tab, n, row, 1);
    }
}

TF_ROWS(probes_modload);
