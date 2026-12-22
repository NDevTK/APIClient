#include "test_forced_rows.h"

/* The rows of the `idbscopejson` document (fixture/idbscopejson.h): transaction() over a JSON reply's field runs
   §3.2.25's sequence arm (both stores, and the empty sequence) beside its string arm; over location.hash's string
   it runs the string arm alone. */
static void probes_idbscopejson(const char *js, Probe *tab, int *n) {
    const char *p_why = NULL; int p_tt = 1;
    fold_row(&p_tt, &p_why, param_value_is(js, "/api/idbsj-json", "got", "alpha_beta"),
             "no /api/idbsj-json?got=alpha_beta record: no arm took the reply's field as a sequence naming both "
             "stores");
    const char *e_why = NULL; int e_tt = 1;
    fold_row(&e_tt, &e_why, param_value_is(js, "/api/idbsj-json", "got", "InvalidAccessError"),
             "no /api/idbsj-json?got=InvalidAccessError record: no arm took the reply's field as an empty sequence");
    const char *s_why = NULL; int s_tt = 1;
    fold_row(&s_tt, &s_why, param_value_is(js, "/api/idbsj-json", "got", "alpha"),
             "no /api/idbsj-json?got=alpha record: no arm took the reply's field as the one name 'alpha'");
    const char *h_why = NULL; int h_tt = 1;
    fold_row(&h_tt, &h_why, param_value_is(js, "/api/idbsj-hash", "got", "alpha"),
             "no /api/idbsj-hash?got=alpha record: no arm took the hash as the one name 'alpha'");
    fold_row(&h_tt, &h_why, param_value_count_of(js, "/api/idbsj-hash", "got", "alpha_beta") == 0 &&
                            param_value_count_of(js, "/api/idbsj-hash", "got", "InvalidAccessError") == 0,
             "a /api/idbsj-hash record took the hash as a sequence: location.hash.slice(1) is a String, which "
             "§3.2.25 sends to the string arm without asking for @@iterator");
    const Probe rows[] = {
        { "idbsj-pair", p_tt, "/api/idbsj-json", SESS_EXPLORE, p_why },
        { "idbsj-empty", e_tt, "/api/idbsj-json", SESS_EXPLORE, e_why },
        { "idbsj-name", s_tt, "/api/idbsj-json", SESS_EXPLORE, s_why },
        { "idbsj-hash", h_tt, "/api/idbsj-hash", SESS_EXPLORE, h_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_idbscopejson);
