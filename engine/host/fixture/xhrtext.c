#include "test_forced_rows.h"

/* The rows of the `xhrtext` document: an XMLHttpRequest's text reply is a String in every world, so its typeof
   decides, and it is still unknown input, so a parse over it keeps both completions. */
static void probes_xhrtext(const char *js, Probe *tab, int *n) {
    const char *ty_why = NULL, *keep_why = NULL;
    int ty_tt = 1, keep_tt = 1;

    fold_row(&ty_tt, &ty_why,
             emitted_record_has(js, "/api/xt-b1", "\"door\":\"fetch\"") &&
                 emitted_record_has(js, "/api/xt-b2", "\"door\":\"fetch\"") &&
                 emitted_record_has(js, "/api/xt-b4", "\"door\":\"fetch\""),
             "NOT REACHED: no /api/xt-b1, xt-b2 or xt-b4 record, so no load handler read the text reply");
    fold_row(&ty_tt, &ty_why,
             !strstr(js, "\"/api/xt-a1\"") && !strstr(js, "\"/api/xt-a2\"") && !strstr(js, "\"/api/xt-a4\""),
             "a /api/xt-a1, xt-a2 or xt-a4 record exists: a text reply getter's value was taken as not a String");
    fold_row(&keep_tt, &keep_why,
             emitted_record_has(js, "/api/xt-a3", "\"door\":\"fetch\"") &&
                 emitted_record_has(js, "/api/xt-b3", "\"door\":\"fetch\""),
             "JSON.parse over the text reply did not keep both its success and its throw");
    const Probe rows[] = {
        { "xhrtext-typed", ty_tt, "xtReq", SESS_EXPLORE, ty_why },
        { "xhrtext-kept", keep_tt, "xtReq", SESS_EXPLORE, keep_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_xhrtext);
