#include "test_forced_rows.h"

/* The rows of the `jsonrest` document (fixture/jsonrest.h): a JSON reply several quanta long reads back whole
   through json() over its bytes, the XHR json response, and json() over a streamed body. */
static void probes_jsonrest(const char *js, Probe *tab, int *n) {
    const char *jr_why = NULL; int jr_tt = 1;
    fold_row(&jr_tt, &jr_why, !!strstr(js, "\"/api/jsonrest\""),
             "NOT REACHED: no /api/jsonrest record, so the three parses of the long JSON reply did not all settle");
    fold_row(&jr_tt, &jr_why, param_value_is(js, "/api/jsonrest", "f", "10001") &&
                              param_value_is(js, "/api/jsonrest", "x", "10001") &&
                              param_value_is(js, "/api/jsonrest", "s", "10001") &&
                              param_value_is(js, "/api/jsonrest", "k", "2234-2234-2234"),
             "the long JSON reply does not read back as 10001 records with record 1234's `i` 2234, through json(), "
             "the XHR json response and json() over a streamed body");
    const Probe rows[] = {
        { "json-parse-rest", jr_tt, "/api/jsonrest", SESS_EXPLORE, jr_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_jsonrest);
