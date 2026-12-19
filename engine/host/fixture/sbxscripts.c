#include "test_forced_rows.h"

/* The rows of the `sbxscripts` document (fixture/sbxscripts.h): each value Chrome 155 answered for it. */
static void probes_sbxscripts(const char *js, Probe *tab, int *n) {
    static const char *const want[][2] = {
        { "script", "none" }, { "scriptc", "ran" }, { "dyn", "none" }, { "module", "none" }, { "hget", "null" },
        { "wget", "null" }, { "aget", "null" }, { "arun", "none" }, { "idl", "ran" }, { "eval", "ev" }, { "ns", "markup" }, { "nsc", "text" }, { "nsi", "markup" },
        { "nsic", "text" }, { "jhref", "none" }, { "jloc", "kept" }, { "resnap", "ran" },
        { "resnapc", "none" },
    };
    const char *why = NULL;
    int tt = 1;

    fold_row(&tt, &why, !!strstr(js, "\"/api/sbxscripts"),
             "NOT REACHED: there is no /api/sbxscripts record, so the parent's report timer never ran");
    for (size_t i = 0; i < COUNTOF(want); i++)
        fold_value_only(&tt, &why, js, "/api/sbxscripts", want[i][0], want[i][1],
                        "an /api/sbxscripts value is not the one Chrome 155 answered (fixture/sbxscripts.h)");
    /* §8.7 substep 9.5: Chrome 155 requests the allow-scripts frame's two timers and neither sandboxed one. */
    fold_row(&tt, &why, param_undriven_count(js, "/api/sbxtimer", "k", "fnc") > 0 &&
                        param_undriven_count(js, "/api/sbxtimer", "k", "strc") > 0,
             "NOT REACHED: the allow-scripts frame's setTimeout callbacks made no undriven /api/sbxtimer record");
    fold_row(&tt, &why, param_undriven_count(js, "/api/sbxtimer", "k", "fn") == 0 &&
                        param_undriven_count(js, "/api/sbxtimer", "k", "str") == 0,
             "a sandboxed window's setTimeout ran its function or string handler on the page's own run");
    const Probe rows[] = { { "sandboxed-scripts", tt, "/api/sbxscripts", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, 1);
}

TF_ROWS(probes_sbxscripts);
