#include "test_forced_rows.h"

/* The rows of the `rxprobe` document (fixture/rxprobe.h): the IDL getter answered null for a body that does not
   parse, and §8.1.8.1 step 3.7's parse rested inside the literal before it failed. No other parse in the
   document holds a literal, so every rest it counts is the probe's. */
static void probes_rxprobe(const char *js, Probe *tab, int *n) {
    const char *rests = strstr(js, "\"twRegexpCompileRests\":");
    long nrests = rests ? strtol(rests + strlen("\"twRegexpCompileRests\":"), NULL, 10) : -1;
    const char *m_why = NULL; int m_tt = 1;
    fold_row(&m_tt, &m_why, !!strstr(js, "\"/api/rxp\""),
             "NOT REACHED: there is no /api/rxp record, so the script never ran to its fetch");
    fold_row(&m_tt, &m_why, param_value_is(js, "/api/rxp", "n", "true"),
             "the onclick getter did not answer null for a body step 3.7 must refuse");
    const char *r_why = NULL; int r_tt = 1;
    fold_row(&r_tt, &r_why, rests != NULL,
             "the result document carries no `twRegexpCompileRests` row from solver/metrics/cold.def");
    fold_row(&r_tt, &r_why, nrests >= 1,
             "step 3.7's parse took no rest inside the literal, so it ran without a slot to hand the thread "
             "back through");
    const Probe rows[] = {
        { "rxp-null", m_tt, "/api/rxp", SESS_EXPLORE, m_why },
        { "rxp-rests", r_tt, "/api/rxp", SESS_EXPLORE, r_why, .gate = "rxp-null" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_rxprobe);
