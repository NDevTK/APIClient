#include "test_forced_rows.h"

/* The rows of the `tasetunk` document (fixture/tasetunk.h): an unknown stored into a buffer by set, by with and by
   a DataView setter reads back as the unknown, so the branch over it reaches both arms; a DataView getter's
   unknown byte order reads both. */
static void probes_tasetunk(const char *js, Probe *tab, int *n) {
    static const char *const urls[] = { "/api/tu-set", "/api/tu-with", "/api/tu-dv" };
    const char *why = NULL;
    int tt = 1;

    for (size_t k = 0; k < COUNTOF(urls); k++)
        fold_row(&tt, &why, param_value_is(js, urls[k], "v", "big") && param_value_is(js, urls[k], "v", "small"),
                 "an unknown stored into a typed array from C did not read back as the unknown: the branch over the "
                 "element did not reach both arms");
    const char *le_why = NULL;
    int le_tt = 1;

    fold_row(&le_tt, &le_why, param_value_is(js, "/api/tu-dvle", "v", "258") &&
                              param_value_is(js, "/api/tu-dvle", "v", "513"),
             "a DataView getter whose isLittleEndian is unknown did not read both byte orders: its ToBoolean did "
             "not fork");
    const Probe rows[] = {
        { "tu-store", tt, "/api/tu-set", SESS_EXPLORE, why },
        { "tu-dvle", le_tt, "/api/tu-dvle", SESS_EXPLORE, le_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_tasetunk);
