#include "test_forced_rows.h"

/* The rows of the `perspective` document (fixture/perspective.h): css-transforms-2 §8's perspective and §9's
   perspective-origin, through §4.1.1's perspective matrix. */
static void probes_perspective(const char *js, Probe *tab, int *n) {
    const char *pe_why = NULL; int pe_tt = 1;
#define PE_IS(k, v) param_value_is(js, "/api/perspective", k, v)
    fold_row(&pe_tt, &pe_why, !!strstr(js, "\"/api/perspective\""),
             "NOT REACHED: no /api/perspective record, so the document aborted before its fetch");
    fold_row(&pe_tt, &pe_why, PE_IS("c", "0") && PE_IS("cw", "200") && PE_IS("ct", "0"),
             "css-transforms-2 §4.1.1: the parent's perspective matrix does not scale a translateZ child by "
             "d/(d - Z) about the perspective origin");
    fold_row(&pe_tt, &pe_why, PE_IS("d", "150") && PE_IS("dw", "200") && PE_IS("dt", "-150"),
             "css-transforms-2 §9: a four-value perspective-origin is not offset from the reference box's right "
             "and bottom edges");
    fold_row(&pe_tt, &pe_why, PE_IS("k", "5") && PE_IS("kt", "305"),
             "css-transforms-2 §8: a box with `perspective` is not the containing block of its positioned child");
    fold_row(&pe_tt, &pe_why, PE_IS("pp", "100px") && PE_IS("wp", "0px") && PE_IS("cp", "none") &&
                              PE_IS("po", "100px_100px") && PE_IS("qo", "150px_150px"),
             "css-transforms-2 §8 and §9: a computed perspective or a resolved perspective-origin does not read "
             "back");
#undef PE_IS
    const Probe rows[] = {
        { "perspective", pe_tt, "/api/perspective", SESS_EXPLORE, pe_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_perspective);
