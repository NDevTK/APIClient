#include "test_forced_rows.h"

/* The rows of the `csp-eval` document (fixture/csp_eval.h): every string compilation throws an EvalError or
   returns 0, and each reports a script-src violation carrying its 'report-sample'. */
static void probes_csp_eval(const char *js, Probe *tab, int *n) {
    const char *t_why = NULL; int t_tt = 1;
    fold_row(&t_tt, &t_why, !!strstr(js, "\"/api/ce-throws\""), "NOT REACHED: no /api/ce-throws record");
    fold_row(&t_tt, &t_why, param_value_is(js, "/api/ce-throws", "d", "EvalError"),
             "a direct eval under a script-src without 'unsafe-eval' did not throw an EvalError");
    fold_row(&t_tt, &t_why, param_value_is(js, "/api/ce-throws", "i", "EvalError"),
             "an indirect eval under a script-src without 'unsafe-eval' did not throw an EvalError");
    fold_row(&t_tt, &t_why, param_value_is(js, "/api/ce-throws", "f", "EvalError"),
             "a Function constructor under a script-src without 'unsafe-eval' did not throw an EvalError");
    fold_row(&t_tt, &t_why, param_value_is(js, "/api/ce-throws", "t", "0"),
             "setTimeout with a string handler refused by the policy did not return 0 (HTML §8.7 step 1.5)");
    const char *v_why = NULL; int v_tt = 1;
    fold_row(&v_tt, &v_why, !!strstr(js, "\"/api/ce-viol\""), "NOT REACHED: no /api/ce-viol record");
    fold_row(&v_tt, &v_why, param_value_is(js, "/api/ce-viol", "n", "4"),
             "the four refused compilations did not each queue one securitypolicyviolation event");
    fold_row(&v_tt, &v_why, param_value_is(js, "/api/ce-viol", "dir", "script-src")
                                && param_value_is(js, "/api/ce-viol", "uri", "eval"),
             "the first violation is not CSP §4.4.1's script-src violation with resource \"eval\"");
    fold_row(&v_tt, &v_why, param_value_is(js, "/api/ce-viol", "smp", "ceOne"),
             "the first violation's sample is not the code under 'report-sample'");
    fold_row(&v_tt, &v_why, param_value_is(js, "/api/ce-viol", "r", "false"),
             "the refused string timer ran");
    const Probe rows[] = {
        { "csp-eval-throws", t_tt, "/api/ce-throws", SESS_EXPLORE, t_why },
        { "csp-eval-violations", v_tt, "/api/ce-viol", SESS_EXPLORE, v_why, 0, "csp-eval-throws" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_csp_eval);
