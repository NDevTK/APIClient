#include "test_forced_rows.h"

/* The row of the `seqenumrec` document (fixture/seqenumrec.h): §3.2.21's sequence<KeyUsage> over a reply member
   builds the list importKey normalizes, with Chrome's answer on the observed run's record (the reply's own
   worlds fork the list's length and elements, so other records carry other usages). */
static void probes_seqenumrec(const char *js, Probe *tab, int *n) {
    const char *q_why = NULL; int q_tt = 1;
    fold_row(&q_tt, &q_why, !!strstr(js, "\"/api/seqenum-set"),
             "NOT REACHED: there is no /api/seqenum-set record, so importKey over an unknown keyUsages aborted");
    fold_row(&q_tt, &q_why,
             emitted_record_graded_has(js, "/api/seqenum-set", "derived", "\"validValues\":[\"sign.verify\"]"),
             "the observed run's key did not answer Chrome's usages, sign.verify");
    const Probe rows[] = {
        { "seqenumrec", q_tt, "/api/seqenum-set", SESS_EXPLORE, q_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_seqenumrec);
