#include "test_forced_rows.h"

/* The rows of the `splitarr` document (fixture/splitarr.h): a split of an unknown String, mapped, is an Array
   whose elements the page's callback runs on, with and without an example. */
static void splitarr_rows(const char *js, const char *cb, const char *ty, const char *so, int *tt,
                          const char **why) {
    fold_row(tt, why, param_value_is(js, cb, "w", "saCB"),
             "no callback record: map's callback never ran over the split's elements on any flow");
    fold_row(tt, why, param_value_is(js, ty, "w", "saARRAY") && param_value_count_of(js, ty, "w", "saNOTARRAY") == 0,
             "Array.isArray over the mapped split answered false on some flow, or was reached on none");
    fold_row(tt, why, param_value_is(js, ty, "k", "saOBJECT") && param_value_count_of(js, ty, "k", "saNOTOBJECT") == 0,
             "typeof over the mapped split answered something other than \"object\" on some flow");
    fold_row(tt, why, (param_value_is(js, so, "w", "saREPEAT") || param_value_is(js, so, "w", "saUNIQUE")) &&
                      param_value_count_of(js, so, "w", "saTHREW") == 0,
             "`.some` over the mapped split threw on some flow, or completed on none");
}

static void probes_splitarr(const char *js, Probe *tab, int *n) {
    const char *q_why = NULL; int q_tt = 1;
    const char *g_why = NULL; int g_tt = 1;

    splitarr_rows(js, "/api/saq-cb", "/api/saq-type", "/api/saq-some", &q_tt, &q_why);
    splitarr_rows(js, "/api/sag-cb", "/api/sag-type", "/api/sag-some", &g_tt, &g_why);
    const Probe rows[] = {
        { "sa-example", q_tt, "/api/saq-some", SESS_EXPLORE, q_why },
        { "sa-noexample", g_tt, "/api/sag-some", SESS_EXPLORE, g_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_splitarr);
