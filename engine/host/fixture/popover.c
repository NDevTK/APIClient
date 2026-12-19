#include "test_forced_rows.h"
#include "solver/engine.h"
#include "fixture/popover.h"

/* The rows of the `popover` document. */
static void probes_popover(const char *js, Probe *tab, int *n) {
    /* ─── HTML §6.12 The popover attribute → §6.10.1 Close requests → §6.10.2 Close watcher infrastructure ────
       ONE ROW PER JOIN OF ONE ROAD, LOWEST FIRST, because a single folded row would say "the popover did not
       close" for a failure at any of them and every one of those failures is a different file. See
       HTML_POPOVER for why this document has one flow and what each of its three no-fork properties is doing
       there.

       THE STEP COUNT IS READ OFF THE ENGINE AND NOT OFF THE RESULT DOCUMENT, even though result.c composes the
       same histogram into `stepUnitRuns`. The document is a STRING this function is handed, and a row that
       located a row of a nested object inside it by `strstr` would be answered by the `stepUnits` GAUGE that
       carries the identical key — two censuses, one name, opposite meanings (solver/result.c says so where it
       writes them). The accessor is unambiguous and is the producer itself. */
    EngineStepUnitRuns cw_runs;
    long cw_modelled;
    engine_step_unit_runs(&cw_runs);
    cw_modelled = cw_runs.arms[STEP_UNIT_CLOSE_REQUEST];
    /* RUNG 1 — the show ran and its step 9 `beforetoggle` reached the page. Everything below it is unreadable
       without this: a chain that never established a watcher cannot close one. */
    const char *pop_show_why = NULL;
 int pop_show = 1;
    /* THE ADDRESS AS THE EMITTER WRITES IT — the PATH, with no query on it: endpoint_json_array splits the
       query into `params`, so a needle carrying `?` matches nothing this file has ever emitted, which is the
       term-that-cannot-pass shape the record locators above were written for. */
    fold_row(&pop_show, &pop_show_why, !!strstr(js, "\"/api/popover\""),
             "NOT REACHED: there is no /api/popover record at all, so `pv.showPopover()` never reached HTML "
             "§6.12 The popover attribute's show popover step 9 (fire an event named beforetoggle, using "
             "ToggleEvent, with oldState \"closed\" and newState \"open\") — or the listener registration "
             "itself never ran. That is the SCHEDULE or the member, and says nothing about §6.10");
    fold_row(&pop_show, &pop_show_why, param_value_is(js, "/api/popover", "state", "open"),
             "the statement RAN and no record carries `state` = `open` — show popover step 9 fired something "
             "at the listener whose ToggleEvent newState is not \"open\", which is core/html/toggle_event.c's "
             "two slots or §6.12's own arguments to them rather than anything in §6.10");
    fold_row(&pop_show, &pop_show_why, param_value_is(js, "/api/popover", "old", "closed"),
             "the show fired and its ToggleEvent's `oldState` is not \"closed\" — the pair is ONE struct and "
             "§6.12 states both, so one right and one wrong is the two slots crossed");
    /* RUNG 2 — the listener's frame OWNED its arguments. §C-stack's rest-parameter rule: every other argument
       shape takes the borrowed path and cannot see this. */
    const char *pop_rest_why = NULL;
 int pop_rest = 1;
    fold_row(&pop_rest, &pop_rest_why, pop_show, pop_show_why);
    fold_row(&pop_rest, &pop_rest_why, param_value_is(js, "/api/popover", "n", "1"),
             "the `beforetoggle` listener ran and its REST ARRAY does not hold exactly the one argument DOM "
             "§2.9's inner invoke passes — a callback frame that BORROWS its argument slots (narg_alloc == 0) "
             "builds the rest array out of storage it does not own, which is the ownership bug §C-stack's "
             "fixture rule exists to reach and which no other listener in this fixture can find");
    /* RUNG 3 — the ARRIVAL was modelled at all. This is the one rung that is about the SCHEDULER rather than
       about §6.10 or §6.12: a 0 here is `g_sess_forking` false, or a ladder that returned above the close-
       request arm (an outstanding reply, a queued job, an orphan still to take), and neither says anything
       about the watcher. */
    const char *pop_model_why = NULL;
 int pop_model = 1;
    fold_row(&pop_model, &pop_model_why, cw_modelled >= 1,
             "no flow of this document ever modelled a potential close request — solver/step_unit.h's "
             "`model-a-potential-close-request` is 0, so engine_close_request_fork was never taken. It stands "
             "above the clock behind the orphan gate, so either the session does not fork (g_sess_forking, "
             "which engine_run sets), no member reached a task boundary with the gate answering none, or "
             "close_request_would_act answered false with the popover's watcher established");
    /* RUNG 4 — THE TRAVERSAL. The modelled arrival reached §6.10.1's step 7, §6.10.2's process close watchers
       took the last group, requested to close its one member, ran §6.12's cancel action, closed it, and the
       close-action dispatch called hide a popover, whose step 12 fired the second `beforetoggle`. */
    const char *pop_close_why = NULL;
 int pop_close = 1;
    fold_row(&pop_close, &pop_close_why, pop_model, pop_model_why);
    fold_row(&pop_close, &pop_close_why, param_value_is(js, "/api/popover", "state", "closed"),
             "an arrival WAS modelled and no record carries `state` = `closed` — the road from HTML §6.10.1 "
             "Close requests' step 7 to HTML §6.12 The popover attribute's hide a popover step 12 did not "
             "complete. Read it against the run's aborts first: a §6.10.1 step 1 DFAIL is a fullscreen "
             "element, a close_watcher.c CW_ASSERT_WINDOW is the establishing realm not being the document's, "
             "and a popover.c DFAIL at the focusing steps is an `autofocus` this document does not have. With "
             "NO abort, the walk ran and answered: either show popover step 15.10 established no watcher (the "
             "element's `popover` state is not Auto, or step 15 was never entered), or §6.10.2's request to "
             "close returned true at one of its steps 1-3 and 5, or its close returned at one of ITS steps "
             "1-3, or the close-action dispatch reached §6.12's hide a popover and that algorithm returned "
             "before its step 12 (its step 1's check popover validity, or `fireEvents` false)");
    fold_row(&pop_close, &pop_close_why, param_value_is(js, "/api/popover", "old", "open"),
             "the hide fired and its ToggleEvent's `oldState` is not \"open\" — §6.12's hide a popover step 12 "
             "states oldState \"open\" and newState \"closed\", so one right and one wrong is the two slots "
             "crossed on the hide's side only");
    /* RUNG 5 — AND THE STATE ACTUALLY CHANGED. §6.12's hide a popover clears the popover trigger, the opened-in
       -popover mode and the popover VISIBILITY STATE at its steps 14, 15 and 16 and queues the `toggle` at its
       step 18, so a `toggle` carrying newState "closed" is the first observation downstream of those clears —
       and the row above it, which is about step 12, cannot see any of them. The show's own `toggle` (step 26)
       is asked first as the control: without it a 0 here is the toggle TASK never running rather than the hide
       stage never finishing, and those are two different files. */
    const char *pop_hidden_why = NULL;
 int pop_hidden = 1;
    fold_row(&pop_hidden, &pop_hidden_why, pop_close, pop_close_why);
    fold_row(&pop_hidden, &pop_hidden_why, param_value_is(js, "/api/popovertoggle", "state", "open"),
             "the SHOW's queued `toggle` never reached the page — HTML §6.12 The popover attribute's show "
             "popover step 26 queues a popover toggle event task, and a flow runs its own task queue before it "
             "can reach the end of its work, so this is the task pump and not the hide");
    fold_row(&pop_hidden, &pop_hidden_why, param_value_is(js, "/api/popovertoggle", "state", "closed"),
             "the hide fired its step 12 `beforetoggle` and never queued its step 18 `toggle` — the machine "
             "left the stage that holds steps 13 through 20.1 without finishing it, so the popover's "
             "VISIBILITY STATE (step 16) and its opened-in-popover mode (step 15) are the things to read: a "
             "close request that fires the event and leaves the popover showing is the one failure a "
             "`beforetoggle` listener cannot see");
    /* RUNG 6 — WHAT THE ARRIVAL COST THE PROVENANCE. Nobody performed the gesture, so CLAUDE.md
       §A-REQUEST-CARRIES-THE-PROVENANCE grades every request built past it FORCED — and the SHOW's fetch is
       not forced, so the one address carries two records that differ by grade. That split is asserted by
       emitted_recs_one_statement above (two records of one address sharing a grade is a DCHECK); this row is
       the positive half, that the forced grade is the one the CLOSE's request carries. */
    const char *pop_forced_why = NULL;
 int pop_forced = 1;
    fold_row(&pop_forced, &pop_forced_why, pop_close, pop_close_why);
    fold_row(&pop_forced, &pop_forced_why,
             emitted_record_has(js, "/api/popover", "\"provenance\":\"" PENDING_PROVENANCE_FORCED "\""),
             "the close's `beforetoggle` fetch reached the surface and NO record of /api/popover is graded "
             "`forced` — the flow modelled an arrival no user performed and went on to build a request that "
             "says a real load of this document makes it. flow_mark_forced_arm is taken in the same operation "
             "as the task frame (engine.c), so a derived grade here is that mark not reaching "
             "pending_prov_compose rather than a policy decision");
    const Probe rows[] = {
        /* THE CLOSE-REQUEST ROAD, LOWEST RUNG FIRST — read them in this order and the lowest 0 is the answer.
           Every one is keyed on `pv.showPopover()`, which is the statement they are all about and which only
           HTML_POPOVER contains, so this whole family is selected by that document and by no other. */
        { "popover-show", pop_show, "pv.showPopover()", SESS_EXPLORE, pop_show_why },
        { "popover-rest", pop_rest, "pv.showPopover()", SESS_EXPLORE, pop_rest_why },
        { "popover-modelled", pop_model, "pv.showPopover()", SESS_EXPLORE, pop_model_why },
        { "popover-closed", pop_close, "pv.showPopover()", SESS_EXPLORE, pop_close_why },
        { "popover-hidden", pop_hidden, "pv.showPopover()", SESS_EXPLORE, pop_hidden_why },
        { "popover-forced", pop_forced, "pv.showPopover()", SESS_EXPLORE, pop_forced_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_popover);
