#include "test_forced_rows.h"

/* The row of the `intlcfg` document (fixture/intlcfg.h): on the observed run each DateTimeFormat's parts are
   its own, so the second list's length question is not decided by the first's answer. The observed run's record
   is the one at provenance `derived`; the forced arm of `!a && b` sends ok=0 at `forced`. */
static void probes_intlcfg(const char *js, Probe *tab, int *n) {
    const char *c_why = NULL; int c_tt = 1;
    fold_row(&c_tt, &c_why, emitted_record_graded_has(js, "/api/intlcfg", "derived", "\"name\":\"ok\""),
             "NOT REACHED: no derived /api/intlcfg record, so the document aborted first (a derivation's identity "
             "over one date that omits the instance's configuration names two parts lists alike)");
    fold_row(&c_tt, &c_why,
             emitted_record_graded_has(js, "/api/intlcfg", "derived", "\"validValues\":[\"1\"]") &&
                 !emitted_record_graded_has(js, "/api/intlcfg", "derived", "\"validValues\":[\"0\"]"),
             "the observed run did not answer Chrome's one part for {day: '2-digit'} and three for {day: "
             "'numeric', year: '2-digit'}");
    const Probe rows[] = {
        { "intlcfg", c_tt, "/api/intlcfg", SESS_EXPLORE, c_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_intlcfg);
