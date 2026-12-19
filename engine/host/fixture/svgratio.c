#include "test_forced_rows.h"

/* The rows of the `svgratio` document (fixture/svgratio.h): css-sizing-3 §5.1's first replaced arm, as a
   block-level child's and an inline child's contribution and as a used width. */
static void probes_svgratio(const char *js, Probe *tab, int *n) {
    const char *sr_why = NULL; int sr_tt = 1;
    fold_row(&sr_tt, &sr_why, !!strstr(js, "\"/api/svgratio\""),
             "NOT REACHED: no /api/svgratio record, so the document aborted before its fetch");
    fold_row(&sr_tt, &sr_why, param_value_is(js, "/api/svgratio", "b1", "40") &&
                              param_value_is(js, "/api/svgratio", "b2", "60") &&
                              param_value_is(js, "/api/svgratio", "b3", "60") &&
                              param_value_is(js, "/api/svgratio", "b4", "40"),
             "css-sizing-3 §5.1: an inline-block around a block-level 2:1 svg is not the svg's max-content size: "
             "its <length> min-width (40px), its min-height through the ratio (60px), or the larger of the two "
             "(60px and 40px)");
    fold_row(&sr_tt, &sr_why, param_value_is(js, "/api/svgratio", "i", "60"),
             "css-sizing-3 §5.1: an inline-block around an inline 2:1 svg is not the svg's 60px max-content size");
    fold_row(&sr_tt, &sr_why, param_value_is(js, "/api/svgratio", "g", "0") &&
                              param_value_is(js, "/api/svgratio", "z", "0"),
             "css-sizing-3 §5.1: a float around a 2:1 svg with no min size is not the initial containing block's "
             "width, or a min-content box around one is not its zero min-content size");
    const Probe rows[] = {
        { "replaced-ratio-only-size", sr_tt, "/api/svgratio", SESS_EXPLORE, sr_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_svgratio);
