#include "test_forced_rows.h"

/* The rows of the `codepoint` document (fixture/codepoint.h): String.fromCodePoint over an unknown argument forks
   its RangeError tests, and a stated argument's test runs before the next argument's coercion. */
static void probes_codepoint(const char *js, Probe *tab, int *n) {
    const char *ce_why = NULL; int ce_tt = 1;
    fold_row(&ce_tt, &ce_why, param_env_arm_is(js, "/api/cp-env", "w", "cpSTRING") &&
                              param_env_arm_is(js, "/api/cp-env", "w", "cpRANGE"),
             "String.fromCodePoint over navigator.hardwareConcurrency did not run both completions of its steps "
             "2.b-2.c (the RangeError arm and the String arm)");
    fold_row(&ce_tt, &ce_why, param_value_count_of(js, "/api/cp-env", "w", "cpOTHER") == 0 &&
                              param_value_count_of(js, "/api/cp-env", "w", "cpNOTSTR") == 0,
             "a /api/cp-env record of cpOTHER or cpNOTSTR: String.fromCodePoint over an unknown threw something "
             "other than a RangeError, or completed with something other than a String");
    const char *ca_why = NULL; int ca_tt = 1;
    fold_row(&ca_tt, &ca_why, param_value_is(js, "/api/cp-abs", "w", "cpSTRING") &&
                              param_value_is(js, "/api/cp-abs", "w", "cpRANGE") &&
                              param_value_count_of(js, "/api/cp-abs", "w", "cpOTHER") == 0,
             "String.fromCodePoint over an unknown with no example did not reach exactly a RangeError arm and a "
             "String arm");
    const char *cv_why = NULL; int cv_tt = 1;
    fold_row(&cv_tt, &cv_why, param_value_is(js, "/api/cp-val", "c", "H"),
             "no /api/cp-val?c=H record: the String derived over hardwareConcurrency + 64 does not carry the code "
             "point its example (8) encodes");
    const char *co_why = NULL; int co_tt = 1;
    fold_row(&co_tt, &co_why, param_value_is(js, "/api/cp-order", "w", "cpRANGE") &&
                              param_value_count_of(js, "/api/cp-order", "w", "cpLATE") == 0,
             "String.fromCodePoint(-1, obj) ran obj's valueOf or threw no RangeError: step 2.c rejects -1 before "
             "the next element's ToNumber");
    const Probe rows[] = {
        { "cp-env-both", ce_tt, "/api/cp-env", SESS_EXPLORE, ce_why },
        { "cp-abs-both", ca_tt, "/api/cp-abs", SESS_EXPLORE, ca_why },
        { "cp-val-example", cv_tt, "/api/cp-val", SESS_EXPLORE, cv_why },
        { "cp-order", co_tt, "/api/cp-order", SESS_EXPLORE, co_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_codepoint);
