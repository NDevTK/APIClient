#include "test_forced_rows.h"

/* The row of the `splicevalue` document (fixture/splicevalue.h): each splice holds the value it was made into,
   so the second comparison is not decided by the first's answer. */
static void probes_splicevalue(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;
    fold_row(&tt, &why, emitted_record_graded_has(js, "/api/splcq", "derived", "\"name\":\"v\""),
             "NOT REACHED: no derived /api/splcq record, so the document aborted first (a setRangeText() "
             "derivation's identity that omits the relevant value names two splices alike)");
    fold_row(&tt, &why, emitted_record_graded_has(js, "/api/splcq", "derived", "\"validValues\":[\"Ab\"]"),
             "the observed run did not answer `Ab`: `1` spliced over `abc` and over `xyz` is `1bc` and `1yz`");
    const Probe rows[] = {
        { "splicevalue", tt, "/api/splcq", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_splicevalue);
