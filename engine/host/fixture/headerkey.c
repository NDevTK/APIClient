#include "test_forced_rows.h"

/* The rows of the `headerkey` document (fixture/headerkey.h): a Headers fill over a record whose key is unknown
   forks the name that passes and the TypeError, for `new Headers` and for `fetch` alike, and so do the append,
   set and delete members and XMLHttpRequest's setRequestHeader(). */
static void probes_headerkey(const char *js, Probe *tab, int *n) {
    const char *b_why = NULL; int b_tt = 1;
    fold_row(&b_tt, &b_why, param_value_is(js, "/api/hk-built", "n", "1"),
             "no /api/hk-built?n=1 record: the arm where the unknown key is a header name did not build a header");
    fold_row(&b_tt, &b_why, param_value_is(js, "/api/hk-threw", "e", "TypeError"),
             "no /api/hk-threw?e=TypeError record: the arm where the unknown key is not a header name did not "
             "throw §5.1's TypeError");
    const char *f_why = NULL; int f_tt = 1;
    fold_row(&f_tt, &f_why, !!strstr(js, "\"/api/hk-sent\""),
             "no /api/hk-sent record: fetch with the record as its headers sent on no arm");
    fold_row(&f_tt, &f_why, param_value_is(js, "/api/hk-refused", "e", "TypeError"),
             "no /api/hk-refused?e=TypeError record: fetch's fill threw on no arm");
    const char *m_why = NULL; int m_tt = 1;
    fold_row(&m_tt, &m_why, param_value_is(js, "/api/hk-member", "r", "ok"),
             "no /api/hk-member?r=ok record: append, set and delete under an unknown name passed on no arm");
    fold_row(&m_tt, &m_why, param_value_is(js, "/api/hk-member", "r", "TypeError"),
             "no /api/hk-member?r=TypeError record: append under an unknown name threw §5.1's TypeError on no arm");
    const char *x_why = NULL; int x_tt = 1;
    fold_row(&x_tt, &x_why, param_value_is(js, "/api/hk-xhrset", "r", "ok"),
             "no /api/hk-xhrset?r=ok record: setRequestHeader() under an unknown name passed on no arm");
    fold_row(&x_tt, &x_why, param_value_is(js, "/api/hk-xhrset", "r", "SyntaxError"),
             "no /api/hk-xhrset?r=SyntaxError record: setRequestHeader() under an unknown name threw on no arm");
    const Probe rows[] = {
        { "hk-headers", b_tt, "/api/hk-built", SESS_EXPLORE, b_why },
        { "hk-fetch", f_tt, "/api/hk-sent", SESS_EXPLORE, f_why },
        { "hk-member", m_tt, "/api/hk-member", SESS_EXPLORE, m_why },
        { "hk-xhrset", x_tt, "/api/hk-xhrset", SESS_EXPLORE, x_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_headerkey);
