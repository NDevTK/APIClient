#include "test_forced_rows.h"

/* The rows of the `cyclicreplaced` document (fixture/cyclicreplaced.h): a replaced box's cyclic `width`. */
static void probes_cyclicreplaced(const char *js, Probe *tab, int *n) {
    const char *cr_why = NULL; int cr_tt = 1;
    fold_row(&cr_tt, &cr_why, !!strstr(js, "\"/api/crwidth\""),
             "NOT REACHED: no /api/crwidth record, so the intrinsic size of an inline-block holding a replaced "
             "box with a cyclic `width` did not return");
    fold_row(&cr_tt, &cr_why, param_value_is(js, "/api/crwidth", "a", "50") &&
                              param_value_is(js, "/api/crwidth", "ac", "25") &&
                              param_value_is(js, "/api/crwidth", "b", "200") &&
                              param_value_is(js, "/api/crwidth", "bc", "100"),
             "css-sizing-3 §5.2.1's two contributions of a replaced box with a cyclic `width` did not give "
             "a=50 ac=25 b=200 bc=100: the max-content one takes `width` as `auto` (the natural 200) and the "
             "min-content one resolves the percentage against zero");
    const Probe rows[] = {
        { "cyclic-replaced-width", cr_tt, "/api/crwidth", SESS_EXPLORE, cr_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_cyclicreplaced);
