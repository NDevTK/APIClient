#include "test_forced_rows.h"

/* The questions `gridnest8` leaves to a body are under this where an answer that read nothing a context decides is
   every context's, and over it where each context holds its own. What is left grows with the contexts
   (layout_job.h's residual on the context key). */
#define GN8_BODIES 68000

/* The rows of the nested grid documents (fixture/gridnest.h), one per document. */
static void probes_gridnest(const char *js, Probe *tab, int *n) {
    static const TfNestWant N2[] = {
        { "/api/gridnest2", "w", "10",
          "CSS 2.2 §10.3.9: the outer inline-block is not its inner grid's 10px" },
        { "/api/gridnest2", "l", "0",
          "css-grid-1 §11: the innermost square does not start at the left edge" },
        { "/api/gridnest2", "sw", "200",
          "css-grid-1 §11.8: the outer grid's scrolling area is not 200px wide" }
    };
    static const TfNestWant N4[] = {
        { "/api/gridnest4", "w", "10",
          "CSS 2.2 §10.3.9: the outer inline-block is not its inner grid's 10px" },
        { "/api/gridnest4", "l", "0",
          "css-grid-1 §11: the innermost square does not start at the left edge" },
        { "/api/gridnest4", "sw", "200",
          "css-grid-1 §11.8: the outer grid's scrolling area is not 200px wide" }
    };
    static const TfNestWant N8[] = {
        { "/api/gridnest8", "w", "10",
          "CSS 2.2 §10.3.9: the outer inline-block is not its inner grid's 10px" },
        { "/api/gridnest8", "l", "0",
          "css-grid-1 §11: the innermost square does not start at the left edge" },
        { "/api/gridnest8", "sw", "200",
          "css-grid-1 §11.8: the outer grid's scrolling area is not 200px wide" }
    };
    static const TfNestWant RUN[] = {
        { "/api/gridrun", "w", "200",
          "css-grid-1 §11.8: the inner grid's stretched column is not 200px" }
    };
    const char *why2 = NULL, *why4 = NULL, *why8 = NULL, *why = NULL;
    int tt2 = 1, tt4 = 1, tt8 = 1, tt = 1;

    tf_nest_fold(js, N2, COUNTOF(N2), &tt2, &why2);
    tf_nest_fold(js, N4, COUNTOF(N4), &tt4, &why4);
    tf_nest_fold(js, RUN, COUNTOF(RUN), &tt, &why);
    {
        fold_row(&tt, &why, tf_result_long(js, "_layoutRunMeasures") > 0,
                 "the layout census shows no run measured, so the row cannot see a second measurement");
        fold_row(&tt, &why, tf_result_long(js, "_layoutRunMeasuredAgain") == 0,
                 "css-sizing-3 §5.1: a run no grid row context decides was measured again in another record "
                 "of its job instead of served from the first measurement");
    }
    tf_nest_fold(js, N8, COUNTOF(N8), &tt8, &why8);
    fold_row(&tt8, &why8, tf_result_long(js, "_layoutStackedDeferred") < GN8_BODIES,
             "one job answered the questions of eight nested grids once per sizing context each was asked in, though "
             "their columns and intrinsic sizes read nothing a context decides");
    const Probe rows[] = {
        { "grid-nest-2", tt2, N2[0].addr, SESS_EXPLORE, why2 },
        { "grid-nest-4", tt4, N4[0].addr, SESS_EXPLORE, why4 },
        { "grid-nest-8", tt8, N8[0].addr, SESS_EXPLORE, why8 },
        { "grid-run-once", tt, RUN[0].addr, SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_gridnest);
