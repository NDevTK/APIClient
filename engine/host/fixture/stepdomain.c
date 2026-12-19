#include "test_forced_rows.h"

/* The row of the `stepdomain` document (fixture/stepdomain.h): each control steps the unknown by its own
   allowed value step, so the second comparison is not decided by the first's answer. */
static void probes_stepdomain(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;
    fold_row(&tt, &why, emitted_record_graded_has(js, "/api/stepdq", "derived", "\"name\":\"v\""),
             "NOT REACHED: no derived /api/stepdq record, so the document aborted first (a stepUp() derivation's "
             "identity that omits the control's step domain names two results alike)");
    fold_row(&tt, &why, emitted_record_graded_has(js, "/api/stepdq", "derived", "\"validValues\":[\"St\"]"),
             "the observed run did not answer `St`: step 2 takes `1` to `2` and step 3 takes it to `3`");
    const Probe rows[] = {
        { "stepdomain", tt, "/api/stepdq", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_stepdomain);
