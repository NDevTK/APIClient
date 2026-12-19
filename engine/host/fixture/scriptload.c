#include "test_forced_rows.h"

/* The rows of the `scriptload` document (fixture/scriptload.h): the order its window `load` listener reported on
   the page's own run, every value Chrome 153.0.8010.12's. */
static void probes_scriptload(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *param, *want, *why; } R[] = {
        { "scriptload-parsed", "seq", "B.Bm.Bl.F.Fl.I.P.Pm.Pl",
          "HTML §4.12.1.1 execute the script element step 8 did not fire `load` at each parsed script from an "
          "external file (B, F, P), after the microtask its program queued and before the parser read on, or fired "
          "it at the inline one (XI)" },
        { "scriptload-inserted", "dyn", "DI.D.Dm.Dl",
          "HTML §4.12.1.1 execute the script element step 8 did not fire `load` at the external script a script "
          "inserted (D) after the microtask it queued, or fired it at the inserted inline one (XD)" },
    };

    for (int i = 0; i < (int)COUNTOF(R); i++) {
        const char *why = NULL; int tt = 1;
        fold_row(&tt, &why, !!strstr(js, "\"/api/slorder\""),
                 "NOT REACHED: the window's load listener made no request");
        fold_row(&tt, &why, param_value_only_undriven(js, "/api/slorder", R[i].param, R[i].want), R[i].why);
        const Probe row[] = { { R[i].row, tt, "/api/slorder", SESS_EXPLORE, why } };
        probes_append(tab, n, row, 1);
    }
}

TF_ROWS(probes_scriptload);
