#include "test_forced_rows.h"

/* The rows of the `rxcompile` document (fixture/rxcompile.h): both compiled programs match, and the compiles
   were charged and rested, read from the census quickjs.c's lre_compile_poll and step_regexp_compile_run raise. */
static void probes_rxcompile(const char *js, Probe *tab, int *n) {
    const char *bytes = strstr(js, "\"twRegexpCompileBytes\":"), *rests = strstr(js, "\"twRegexpCompileRests\":");
    long nbytes = bytes ? strtol(bytes + strlen("\"twRegexpCompileBytes\":"), NULL, 10) : -1;
    long nrests = rests ? strtol(rests + strlen("\"twRegexpCompileRests\":"), NULL, 10) : -1;
    const char *ct_why = NULL; int ct_tt = 1;
    fold_row(&ct_tt, &ct_why, !!strstr(js, "\"/api/rxc\""),
             "NOT REACHED: there is no /api/rxc record, so the document aborted before its fetch");
    fold_row(&ct_tt, &ct_why, param_value_is(js, "/api/rxc", "ctor", "true"),
             "the program `new RegExp` compiled across its rests does not match what its pattern states");
    const char *cm_why = NULL; int cm_tt = 1;
    fold_row(&cm_tt, &cm_why, param_value_is(js, "/api/rxc", "cmp", "true"),
             "the program RegExp.prototype.compile built across its rests does not match what its pattern states");
    const char *rs_why = NULL; int rs_tt = 1;
    fold_row(&rs_tt, &rs_why, bytes != NULL && rests != NULL,
             "the result document carries no `twRegexpCompileBytes`/`twRegexpCompileRests` row from "
             "solver/metrics/cold.def");
    fold_row(&rs_tt, &rs_why, nbytes >= 600001,
             "the two compiles were not charged the 600001 pattern bytes they parsed as host work");
    fold_row(&rs_tt, &rs_why, nrests >= 2,
             "a compile several work quanta long took no rest, so it held the thread from its first Term to its "
             "last");
    const Probe rows[] = {
        { "rxc-ctor-match", ct_tt, "/api/rxc", SESS_EXPLORE, ct_why },
        { "rxc-compile-match", cm_tt, "/api/rxc", SESS_EXPLORE, cm_why, .gate = "rxc-ctor-match" },
        { "rxc-compile-rests", rs_tt, "/api/rxc", SESS_EXPLORE, rs_why, .gate = "rxc-ctor-match" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_rxcompile);
