#include "test_forced_rows.h"

/* The rows of the `ttcode` document (fixture/ttcode.h). */
static void probes_ttcode(const char *js, Probe *tab, int *n) {
    static const struct { const char *url, *log; } PATHS[] = {
        { "/api/tc-done-none",
          "direct_8.indirect_2.spread_3.string_4.html_object.object_object.fn_5.fnmix_6.fnstr_7"
          ".forged_5.forgedeval_SyntaxError.gen_8.syntax_SyntaxError.timer" },
        { "/api/tc-done-enforce",
          "direct_8.indirect_2.spread_3.string_EvalError.html_object.object_object.fn_EvalError"
          ".fnmix_EvalError.fnstr_EvalError.forged_EvalError.forgedeval_SyntaxError.gen_EvalErr"
          "or.syntax_SyntaxError.timer" },
    };
    const char *why = NULL;
    int tt = 1;

    for (size_t i = 0; i < COUNTOF(PATHS); i++)
        fold_row(&tt, &why, param_value_only_undriven(js, PATHS[i].url, "l", PATHS[i].log),
                 "NOT REACHED, or a TrustedScript does not compile as Chrome compiles it");
    const Probe rows[] = { { "trusted-code", tt, "/api/tc-done-", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_ttcode);
