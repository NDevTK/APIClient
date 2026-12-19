#include "test_forced_rows.h"

/* The rows of the `actstimer` document (fixture/actstimer.h): the interval's third task ran, and each act another
   party performs reached its listener's request while the interval was still active. An act offered only once a
   flow has nothing left to run is never offered on this page, because its interval is re-armed by every task. */

static void probes_actstimer(const char *js, Probe *tab, int *n) {
    static const char open_act[] = "\"kind\":\"open\",\"target\":\"address\"";
    const char *tk_why = NULL, *sc_why = NULL, *cl_why = NULL, *op_why = NULL, *ck_why = NULL, *ms_why = NULL;
    int tk_tt = 1, sc_tt = 1, cl_tt = 1, op_tt = 1, ck_tt = 1, ms_tt = 1;

    fold_row(&tk_tt, &tk_why, param_value_is(js, "/api/at/tick", "n", "3"),
             "NOT REACHED: no /api/at/tick?n=3 record, so the interval did not run its third task");
    fold_row(&sc_tt, &sc_why, !!strstr(js, "\"/api/at/scrolled\""),
             "no /api/at/scrolled record: no world scrolled the observed box into view while the interval was "
             "active, so the scroll act waited for a clock that never stops");
    fold_row(&cl_tt, &cl_why, !!strstr(js, "\"/api/at/closed\""),
             "no /api/at/closed record: no modelled close request closed the modal dialog while the interval was "
             "active, so the close request waited for a clock that never stops");
    fold_row(&op_tt, &op_why, sq_witness_has(js, "/api/at/again", open_act, NULL),
             "no witness of an /api/at/again record states the attacker opening the address again, so the second "
             "load that reads the stored `?at=` value was never offered while the interval was active");
    fold_row(&ck_tt, &ck_why, !!strstr(js, "\"/api/at/click\""),
             "no /api/at/click record: the button's click listener was never driven while the interval was active");
    fold_row(&ms_tt, &ms_why, !!strstr(js, "\"/api/at/message\""),
             "no /api/at/message record: the Window message listener was never driven with an attacker's post "
             "while the interval was active");
    const Probe rows[] = {
        { "acts-timer-tick", tk_tt, "atTicks", SESS_EXPLORE, tk_why },
        { "acts-timer-scroll", sc_tt, "function atSeen", SESS_EXPLORE, sc_why },
        { "acts-timer-close", cl_tt, "function atOnClose", SESS_EXPLORE, cl_why },
        { "acts-timer-open", op_tt, "'atRef'", SESS_EXPLORE, op_why },
        { "acts-timer-click", ck_tt, "function atOnClick", SESS_EXPLORE, ck_why },
        { "acts-timer-message", ms_tt, "function atOnMessage", SESS_EXPLORE, ms_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_actstimer);
