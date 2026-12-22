#include "test_forced_rows.h"

/* The rows of the `timers` document. */
static void probes_timers(const char *js, Probe *tab, int *n) {
    /* §8.7 Timers + §8.1.7: the microtask ran first, then the two timers in the order they were set.
       A CONDITIONAL COLLISION, WHICH IS THE KIND A SCAN OF A PASSING RUN CANNOT SEE. No token this document
       emits contains `ABC` while the document is RIGHT — but `/api/scriptorder`'s own failing spelling IS
       `ABC` (see that row: `ABXC` is correct and `ABC` is the program pushed to the tail), so the moment the
       script-order defect appears, this row stops being able to fail. Two rows entangled so that one's red
       makes the other's green meaningless is worse than either being wrong alone, and it costs one param
       lookup to sever. */
    const char *timer_why = NULL;
 int timer_tt = 1;
    fold_row(&timer_tt, &timer_why, !!strstr(js, "\"/api/timerfire\""),
             "NOT REACHED: there is no /api/timerfire record at all, so this run did not answer the statement");
    fold_row(&timer_tt, &timer_why, param_value_is(js, "/api/timerfire", "v", "ABC"),
             "§8.1.7 the microtask and the two timers did not run in the order they were queued");
    /* §8.7's string handler was compiled and RUN as a program, and the handle the two arms hand back comes
       out of one per-global counter. Two endpoints because the two halves fail independently. */
    const char *timerstr_why = NULL;
 int timerstr_tt = 1;
    fold_row(&timerstr_tt, &timerstr_why, !!strstr(js, "\"/api/timerstr\""),
             "NOT REACHED: there is no /api/timerstr record at all, so §8.7's string handler was never "
             "compiled or never fired. That is the SCHEDULE");
    fold_row(&timerstr_tt, &timerstr_why, param_value_is(js, "/api/timerstr", "v", "strran"),
             "the timer FIRED and /api/timerstr's `v` is not `strran` — the string handler reached its fetch "
             "without having been run as a program");
    /* …AND THE TWO FACTS THAT MAKE A STRING HANDLER A TIMER RATHER THAN A SCRIPT. Separate rows from
       `timer-string-handler` because they fail independently of it and of each other: the program can run
       while being uncancellable, and it can be cancellable while ignoring its `timeout`. */
    const char *timerclr_why = NULL;
 int timerclr_tt = 1;
    fold_row(&timerclr_tt, &timerclr_why, !!strstr(js, "\"/api/timerclr\""),
             "NOT REACHED: there is no /api/timerclr record at all, so no string-handled timer fired here. "
             "That is the SCHEDULE and not the cancellation");
    fold_row(&timerclr_tt, &timerclr_why, param_value_is(js, "/api/timerclr", "v", "cleared"),
             "the surviving string-handled timer did not fire, so this run says nothing about the cleared one");
    fold_row(&timerclr_tt, &timerclr_why, param_value_count_of(js, "/api/timerclr", "v", "notcleared") == 0,
             "§8.7's clearTimeout did not remove a STRING handler's entry — the timer initialization steps "
             "returned a handle that names nothing and the program ran anyway");
    const char *timerdelay_why = NULL;
 int timerdelay_tt = 1;
    fold_row(&timerdelay_tt, &timerdelay_why, !!strstr(js, "\"/api/timerdelay\""),
             "NOT REACHED: there is no /api/timerdelay record at all. TWO claims share this row and it does "
             "not separate them: either the 100ms string-handled timer never fired, or the event loop's "
             "virtual clock never moved FORWARD in this document (core/timing/event_loop.c's "
             "event_loop_may_advance declines while the host owes a reply) — this is the only statement in "
             "this fixture with a nonzero delay. That is the SCHEDULE");
    fold_row(&timerdelay_tt, &timerdelay_why, param_value_is(js, "/api/timerdelay", "v", "ba"),
             "§8.7's `timeout` did not order two STRING handlers — the source order decided them, which is "
             "what queueing the classic script at the SET rather than at the expiry does");
    /* AND `next` IS NOT THIS STATEMENT'S ALONE. The @S URL sink's source renders as `{state}.next` in
       `securitySinks` — the same spelling `s_poc`/`s_stage` ask for a few hundred lines down — so the old
       unscoped term read 1 on every run that recorded the location sink at all, whatever the counter did.
       It survived only because the sibling NEGATIVE (`reused`) happened to be the other spelling of the same
       param; a defect that dropped the param instead of mis-numbering it would have passed both. */
    const char *timerhandle_why = NULL;
 int timerhandle_tt = 1;
    fold_row(&timerhandle_tt, &timerhandle_why, !!strstr(js, "\"/api/timerhandle\""),
             "NOT REACHED: there is no /api/timerhandle record at all, so this run did not answer the statement");
    fold_row(&timerhandle_tt, &timerhandle_why, param_value_is(js, "/api/timerhandle", "h", "next"),
             "§8.7's handle counter did not give the second timer the identifier after the first's");
    fold_row(&timerhandle_tt, &timerhandle_why, param_value_count_of(js, "/api/timerhandle", "h", "reused") == 0,
             "§8.7's handle counter gave two LIVE timers one identifier, so clearTimeout would clear the wrong one");
    /* §8.7 step 4 asked about an unknown `timeout`: the fork has a consumer, so the document survives it.
       A 0 here is an ABORT at the fork seam and not a missing endpoint — see the statement that produces it. */
    const char *unkdelay_why = NULL;
 int unkdelay_tt = 1;
    fold_row(&unkdelay_tt, &unkdelay_why, !!strstr(js, "\"/api/unkdelay\""),
             "NOT REACHED: there is no /api/unkdelay record at all — an ABORT at the fork seam and not a "
             "missing endpoint. That is the SCHEDULE; see the statement that produces it");
    fold_row(&unkdelay_tt, &unkdelay_why, param_value_is(js, "/api/unkdelay", "v", "forked"),
             "the statement RAN and /api/unkdelay's `v` is not `forked` — §8.7 step 4's unknown `timeout` "
             "handed back something that is not a number, so the fork had no consumer");
    const Probe rows[] = {
        { "timer-order", timer_tt, "/api/timerfire", SESS_EXPLORE, timer_why },
        { "timer-string-handler", timerstr_tt, "/api/timerstr", SESS_EXPLORE, timerstr_why },
        { "timer-string-clear", timerclr_tt, "/api/timerclr", SESS_EXPLORE, timerclr_why },
        { "timer-string-delay", timerdelay_tt, "/api/timerdelay", SESS_EXPLORE, timerdelay_why },
        { "timer-handle-counter", timerhandle_tt, "/api/timerhandle", SESS_EXPLORE, timerhandle_why },
        { "timer-unknown-delay-fork", unkdelay_tt, "/api/unkdelay", SESS_EXPLORE, unkdelay_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_timers);
