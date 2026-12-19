#include "test_forced_rows.h"

/* The rows of the `scripts` document. */
static void probes_scripts(const char *js, Probe *tab, int *n) {
    /* HTML §4.12.1.1's "immediately execute the script element", inside the appendChild that connects it (see
       the statement). The match is exact: `ABXC` (deferred to after the injector) and `ABC` (taken to the
       tail) are the two wrong orders, and neither may satisfy the row. */
    const char *scriptorder_why = NULL;
 int scriptorder_tt = 1;
    fold_row(&scriptorder_tt, &scriptorder_why, !!strstr(js, "\"/api/scriptorder\""),
             "NOT REACHED: there is no /api/scriptorder record at all, so the reporting <script> never ran. "
             "That is the SCHEDULE");
    fold_value_only(&scriptorder_tt, &scriptorder_why, js, "/api/scriptorder", "seq", "AXBC",
                    "§4.12.1.1 the injected inline script did not run inside the appendChild that connected it: "
                    "/api/scriptorder's `seq` is not exactly `AXBC`. `ABXC` is it deferred to after the <script> "
                    "that injected it, `ABC` is it taken to the tail. Asked as `_only` because the sequence is a "
                    "value the document determined");
    /* HTML §3.1.7's `currentScript`, in THREE rows because these are three independent claims and one boolean
       over them would say only that one of three unrelated things is wrong.
       `current-script` is the GETTER: the running element, answered per element, with §4.12.1.1's classic arm
       having set it — `csA:inline|csC` is script A's own id and the absence of a `src` on it, reported by
       script C under C's own id. A slot that leaked between programs reads `csA:inline|csA`; a slot that leaked
       between FLOWS reads `csINJ` for the arm that did not inject.
       `current-script-restore` is STEP 4 observed from outside the bracket — the timer task and the module arm
       both have to see null, and they are one row because they are one claim about the slot being empty when
       no script element is executing.
       `current-script-inject` is the arm that INJECTED: §4.12.1.1's "immediately execute the script element"
       runs `csINJ` at the slot after the program that appended it, and the element that program reads is its
       OWN — not the one that injected it, which is what a slot written by the injecting program would give. */
    const char *cscurrent_why = NULL;
 int cscurrent_tt = 1;
    fold_row(&cscurrent_tt, &cscurrent_why, !!strstr(js, "\"/api/csend\""),
             "NOT REACHED: there is no /api/csend record at all, so script C never ran. That is the SCHEDULE");
    fold_row(&cscurrent_tt, &cscurrent_why, param_value_is(js, "/api/csend", "el", "csA:inline|csC"),
             "§4.12.1.1's classic arm did not answer `currentScript` per element: /api/csend's `el` is not "
             "`csA:inline|csC`. `csA:inline|csA` is a slot that leaked between PROGRAMS and `csINJ` is one "
             "that leaked between FLOWS — both are this clause failing, and the value it carries says which");
    /* TWO RECORDS AND A WHOLE-DOCUMENT ABSENCE, WHICH IS THREE CLAUSES AND WAS ONE BYTE. The timer task and
       the module arm are two different observers of step 4, and either one missing is a different machine —
       folded, the row said only that one of three unrelated things was wrong. */
    const char *csrestore_why = NULL;
 int csrestore_tt = 1;
    fold_row(&csrestore_tt, &csrestore_why, !!strstr(js, "\"/api/cstimer\""),
             "NOT REACHED: there is no /api/cstimer record at all, so §4.12.1.1 step 4 was never observed "
             "from a TIMER TASK. That is the SCHEDULE");
    fold_row(&csrestore_tt, &csrestore_why, !!strstr(js, "\"/api/csmod\""),
             "NOT REACHED: there is no /api/csmod record at all, so §4.12.1.1 step 4 was never observed from "
             "the MODULE arm. That is the SCHEDULE, and it is a different observer from the timer above");
    fold_row(&csrestore_tt, &csrestore_why, !strstr(js, "\"LEAK\""),
             "§4.12.1.1 step 4 did not empty the slot: one of the two observers saw an element while no "
             "script was executing. Deliberately asked of the WHOLE document — a leak seen by either "
             "observer is the finding, and an absence is the only thing that can prove this half");
    const char *csinject_why = NULL;
 int csinject_tt = 1;
    fold_row(&csinject_tt, &csinject_why, !!strstr(js, "\"/api/csinj\""),
             "NOT REACHED: there is no /api/csinj record at all, so the injected program never ran. That is "
             "the SCHEDULE");
    fold_row(&csinject_tt, &csinject_why, param_value_is(js, "/api/csinj", "el", "csINJ"),
             "§4.12.1.1's \"immediately execute the script element\" read the WRONG element: /api/csinj's "
             "`el` is not `csINJ`, so the injected program saw the element that injected it rather than its "
             "own — a slot written by the injecting program");
    /* HTML §13.2.7 "The end": step 4's "interactive" precedes step 7's deferred scripts, and an inline script
       the parser runs still sees "loading". `ev` empty is no `readystatechange` before the module. */
    const char *rsmod_why = NULL;
 int rsmod_tt = 1;
    fold_row(&rsmod_tt, &rsmod_why, !!strstr(js, "\"/api/rsmod\""),
             "NOT REACHED: there is no /api/rsmod record at all, so the module script never ran. That is the "
             "SCHEDULE");
    fold_row(&rsmod_tt, &rsmod_why, param_value_is(js, "/api/rsmod", "at", "loading"),
             "a parser-inserted inline script did not see \"loading\": /api/rsmod's `at` is not `loading`, so "
             "the readiness moved before the parse stopped");
    fold_row(&rsmod_tt, &rsmod_why, param_value_is(js, "/api/rsmod", "rs", "interactive"),
             "§13.2.7 step 4 had not run when step 7 executed the module script: /api/rsmod's `rs` is not "
             "`interactive` (`loading` is the readiness moved at DOMContentLoaded instead)");
    fold_row(&rsmod_tt, &rsmod_why, param_value_is(js, "/api/rsmod", "ev", "interactive"),
             "§3.1.5 step 4's `readystatechange` for step 3 did not reach the listener before the module ran: "
             "/api/rsmod's `ev` is not `interactive`");
    const Probe rows[] = {
        { "script-order", scriptorder_tt, "/api/scriptorder", SESS_EXPLORE, scriptorder_why },
        { "current-script", cscurrent_tt, "/api/csend", SESS_EXPLORE, cscurrent_why },
        { "current-script-restore", csrestore_tt, "/api/cstimer", SESS_EXPLORE, csrestore_why },
        { "current-script-inject", csinject_tt, "/api/csinj", SESS_EXPLORE, csinject_why },
        { "readiness-interactive", rsmod_tt, "/api/rsmod", SESS_EXPLORE, rsmod_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_scripts);
