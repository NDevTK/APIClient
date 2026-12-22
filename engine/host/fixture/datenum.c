#include "test_forced_rows.h"

/* The rows of the `datenum` document (fixture/datenum.h): both arms of the gate after each coercion. */
static void probes_datenum(const char *js, Probe *tab, int *n) {
    const char *pl_why = NULL; int pl_tt = 1;
    fold_row(&pl_tt, &pl_why, param_env_arm_is(js, "/api/dn-plus", "w", "dnFUTURE") ||
                              param_env_arm_is(js, "/api/dn-plus", "w", "dnPRESENT"),
             "NOT REACHED: no /api/dn-plus record, so unary + over the clock's sum did not return");
    fold_row(&pl_tt, &pl_why, param_env_arm_is(js, "/api/dn-plus", "w", "dnFUTURE") &&
                              param_env_arm_is(js, "/api/dn-plus", "w", "dnPRESENT"),
             "only one arm of the gate after unary + ran, so the coercion collapsed the clock's unknown");
    const char *nm_why = NULL; int nm_tt = 1;
    fold_row(&nm_tt, &nm_why, param_env_arm_is(js, "/api/dn-number", "w", "dnFUTURE") ||
                              param_env_arm_is(js, "/api/dn-number", "w", "dnPRESENT"),
             "NOT REACHED: no /api/dn-number record, so Number() over the clock's difference did not return");
    fold_row(&nm_tt, &nm_why, param_env_arm_is(js, "/api/dn-number", "w", "dnFUTURE") &&
                              param_env_arm_is(js, "/api/dn-number", "w", "dnPRESENT"),
             "only one arm of the gate after Number() ran, so the coercion collapsed the clock's unknown");
    const char *st_why = NULL; int st_tt = 1;
    fold_row(&st_tt, &st_why, param_env_arm_is(js, "/api/dn-settime", "w", "dnFUTURE") ||
                              param_env_arm_is(js, "/api/dn-settime", "w", "dnPRESENT"),
             "NOT REACHED: no /api/dn-settime record, so setTime over the clock's sum did not return");
    fold_row(&st_tt, &st_why, param_env_arm_is(js, "/api/dn-settime", "w", "dnFUTURE") &&
                              param_env_arm_is(js, "/api/dn-settime", "w", "dnPRESENT"),
             "only one arm of the gate on the year after setTime ran, so the Date's [[DateValue]] was a number "
             "and not TimeClip of the clock's unknown");
    const char *ut_why = NULL; int ut_tt = 1;
    fold_row(&ut_tt, &ut_why, param_env_arm_is(js, "/api/dn-utc", "w", "dnFUTURE") ||
                              param_env_arm_is(js, "/api/dn-utc", "w", "dnPRESENT"),
             "NOT REACHED: no /api/dn-utc record, so Date.UTC over the clock's year did not return");
    fold_row(&ut_tt, &ut_why, param_env_arm_is(js, "/api/dn-utc", "w", "dnFUTURE") &&
                              param_env_arm_is(js, "/api/dn-utc", "w", "dnPRESENT"),
             "only one arm of the gate on Date.UTC's time value ran, so its ToNumber collapsed the clock's year");
    const Probe rows[] = {
        { "dn-plus-both", pl_tt, "/api/dn-plus", SESS_EXPLORE, pl_why },
        { "dn-number-both", nm_tt, "/api/dn-number", SESS_EXPLORE, nm_why },
        { "dn-settime-both", st_tt, "/api/dn-settime", SESS_EXPLORE, st_why },
        { "dn-utc-both", ut_tt, "/api/dn-utc", SESS_EXPLORE, ut_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_datenum);
