#include "test_forced_rows.h"

/* The rows of the `rxhandler` document (fixture/rxhandler.h): the onload handler's literal program matches, and
   its compile rested inside §8.1.8.1 step 3.9's parse. The document runs no RegExp constructor or compile, so
   every rest it counts is the literal's. */
static void probes_rxhandler(const char *js, Probe *tab, int *n) {
    const char *rests = strstr(js, "\"twRegexpCompileRests\":");
    long nrests = rests ? strtol(rests + strlen("\"twRegexpCompileRests\":"), NULL, 10) : -1;
    const char *m_why = NULL; int m_tt = 1;
    fold_row(&m_tt, &m_why, !!strstr(js, "\"/api/rxh\""),
             "NOT REACHED: there is no /api/rxh record, so the onload handler never ran to its fetch");
    fold_row(&m_tt, &m_why, param_value_is(js, "/api/rxh", "m", "true"),
             "the program compiled from the onload handler's literal does not match what its pattern states");
    const char *r_why = NULL; int r_tt = 1;
    fold_row(&r_tt, &r_why, rests != NULL,
             "the result document carries no `twRegexpCompileRests` row from solver/metrics/cold.def");
    fold_row(&r_tt, &r_why, nrests >= 1,
             "the onload handler's parse took no rest inside its literal, so it ran without a slot to hand the "
             "thread back through");
    const Probe rows[] = {
        { "rxh-match", m_tt, "/api/rxh", SESS_EXPLORE, m_why },
        { "rxh-rests", r_tt, "/api/rxh", SESS_EXPLORE, r_why, .gate = "rxh-match" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_rxhandler);
