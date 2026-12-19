#include "test_forced_rows.h"

/* The rows of the `scrollfrac` document (fixture/scrollfrac.h), read from the spec. */
static void probes_scrollfrac(const char *js, Probe *tab, int *n) {
    const char *sf_why = NULL; int sf_tt = !!strstr(js, "\"/api/scrollfrac\"");

    fold_row(&sf_tt, &sf_why, sf_tt,
             "NOT REACHED: there is no /api/scrollfrac record at all, so the document stopped before its fetch");
    fold_row(&sf_tt, &sf_why, param_value_is(js, "/api/scrollfrac", "rh", "2001"),
             "CSSOM VIEW §6 step 4: the root's 2000.5px viewport scrolling area did not cross its `long` as 2001");
    const Probe rows[] = {
        { "scroll-root-fraction", sf_tt, "/api/scrollfrac", SESS_EXPLORE, sf_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_scrollfrac);
