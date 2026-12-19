#include "test_forced_rows.h"
#include "solver/engine.h"

/* One `tt-eval` statement's row: reached, its createScript ran exactly once, and its `key` param reads `val`. */
static void tt_eval_row(const char *js, const char *url, const char *key, const char *val, int *tt,
                        const char **why) {
    char reach[64];

    snprintf(reach, sizeof reach, "\"%s\"", url);
    fold_row(tt, why, !!strstr(js, reach), "NOT REACHED: the statement's fetch record is absent");
    fold_row(tt, why, param_value_is(js, url, "n", "1"),
             "the default policy's createScript did not run for this compilation");
    fold_row(tt, why, !param_value_is(js, url, "n", "2"),
             "the default policy's createScript ran twice for one compilation — its answer was not carried across "
             "a rest or a fork");
    fold_row(tt, why, param_value_is(js, url, key, val), "the statement's own answer is not the browser's");
}

/* The rows of the `tt-eval` document (fixture/tt_eval.h): one createScript call per string compilation, across
   a parse rest and across a fork inside createScript, with Trusted Types' sink names. */
static void probes_tt_eval(const char *js, Probe *tab, int *n) {
    const char *rests = strstr(js, "\"twRegexpCompileRests\":");
    long nrests = rests ? strtol(rests + strlen("\"twRegexpCompileRests\":"), NULL, 10) : -1;
    const char *r_why = NULL; int r_tt = 1;
    tt_eval_row(js, "/api/te-rest", "s", "TrustedScript:eval", &r_tt, &r_why);
    fold_row(&r_tt, &r_why, param_value_is(js, "/api/te-rest", "m", "true"), "the rested direct eval's answer");
    const char *i_why = NULL; int i_tt = 1;
    tt_eval_row(js, "/api/te-ind", "s", "TrustedScript:eval", &i_tt, &i_why);
    fold_row(&i_tt, &i_why, param_value_is(js, "/api/te-ind", "m", "true"), "the rested indirect eval's answer");
    const char *p_why = NULL; int p_tt = 1;
    fold_row(&p_tt, &p_why, nrests >= 2, "the two long evals' parses did not each rest inside their literals");
    const char *f_why = NULL; int f_tt = 1;
    tt_eval_row(js, "/api/te-fork", "a", "x", &f_tt, &f_why);
    fold_row(&f_tt, &f_why, param_value_is(js, "/api/te-fork", "a", "o"),
             "the fork inside createScript did not carry its other arm to the eval");
    const char *d_why = NULL; int d_tt = 1;
    tt_eval_row(js, "/api/te-fn", "s", "TrustedScript:Function", &d_tt, &d_why);
    const char *t_why = NULL; int t_tt = 1;
    tt_eval_row(js, "/api/te-timer", "s", "TrustedScript:Window_setTimeout", &t_tt, &t_why);
    /* tt-eval-turn-gap: no turn of this document holds the thread for a quantum between two offers
       (`sliceOverrunGapWork`). Its work is the eval'd source's parse and regexp-literal compiles. */
    const char *g_why = NULL, *g_at = strstr(js, "\"sliceOverrunGapWork\":");
    long g_gap = g_at ? strtol(g_at + strlen("\"sliceOverrunGapWork\":"), NULL, 10) : -1;
    int g_tt = 1;
    fold_row(&g_tt, &g_why, g_gap >= 0, "the result document carries no `sliceOverrunGapWork`");
    fold_row(&g_tt, &g_why, g_gap >= 0 && g_gap < ENGINE_QUANTUM_WORK,
             "a turn held the thread for a quantum or more between two offers: an eval'd source's compile ran a "
             "30,002-byte literal's scan and regexp compile with no suspend point offered before the quantum was "
             "spent, so its first offer came the length of the page's tokens late");
    const Probe rows[] = {
        { "tt-eval-turn-gap", g_tt, "/api/te-rest", SESS_EXPLORE, g_why },
        { "tt-eval-rest", r_tt, "/api/te-rest", SESS_EXPLORE, r_why },
        { "tt-eval-indirect", i_tt, "/api/te-ind", SESS_EXPLORE, i_why },
        { "tt-eval-rests", p_tt, "/api/te-rest", SESS_EXPLORE, p_why },
        { "tt-eval-fork", f_tt, "/api/te-fork", SESS_EXPLORE, f_why },
        { "tt-eval-function", d_tt, "/api/te-fn", SESS_EXPLORE, d_why },
        { "tt-eval-timer", t_tt, "/api/te-timer", SESS_EXPLORE, t_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_tt_eval);
