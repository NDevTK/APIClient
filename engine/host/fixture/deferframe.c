#include "test_forced_rows.h"

/* The rows of the `deferframe` document (fixture/deferframe.h): the module's bytes are in flight while frames are
   ahead of the clock. Which comes first is the moment of each (HTML §8.1.7.3 Processing model), and the
   arrival's example is the answer's due point, so the run carrying the examples is one order and every other
   order is an assumption, explored on a priced arm. */
static void probes_deferframe(const char *js, Probe *tab, int *n) {
    static const char *const counts[] = { "dfF0", "dfF1", "dfF2", "dfF3" };
    const char *o_why = NULL, *f_why = NULL;
    int o_tt = 1, f_tt = 1, observed = 0, other = 0;

    fold_row(&o_tt, &o_why, param_undriven_count(js, "/api/dfran", "w", NULL) > 0,
             "NOT REACHED: /api/dfran has no record, so the root module never ran");
    for (size_t i = 0; i < COUNTOF(counts); i++) {
        int derived = emitted_record_graded_has(js, "/api/dfran", "derived", counts[i]);

        observed += derived;
        other += !derived && emitted_record_graded_has(js, "/api/dfran", "forced", counts[i]);
    }
    fold_row(&o_tt, &o_why, observed == 1,
             "the derived /api/dfran records do not carry exactly one frame count: the observed world is split "
             "across unpriced orders of the frames and the arrival, or never delivered the module");
    fold_row(&f_tt, &f_why, other > 0,
             "no forced /api/dfran record carries a frame count the observed world does not: the other order of "
             "a frame and the arrival was not explored as an assumption beside the observed one");
    const Probe rows[] = {
        { "df-observed-one-order", o_tt, "/chunk/df-main.js", SESS_EXPLORE, o_why },
        { "df-other-order-priced", f_tt, "/chunk/df-main.js", SESS_EXPLORE, f_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_deferframe);
