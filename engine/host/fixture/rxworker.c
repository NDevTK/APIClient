#include "test_forced_rows.h"

/* The rows of the `rxworker` document (fixture/rxworker.h): the classic worker's literal program matches, and its
   compile rested on the worker agent's turn. The document runs no RegExp constructor or compile, so every rest
   it counts is the literal's. */
static void probes_rxworker(const char *js, Probe *tab, int *n) {
    const char *rests = strstr(js, "\"twRegexpCompileRests\":");
    long nrests = rests ? strtol(rests + strlen("\"twRegexpCompileRests\":"), NULL, 10) : -1;
    const char *m_why = NULL; int m_tt = 1;
    fold_row(&m_tt, &m_why, !!strstr(js, "\"/api/rxw\""),
             "NOT REACHED: there is no /api/rxw record, so the worker's message never arrived");
    fold_row(&m_tt, &m_why, param_value_is(js, "/api/rxw", "m", "true"),
             "the worker's program compiled from its script does not post the matcher's true answer");
    const char *r_why = NULL; int r_tt = 1;
    fold_row(&r_tt, &r_why, rests != NULL,
             "the result document carries no `twRegexpCompileRests` row from solver/metrics/cold.def");
    fold_row(&r_tt, &r_why, nrests >= 1,
             "the classic worker script's parse took no rest inside its literal");
    const Probe rows[] = {
        { "rxw-match", m_tt, "/api/rxw", SESS_EXPLORE, m_why },
        { "rxw-rests", r_tt, "/api/rxw", SESS_EXPLORE, r_why, .gate = "rxw-match" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_rxworker);
