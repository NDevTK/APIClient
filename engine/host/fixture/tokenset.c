#include "test_forced_rows.h"

/* The row of the `tokenset` document (fixture/tokenset.h): on the observed run each classList answers from its
   own set, so the second contains() is not decided by the first's answer. */
static void probes_tokenset(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;
    fold_row(&tt, &why, emitted_record_graded_has(js, "/api/tsetq", "derived", "\"name\":\"v\""),
             "NOT REACHED: no derived /api/tsetq record, so the document aborted first (a contains() "
             "derivation's identity over one token that omits this's token set names two answers alike)");
    fold_row(&tt, &why,
             emitted_record_graded_has(js, "/api/tsetq", "derived", "\"validValues\":[\"Ab\"]"),
             "the observed run did not answer `Ab`: the set {1} holds Date.now()'s first digit and {z} does not");
    const Probe rows[] = {
        { "tokenset", tt, "/api/tsetq", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_tokenset);
