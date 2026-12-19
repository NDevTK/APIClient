#include "test_forced_rows.h"

/* The rows of the `rxeval` document (fixture/rxeval.h): the program's literal matches, and its compile rested inside
   ECMAScript §19.2.1.1 PerformEval's parse. The document runs no RegExp constructor or compile, so every rest it counts is the literal's. */
static void probes_rxeval(const char *js, Probe *tab, int *n) {
    const char *rests = strstr(js, "\"twRegexpCompileRests\":");
    long nrests = rests ? strtol(rests + strlen("\"twRegexpCompileRests\":"), NULL, 10) : -1;
    const char *m_why = NULL; int m_tt = 1;
    fold_row(&m_tt, &m_why, !!strstr(js, "\"/api/rxe\""),
             "NOT REACHED: there is no /api/rxe record, so the program never answered");
    fold_row(&m_tt, &m_why, param_value_is(js, "/api/rxe", "m", "true"),
             "the program compiled from the literal does not match what its pattern states");
    const char *r_why = NULL; int r_tt = 1;
    fold_row(&r_tt, &r_why, rests != NULL,
             "the result document carries no `twRegexpCompileRests` row from solver/metrics/cold.def");
    fold_row(&r_tt, &r_why, nrests >= 1,
             "the parse took no rest inside its literal, so it ran without a slot to hand the thread back through");
    const Probe rows[] = {
        { "rxe-match", m_tt, "/api/rxe", SESS_EXPLORE, m_why },
        { "rxe-rests", r_tt, "/api/rxe", SESS_EXPLORE, r_why, .gate = "rxe-match" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_rxeval);
