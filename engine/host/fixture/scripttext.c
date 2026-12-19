#include "test_forced_rows.h"

/* The rows of the `scripttext` document (fixture/scripttext.h): what its script reported on the page's own run,
   every value Chrome 153.0.8010.12's. */
static void probes_scripttext(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *param, *want, *why; } R[] = {
        { "scripttext-run", "run", "yes",
          "HTML §4.12.1: a script whose `text` was set did not run its text on the append" },
        { "scripttext-get", "get", "same",
          "HTML §4.12.1: the `text` getter did not answer the child text content just set" },
        { "scripttext-child", "child", "ac",
          "HTML §4.12.1: the `text` getter did not answer the child text content (the Text children only)" },
        { "scripttext-set", "kids", "1:z", "HTML §4.12.1: the `text` setter did not string replace all" },
    };

    for (int i = 0; i < (int)COUNTOF(R); i++) {
        const char *why = NULL; int tt = 1;
        fold_row(&tt, &why, !!strstr(js, "\"/api/scripttext\""), "NOT REACHED: the page's script made no request");
        fold_row(&tt, &why, param_value_only_undriven(js, "/api/scripttext", R[i].param, R[i].want), R[i].why);
        const Probe row[] = { { R[i].row, tt, "/api/scripttext", SESS_EXPLORE, why } };
        probes_append(tab, n, row, 1);
    }
}

TF_ROWS(probes_scripttext);
