#include "test_forced_rows.h"

/* The rows of the `typefacet` document (fixture/typefacet.h). Every arm's value, not one of them: a fork over
   an unknown typeof would put a second, symbolic value beside the literal. */
static void probes_typefacet(const char *js, Probe *tab, int *n) {
    const char *ty_why = NULL; int ty_tt = 1;
    fold_row(&ty_tt, &ty_why, !!strstr(js, "\"/api/tyfacet\""),
             "NOT REACHED: there is no /api/tyfacet record at all — the script threw before its fetch");
    fold_value_only(&ty_tt, &ty_why, js, "/api/tyfacet", "t", "boolean",
                    "ECMAScript §13.5.7: `typeof !!__DEV__` is not \"boolean\" on every arm — the Logical NOT result "
                    "carries no Boolean type, so typeof answered an unknown");
    fold_value_only(&ty_tt, &ty_why, js, "/api/tyfacet", "b", "1",
                    "ECMAScript §7.2.14: a flow found the Boolean `!!__DEV__` to be neither true nor false");
    fold_value_only(&ty_tt, &ty_why, js, "/api/tyfacet", "n", "number",
                    "ECMAScript §13.5.4.1: `typeof +x` over an unknown is not \"number\" on every arm");
    fold_value_only(&ty_tt, &ty_why, js, "/api/tyfacet", "str", "string",
                    "ECMAScript §13.15.3: `typeof (\"a\" + x)` over an unknown is not \"string\" on every arm");
    fold_value_only(&ty_tt, &ty_why, js, "/api/tyfacet", "fu", "0",
             "ECMAScript §13.5.3.1: the fused `typeof s === \"undefined\"` or `=== \"function\"` over the Boolean "
                    "`!!__DEV__` is not false on every arm");
    const Probe rows[] = {
        { "typeof-fixed-by-type", ty_tt, "/api/tyfacet", SESS_EXPLORE, ty_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_typefacet);
