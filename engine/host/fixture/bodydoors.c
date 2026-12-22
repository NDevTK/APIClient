#include "test_forced_rows.h"

/* The rows of the `bodydoors` document (fixture/bodydoors.h): each door's record states the bytes and type it
   sent, or a urlencoded body's fields. */
static void probes_bodydoors(const char *js, Probe *tab, int *n) {
    static const char *const FETCH[] = { "\"bodyMime\":\"text/plain;charset=UTF-8\"", "\"bodyBase64\":\"az12\"", NULL },
        *const MULTI[] = { "\"bodyMime\":\"multipart/form-data; boundary=", NULL },
        *const TEXT[] = { "\"bodyMime\":\"text/plain\"", "\"bodyBase64\":\"az12DQo=\"", NULL };
    const char *why = NULL; int tt = 1;

    fold_row(&tt, &why, rr_has(js, "/api/bd/fetch", FETCH), "a fetch's body is not in its record");
    fold_row(&tt, &why, param_value_is(js, "https://x.test/api/bd/xhr", "k", "v"), "an XMLHttpRequest's body is not in its record");
    fold_row(&tt, &why, rr_has(js, "/api/bd/beacon", FETCH), "a beacon's body is not in its record");
    fold_row(&tt, &why, param_value_is(js, "https://x.test/api/bd/form-url", "k", "v"), "a urlencoded form's body is not in its record");
    fold_row(&tt, &why, rr_has(js, "https://x.test/api/bd/form-multi", MULTI), "a multipart form's body is not in its record");
    fold_row(&tt, &why, rr_has(js, "https://x.test/api/bd/form-text", TEXT), "a text/plain form's body is not in its record");
    const Probe rows[] = { { "bodydoors", tt, "/api/bd/", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_bodydoors);
