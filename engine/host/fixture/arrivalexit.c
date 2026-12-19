#include "test_forced_rows.h"

/* The row of the `arrivalexit` document (fixture/arrivalexit.h): the observed run reaches the fetch's reaction,
   so no race a frame asked of the aborted XHR's arrival decided the race the frame asks of the fetch's. */
static void probes_arrivalexit(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;
    fold_row(&tt, &why, emitted_record_graded_has(js, "/api/axend", "derived", "\"axDone\""),
             "NOT REACHED: no derived /api/axend record, so the document aborted first (a deadline's race named "
             "its arrival by a count the XHR's abort does not move, so the frame's race after the abort was "
             "decided by its answer about the XHR)");
    const Probe rows[] = {
        { "arrivalexit", tt, "/api/axend", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_arrivalexit);
