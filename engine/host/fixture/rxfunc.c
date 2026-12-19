#include "test_forced_rows.h"

/* The rows of the `rxfunc` document (fixture/rxfunc.h): the program's literal matches, and its compile rested inside
   ECMAScript §20.2.1.1.1 CreateDynamicFunction's parse. The document runs no RegExp constructor or compile, so every rest it counts is the literal's. */
static void probes_rxfunc(const char *js, Probe *tab, int *n) {
    const char *rests = strstr(js, "\"twRegexpCompileRests\":");
    long nrests = rests ? strtol(rests + strlen("\"twRegexpCompileRests\":"), NULL, 10) : -1;
    const char *m_why = NULL; int m_tt = 1;
    fold_row(&m_tt, &m_why, !!strstr(js, "\"/api/rxf\""),
             "NOT REACHED: there is no /api/rxf record, so the program never answered");
    fold_row(&m_tt, &m_why, param_value_is(js, "/api/rxf", "m", "true"),
             "the program compiled from the literal does not match what its pattern states");
    const char *r_why = NULL; int r_tt = 1;
    fold_row(&r_tt, &r_why, rests != NULL,
             "the result document carries no `twRegexpCompileRests` row from solver/metrics/cold.def");
    fold_row(&r_tt, &r_why, nrests >= 1,
             "the parse took no rest inside its literal, so it ran without a slot to hand the thread back through");
    const Probe rows[] = {
        { "rxf-match", m_tt, "/api/rxf", SESS_EXPLORE, m_why },
        { "rxf-rests", r_tt, "/api/rxf", SESS_EXPLORE, r_why, .gate = "rxf-match" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_rxfunc);
