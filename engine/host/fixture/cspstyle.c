#include "test_forced_rows.h"

/* The rows of the `cspstyle` and `cspstylefork` documents (fixture/cspstyle.h). */
static void probes_cspstyle(const char *js, Probe *tab, int *n) {
    const char *why = NULL;
    int tt = 1;

    fold_row(&tt, &why, param_value_only_undriven(js, "/api/ck-done", "log", "axwidth:5px,d,height: 4px;,h4,i"),
             "NOT REACHED, or a refused `style` declared something, or a write no policy is asked about did not");
    fold_row(&tt, &why, param_value_only_undriven(js, "/api/ck-done", "n", "3"), "the violations are not three");
    fold_row(&tt, &why, param_value_only_undriven(js, "/api/ck-done", "d", "true"),
             "setAttribute's violation is not at the element it was refused on");
    const Probe rows[] = { { "csp-style-attribute", tt, "/api/ck-done", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_cspstyle);

static void probes_cspstylefork(const char *js, Probe *tab, int *n) {
    const char *why = NULL;
    int tt = 1;

    fold_row(&tt, &why, param_value_only_undriven(js, "/api/cf-done-open", "w", "9px") &&
                            param_value_only_undriven(js, "/api/cf-done-open", "c", "9px"),
             "NOT REACHED, or the path that adds no policy has its style refused");
    fold_row(&tt, &why, param_value_only_undriven(js, "/api/cf-done-strict", "w", "5px") &&
                            param_value_only_undriven(js, "/api/cf-done-strict", "c", "5px"),
             "the refused write did not leave the declarations as they were");
    fold_row(&tt, &why, param_value_only_undriven(js, "/api/cf-done-strict", "a", "width:9px"),
             "the refused write's text does not read back");
    const Probe rows[] = { { "csp-style-per-path", tt, "/api/cf-done-", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_cspstylefork);
