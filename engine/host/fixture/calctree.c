#include "test_forced_rows.h"

/* The rows of the `calctree` document (fixture/calctree.h); Chrome 155.0.8059.84 and Firefox 158.0.1 give every
   value they expect. */
static void probes_calctree(const char *js, Probe *tab, int *n) {
    const char *ct_why = NULL; int ct_tt = !!strstr(js, "\"/api/calctree\"");

    fold_row(&ct_tt, &ct_why, ct_tt,
             "NOT REACHED: there is no /api/calctree record at all, so the document aborted before its fetch");
    fold_row(&ct_tt, &ct_why, param_value_is(js, "/api/calctree", "aw", "320"),
             "css-values-4 §10.11: in a 1000px parent the min()'s 320px argument does not win");
    fold_row(&ct_tt, &ct_why, param_value_is(js, "/api/calctree", "bw", "32"),
             "css-values-4 §10.11: in a 600px parent the min()'s `100% - 568px` argument does not win");
    fold_row(&ct_tt, &ct_why, param_value_is(js, "/api/calctree", "cw", "290"),
             "css-values-4 §10.10.1: `calc(50% * 2 - 10px)` does not resolve to 100% less 10px");
    fold_row(&ct_tt, &ct_why, param_value_is(js, "/api/calctree", "dw", "150"),
             "css-values-4 §10.11: in a 300px parent `min(50%, 200px)`'s percentage does not win");
    fold_row(&ct_tt, &ct_why, param_value_is(js, "/api/calctree", "ew", "200"),
             "css-values-4 §10.11: in a 600px parent `min(50%, 200px)`'s 200px does not win");
    fold_row(&ct_tt, &ct_why, param_value_is(js, "/api/calctree", "as", "ok"),
             "css-values-4 §10.13: the specified `max-width` does not serialize as `min(320px, 100% - 568px)`");
    fold_row(&ct_tt, &ct_why, param_value_is(js, "/api/calctree", "ac", "ok"),
             "css-values-4 §10.13: the computed `max-width` does not serialize as `min(320px, 100% - 568px)`");
    fold_row(&ct_tt, &ct_why, param_value_is(js, "/api/calctree", "cs", "ok"),
             "css-values-4 §10.13: the specified `width` does not serialize as `calc(100% - 10px)`");
    fold_row(&ct_tt, &ct_why, param_value_is(js, "/api/calctree", "cc", "ok"),
             "CSSOM §9: the resolved `width` of a rendered box is not its used 290px");
    fold_row(&ct_tt, &ct_why, param_value_is(js, "/api/calctree", "ds", "ok"),
             "css-values-4 §10.13: the specified `width` does not serialize as `min(50%, 200px)`");
    fold_row(&ct_tt, &ct_why, param_value_is(js, "/api/calctree", "dc", "ok"),
             "CSSOM §9: the resolved `width` of a rendered box is not its used 150px");
    fold_row(&ct_tt, &ct_why, param_value_is(js, "/api/calctree", "ct", "ok"),
             "CSSOM §6.6: `cssText` does not carry the simplified specified `width`");
    fold_row(&ct_tt, &ct_why, param_value_is(js, "/api/calctree", "sp", "28"),
             "css-values-4 §10.13: a specified `width` in the SPEC table does not serialize as both browsers do "
             "(the `bad` parameter names the first)");
    fold_row(&ct_tt, &ct_why, param_value_is(js, "/api/calctree", "ca", "ok"),
             "CSSOM §6.6: the style attribute rewritten by a CSSOM write does not carry the simplified `width`");
    const Probe rows[] = {
        { "calc-tree", ct_tt, "/api/calctree", SESS_EXPLORE, ct_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_calctree);
