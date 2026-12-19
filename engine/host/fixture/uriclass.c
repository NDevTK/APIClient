#include "test_forced_rows.h"

/* The rows of the `uriclass` document (fixture/uriclass.h): an encoded unknown holds only the units Encode
   produces, so a RegExp over a unit outside them is decided, and one over a unit inside them forks. */
static void probes_uriclass(const char *js, Probe *tab, int *n) {
    const char *h_why = NULL, *p_why = NULL, *u_why = NULL;
    int h_tt = 1, p_tt = 1, u_tt = 1;

    fold_row(&h_tt, &h_why, !!strstr(js, "\"/api/uc-hash-no\""),
             "there is no /api/uc-hash-no record: `/#/.test` over encodeURIComponent's result was not false");
    fold_row(&h_tt, &h_why, !strstr(js, "/api/uc-hash-yes"),
             "/api/uc-hash-yes is in the document: encodeURIComponent's result was taken to hold a `#`, which "
             "Encode never leaves unescaped and never writes in an escape");
    fold_row(&p_tt, &p_why, !!strstr(js, "\"/api/uc-pct-yes\"") && !!strstr(js, "\"/api/uc-pct-no\""),
             "`/%/.test` over encodeURIComponent's result did not run both arms: an escape may or may not occur");
    fold_row(&u_tt, &u_why, !!strstr(js, "\"/api/uc-uri-yes\"") && !!strstr(js, "\"/api/uc-uri-no\""),
             "`/#/.test` over encodeURI's result did not run both arms: `#` is in its extra unescaped set");
    const Probe rows[] = {
        { "uc-component-hash-one-arm", h_tt, "/api/uc-hash-no", SESS_EXPLORE, h_why },
        { "uc-component-pct-both-arms", p_tt, "/api/uc-pct-yes", SESS_EXPLORE, p_why },
        { "uc-uri-hash-both-arms", u_tt, "/api/uc-uri-yes", SESS_EXPLORE, u_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_uriclass);
