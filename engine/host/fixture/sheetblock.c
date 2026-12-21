#include "test_forced_rows.h"

/* The rows of the `sheetblock`, `sheetfork` and `dwpause` documents (fixture/sheetblock.h), every value Chrome
   159.0.8154.112's. */
static void probes_sheetblock(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *at, *param, *want, *why; } R[] = {
        { "sheetblock-order", "/api/sborder", "seq", "S1.T.A2.a.M.B2.C2.e.P0.D3",
          "HTML §13.2.7's execute the pending parsing-blocking scripts did not wait for the Document's script-blocking "
          "style sheets, a sheet in the body did not hold the parser, or the parser did not read on in a task of its own "
          "after a script it waited for" },
        { "sheetblock-style-load", "/api/sborder", "style", "1",
          "HTML §4.2.6 step 9: a parsed `style` had no `load` event" },
        { "sheetblock-frame", "/api/sbframe", "b", "1",
          "HTML §8.1.7.3 update the rendering step 3 did not remove a render-blocked document: a frame ran while a "
          "parser-inserted head sheet was loading" },
        { "dwpause-order", "/api/dwpause", "seq", "w0.v0.loading.T.X0.I1.L",
          "a script-created parser did not wait in its own task for a parsing-blocking script a write made" },
    };

    for (int i = 0; i < (int)COUNTOF(R); i++) {
        const char *why = NULL; int tt = 1;
        char quoted[64];

        snprintf(quoted, sizeof quoted, "\"%s\"", R[i].at);
        fold_row(&tt, &why, !!strstr(js, quoted), "NOT REACHED: the page's last script made no request");
        fold_row(&tt, &why, param_value_only_undriven(js, R[i].at, R[i].param, R[i].want), R[i].why);
        const Probe row[] = { { R[i].row, tt, R[i].at, SESS_EXPLORE, why } };
        probes_append(tab, n, row, 1);
    }
    {
        const char *why = NULL; int tt = 1;

        fold_row(&tt, &why, !!strstr(js, "\"/api/sheetfork0\"") && !!strstr(js, "\"/api/sheetfork1\""),
                 "NOT REACHED: one of the two worlds (the sheet's link kept, or removed) made no request");
        fold_row(&tt, &why, param_value_is(js, "/api/sheetfork0", "c", "rgb(1, 2, 3)") &&
                            param_value_is(js, "/api/sheetfork0", "n", "1"),
                 "the world that kept the link did not wait for its sheet");
        fold_row(&tt, &why, param_value_is(js, "/api/sheetfork1", "c", "rgb(0, 0, 0)") &&
                            param_value_is(js, "/api/sheetfork1", "n", "0"),
                 "the world that removed the link still waited for its sheet, or kept it: the script-blocking set or "
                 "the sheet is shared between flows");
        const Probe row[] = { { "sheetblock-fork", tt, "/api/sheetfork", SESS_EXPLORE, why } };
        probes_append(tab, n, row, 1);
    }
}

TF_ROWS(probes_sheetblock);
