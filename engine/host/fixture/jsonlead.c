#include "test_forced_rows.h"

/* The rows of the `jsonlead` document (fixture/jsonlead.h): ECMAScript §25.5.2 JSON.parse over a JSON text
   derived from an attacker source. */
static void probes_jsonlead(const char *js, Probe *tab, int *n) {
    const char *jl_why = NULL; int jl_tt = 1;
    fold_row(&jl_tt, &jl_why, !!strstr(js, "\"/api/jsonlead\""),
             "NOT REACHED: no /api/jsonlead record, so the parse of a text derived from `location.href` never "
             "completed");
    fold_row(&jl_tt, &jl_why, param_value_is(js, "/api/jsonlead", "k", "u"),
             "ECMAScript §25.5.2: JSON.parse of JSON.stringify({ u: location.href }) did not give an object whose "
             "one key is `u`");
    const Probe rows[] = {
        { "json-lead-derived", jl_tt, "/api/jsonlead", SESS_EXPLORE, jl_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_jsonlead);
