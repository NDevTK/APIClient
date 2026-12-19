#include "test_forced_rows.h"

/* The rows of the `indivtransform` document (fixture/indivtransform.h): css-transforms-2 §5's translate, rotate
   and scale properties, in §6's order. */
static void probes_indivtransform(const char *js, Probe *tab, int *n) {
    const char *it_why = NULL; int it_tt = 1;
#define IT_IS(k, v) param_value_is(js, "/api/indivtransform", k, v)
    fold_row(&it_tt, &it_why, !!strstr(js, "\"/api/indivtransform\""),
             "NOT REACHED: no /api/indivtransform record, so the document aborted before its fetch");
    fold_row(&it_tt, &it_why, IT_IS("t", "10") && IT_IS("tt", "20") && IT_IS("r", "110") && IT_IS("rt", "90") &&
                              IT_IS("rw", "20") && IT_IS("s", "195") && IT_IS("sw", "20"),
             "css-transforms-2 §5: translate, rotate or scale alone does not map the box as its function would");
    fold_row(&it_tt, &it_why, IT_IS("o", "315") && IT_IS("ot", "5") && IT_IS("ow", "10"),
             "css-transforms-2 §6: translate, then rotate, then transform, inside the origin bracket, is not the "
             "order the matrix composes");
    fold_row(&it_tt, &it_why, IT_IS("ct", "10px_20px") && IT_IS("cr", "90deg") && IT_IS("cs", "2"),
             "css-transforms-2 §5: a computed translate, rotate or scale does not read back in its own grammar");
#undef IT_IS
    const Probe rows[] = {
        { "individual-transforms", it_tt, "/api/indivtransform", SESS_EXPLORE, it_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_indivtransform);
