#include "test_forced_rows.h"

/* The rows of the `rxliteral` document (fixture/rxliteral.h): the literal's program matches, and its compile
   rested inside the script parse, read from the census quickjs.c's literal production raises. The document runs
   no RegExp constructor or compile, so every rest it counts is the literal's. */
static void probes_rxliteral(const char *js, Probe *tab, int *n) {
    const char *rests = strstr(js, "\"twRegexpCompileRests\":");
    long nrests = rests ? strtol(rests + strlen("\"twRegexpCompileRests\":"), NULL, 10) : -1;
    const char *m_why = NULL; int m_tt = 1;
    fold_row(&m_tt, &m_why, !!strstr(js, "\"/api/rxl\""),
             "NOT REACHED: there is no /api/rxl record, so the script never ran to its fetch");
    fold_row(&m_tt, &m_why, param_value_is(js, "/api/rxl", "m", "true"),
             "the program the parse compiled from the literal across its rests does not match what its pattern "
             "states");
    const char *r_why = NULL; int r_tt = 1;
    fold_row(&r_tt, &r_why, rests != NULL,
             "the result document carries no `twRegexpCompileRests` row from solver/metrics/cold.def");
    fold_row(&r_tt, &r_why, nrests >= 1,
             "the literal's compile, several work quanta long, took no rest inside the script parse");
    const Probe rows[] = {
        { "rxl-match", m_tt, "/api/rxl", SESS_EXPLORE, m_why },
        { "rxl-rests", r_tt, "/api/rxl", SESS_EXPLORE, r_why, .gate = "rxl-match" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_rxliteral);
