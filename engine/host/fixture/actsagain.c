#include "test_forced_rows.h"

/* The rows of the `actsagain` document (fixture/actsagain.h): a person's click reaches each listener's request
   that only a later click reaches, one after a timer task changed what the listener reads and one on a
   listener the page called itself, each witnessed with the click as its act. The first-click requests are the
   armed controls. */
static void probes_actsagain(const char *js, Probe *tab, int *n) {
    static const char go[] = "\"kind\":\"click\",\"target\":\"#agBtn\"";
    static const char self[] = "\"kind\":\"click\",\"target\":\"#agSelfBtn\"";
    const char *bf_why = NULL, *af_why = NULL, *pg_why = NULL, *ps_why = NULL;
    int bf_tt = 1, af_tt = 1, pg_tt = 1, ps_tt = 1;

    fold_row(&bf_tt, &bf_why, sq_witness_has(js, "/api/ag/before", go, NULL),
             "NOT REACHED: no witness of an /api/ag/before record states a click on #agBtn, so no click on it was "
             "offered before the timer task");
    fold_row(&af_tt, &af_why, sq_witness_has(js, "/api/ag/after", go, NULL),
             "no witness of an /api/ag/after record states a click on #agBtn: a click at a task boundary after the "
             "timer task set `agLater` was never offered");
    fold_row(&pg_tt, &pg_why, !!strstr(js, "\"/api/ag/page\""),
             "NOT REACHED: no /api/ag/page record, so the page's own click() did not run its listener");
    fold_row(&ps_tt, &ps_why, sq_witness_has(js, "/api/ag/person", self, NULL),
             "no witness of an /api/ag/person record states a click on #agSelfBtn: a person's click on a listener "
             "the page had already called was never offered");
    const Probe rows[] = {
        { "acts-again-before", bf_tt, "function agClick", SESS_EXPLORE, bf_why },
        { "acts-again-after", af_tt, "function agClick", SESS_EXPLORE, af_why },
        { "acts-again-page", pg_tt, "function agSelf", SESS_EXPLORE, pg_why },
        { "acts-again-person", ps_tt, "function agSelf", SESS_EXPLORE, ps_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_actsagain);
