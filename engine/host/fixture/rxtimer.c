#include "test_forced_rows.h"

/* The rows of the `rxtimer` document (fixture/rxtimer.h): the timer string handler's literal program matches, and
   its compile rested inside §8.7 Timers' substep 9.8.7 parse. The document runs no RegExp constructor or
   compile, so every rest it counts is the literal's. */
static void probes_rxtimer(const char *js, Probe *tab, int *n) {
    const char *rests = strstr(js, "\"twRegexpCompileRests\":");
    long nrests = rests ? strtol(rests + strlen("\"twRegexpCompileRests\":"), NULL, 10) : -1;
    const char *m_why = NULL; int m_tt = 1;
    fold_row(&m_tt, &m_why, !!strstr(js, "\"/api/rxt\""),
             "NOT REACHED: there is no /api/rxt record, so the timer's string handler never ran to its fetch");
    fold_row(&m_tt, &m_why, param_value_is(js, "/api/rxt", "m", "true"),
             "the program compiled from the timer handler's literal does not match what its pattern states");
    const char *r_why = NULL; int r_tt = 1;
    fold_row(&r_tt, &r_why, rests != NULL,
             "the result document carries no `twRegexpCompileRests` row from solver/metrics/cold.def");
    fold_row(&r_tt, &r_why, nrests >= 1,
             "the timer handler's parse took no rest inside its literal, so it ran without a slot to hand the "
             "thread back through");
    const Probe rows[] = {
        { "rxt-match", m_tt, "/api/rxt", SESS_EXPLORE, m_why },
        { "rxt-rests", r_tt, "/api/rxt", SESS_EXPLORE, r_why, .gate = "rxt-match" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_rxtimer);
