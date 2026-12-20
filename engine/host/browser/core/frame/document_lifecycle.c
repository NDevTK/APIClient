/* HTML §7.5.9 unloading documents, §7.5.10 destroying documents, and the §7.3 close path — see
   document_lifecycle.h. */
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>

#include "check.h"
#include "core/agent_state.h"   /* agent_state_id: the step ids the agent's release gives back */
#include "quickjs.h"
#include "quickjs-step.h"
#include "core/dom/document.h"
#include "core/dom/node.h"   /* node_of, for the body element beforeunload is gated on */
#include "core/dom/page_visibility.h"
#include "core/events/before_unload_event.h"
#include "core/events/event.h"
#include "core/events/event_target.h"
#include "core/events/message_port.h"
#include "core/events/page_transition_event.h"
#include "core/frame/document_abort.h"   /* §7.5.10 step 2 */
#include "core/frame/document_lifecycle.h"
#include "core/frame/navigation_sandboxing.h"
#include "core/frame/sandboxing.h"
#include "core/frame/session_history.h"
#include "core/frame/window_proxy.h"
#include "core/html/html_iframe.h"
#include "core/html/html_link.h"
#include "core/html/user_activation.h"
#include "core/timing/timer.h"
#include "core/eventsource/event_source.h"
#include "core/websockets/web_socket.h"
#include "solver/act_record.h"   /* the unload prompt's answer, an act */
#include "solver/act_replay.h"   /* whether a path re-executes the person's world */
#include "solver/compose.h"
#include "solver/concolic.h"     /* the victim's answer, unknown external input */
#include "solver/engine.h"   /* the cross-agent close: a host request and its addressee */
#include "solver/flow.h"   /* §7.5.10 step 5's OTHER task queue: the running flow's own program sequence */
#include "solver/world.h"    /* the cross-agent close record's document name and world */

/* THE THREE PER-DOCUMENT OPERATIONS, and why they are ONE fan-out with three bodies.
 *
 * §7.5.9's "unload a document and its descendants", §7.5.10's "destroy a document and its descendants" and
 * §7.4.2.4's "check if unloading is canceled" are the SAME SHAPE: each queues a global task per navigable in a
 * subtree, waits until every one of them has finished, and then runs its own per-document body. Writing that
 * traversal three times would be three chances to get the wait wrong — and the wait is the part with a
 * termination argument behind it (see js_descend_step). So the traversal is one machine and the OPERATION is
 * its declaration: one `arg` per definition, which is also what lets each definition name its own section in
 * the stage labels a parked flow resumes by.
 *
 * §7.4.2.4's list is FLAT ("the active document of each item in navigablesThatNeedBeforeUnload", which
 * §7.3's definitely close passes as the traversable's INCLUSIVE DESCENDANT NAVIGABLES) where the other two
 * recurse — but the SET is the same set, and the standard fixes no order over it ("in what order?" is an open
 * issue on the unload fan-out itself). A post-order walk of the subtree visits exactly the inclusive
 * descendants, so the shared fan-out IS §7.4.2.4's loop, and its completion is §7.4.2.4's "wait for
 * completedTasks to be totalTasks". The operations' enum is in the header, for core/frame/remote_op.c's verbs. */

/* The operations index the WindowProxy's per-operation wait, so a fourth cannot be added without widening
   that record — C says so here rather than a DCHECK saying it at run time. */
typedef char lc_ops_fit_the_navigable_record[LC_OP_N <= WP_SUBTREE_OP_N ? 1 : -1];

/* WHAT HAPPENS WHEN THE WHOLE SUBTREE HAS FINISHED — §7.5.9's `afterAllUnloads` and §7.3's chaining of one
   operation into the next, as an ENUM rather than a callback because a work item's inputs must survive a park
   and a callback pointer does not. */
enum {
    LC_AFTER_NONE,
    /* §7.3 definitely close step 3, reached when §7.4.2.4 answered "continue" for the whole subtree. */
    LC_AFTER_UNLOAD,
    /* §7.3 definitely close step 3's afterAllUnloads: "an algorithm step which destroys traversable". */
    LC_AFTER_DESTROY_TRAVERSABLE,
    /* The operation was queued by the agent holding this subtree's container (document_lifecycle_peer_subtree):
       its increment step runs there, so the root reports to that agent. */
    LC_AFTER_REPORT_PEER,
    /* §7.4.2.2 navigate's in-parallel steps for the person's navigation: the check's result goes to the zone, which
       begins the fetch on "continue". */
    LC_AFTER_STATE_CHECKED,
    /* §7.4.6.1 deactivate a document for a cross-document navigation's afterPotentialUnloads, which is the zone's:
       it activates the incoming document, whose scripts may run from then on. */
    LC_AFTER_DEACTIVATED,
    /* The person's request to close the browser: one top-level traversable's check ended, so the next one's runs, or
       the outcome goes to the zone (quit_check_next). */
    LC_AFTER_QUIT_CHECKED
};

/* A cross-agent ask's verb, indexed by the operation for the ask that queues it in the child's agent and by
   LC_OP_N plus the operation for the child's report back; core/frame/remote_op.c performs them. */
static const char *const PEER_VERB[2 * LC_OP_N] = {
    "windowproxy.beforeunload", "windowproxy.unload", "windowproxy.destroy",
    "windowproxy.beforeunloaded", "windowproxy.unloaded", "windowproxy.destroyed"
};

static void descend_enqueue(JSContext *ctx, JSValueConst proxy, int op, int after);
static void quit_check_next(JSContext *ctx, JSValueConst done);
static void peer_ask_enqueue(JSContext *ctx, JSValueConst proxy, int verb, int bits);
static void self_enqueue(JSContext *ctx, JSValueConst proxy, int op, int after);
static void destroy_a_top_level_traversable(JSContext *ctx, JSValueConst proxy);
/* §7.5.9's UNLOADING DOCUMENT CLEANUP STEPS — declared here because it has TWO ENTRIES, in two different
   algorithms: §7.5.9's unload a Document step 18, and §7.5.10's destroy a Document step 4. It is defined beside
   the salvageable state its own branch reads. */
static void unloading_document_cleanup_steps(JSContext *cctx);

/* THE OPERATION'S CONTINUATION, AND IT TRAVELS WITH THE JOB. §7.5.9's afterAllUnloads is an INPUT of "unload a
   document and its descendants", so it rides every job of that operation — down into each child, and back up
   in the report the last child makes — rather than being stored on the navigable and read back when the wait
   empties. A navigable holding it would answer for whichever operation touched it last, which is exactly the
   defect §scheduler names: an operation that becomes a work item takes its inputs with it. */
static int step_after(const JSStepHdr *h)
{
    JSValueConst v = step_arg(h, 1);

    DCHECK(JS_IsNumber(v), "a document-lifecycle job was queued without the continuation its operation carries");
    return JS_VALUE_GET_INT(v);
}

/* THE NAVIGABLE'S ACTIVE DOCUMENT'S REALM, or NULL when there is no document for a step to act on.
 *
 * AN UNMATERIALIZED NAVIGABLE ANSWERS NULL, and that is the computed answer rather than a skip: it holds the
 * initial about:blank Document §7.4 created it with, no script has ever run in it (script cannot run in a realm
 * that does not exist), so it has no event listener to fire at, its `page showing` is the false it was born
 * with, and it has no port, no queued task and no child navigable. Every step of §7.5.9 and §7.5.10 that acts
 * on a document is therefore empty for it. Asking for the realm anyway would BUILD one — materializing a
 * document for the sole purpose of tearing it down, which is navigable.h's deferral running backwards. */
static JSContext *active_realm(JSContext *ctx, JSValueConst proxy)
{
    return window_proxy_materialized(proxy) ? window_proxy_realm(ctx, proxy) : NULL;
}

/* §7.5.10's DESTROY A DOCUMENT — the nine steps, over the state this engine has for them.
 *
 * The step numbers are the nine of the edition fetched 12 December 2026, which has no MessagePort step; the
 * port disentangle below follows Chrome (core/events/message_port.h). §7.5.10's second algorithm, destroy a
 * document and its descendants, keeps its own step numbers.
 *
 * STEP 2 IS core/frame/document_abort.h's abort a Document: the document's fetches on the running flow's
 * register and its unstarted program rows go, and step 5 then drops the jobs its realm queued.
 *
 * STEPS 8 AND 9 ITERATE SETS THAT ARE EMPTY BY CONSTRUCTION: this engine has no WorkerGlobalScope and no
 * worklet global scopes, so "for each" runs zero times. That is the correct implementation of those steps and
 * not an omission — a Worker subsystem arrives with its own owner set and its own entry here.
 *
 * STEPS 6 AND 7 ARE ONE WRITE, AND STEP 7 IS THE RECLAMATION. Step 6 records the fact a page reads through
 * §7.2.2.1's `closed`; step 7 — "Set document's node navigable's active session history entry's document
 * state's document to null" — is the NAVIGABLE letting go of the Document, because §7.3.1 "Navigables" defines
 * a navigable's active document as "its active session history entry's document" and §7.4.1.1 "Session history
 * entries" defines that as "its document state's document". This engine holds that binding on the navigable's
 * WindowProxy, and the Window half of it is the one counted reference anything here has to a child document's
 * whole REALM (core/frame/navigable.h: a realm is kept alive by its own function objects and those hang off its
 * Window). So the two go together in window_proxy_set_destroyed and neither has a site of its own.
 * IT USED TO SAY THIS STEP HAD NOWHERE TO LAND, on the reasoning that §7.4.1 puts entries on the TRAVERSABLE
 * while this engine holds them on the navigable's realm — which is true of the ENTRY LIST and says nothing
 * about the field step 7 nulls. The field is the active document, the navigable is what holds it, and while
 * that paragraph stood it was the only thing between this engine and reclaiming a realm: every child document
 * ever created stayed fully allocated behind a navigable that had announced its destruction. A gap recorded
 * instead of closed is worse than one nobody noticed, because it reads as a decision. */
/* As a sub-sequence of the caller's machine, which owns `a` (zeroed on the first leg): step 2's abort fires
   `readystatechange` in place. Returns the step code to return while parked (> 0), 0 when done, -1 having
   thrown; `in` is consumed. */
static int destroy_a_document_run(JSContext *ctx, JSValueConst proxy, DocumentAbortRun *a, JSValue in,
                                  JSValue **out_cb, int *out_argc)
{
    JSContext *cctx = active_realm(ctx, proxy);

    DCHECK(cctx != NULL || JS_IsUndefined(in), "§7.5.10 destroy a Document was resumed with no realm to resume in");
    if (cctx) {
        int r = document_abort_run(cctx, document_doc(cctx), a, in, out_cb, out_argc);   /* step 2 */

        if (r != 0) return r;
        /* A `readystatechange` listener abort a parser dispatched can destroy this navigable itself (removing
           its own `<iframe>`), and that destruction performed steps 3-9 already. */
        if (window_proxy_destroyed(proxy)) return 0;
        /* The Document's MessagePorts are disentangled here, which no step of this section asks for: §9.4.6
           "Ports and garbage collection" keeps an entangled port alive, and Chrome 155.0.8059.84 disentangles
           them (core/events/message_port.h states the measurement).
           NAMED RESIDUAL. Not covered: Chrome disentangles synchronously inside the removal of an `<iframe>`,
           while this runs in the destroy task §7.5.10's destroy a document and its descendants queues. The next
           diff performs the destruction's script-observable writes at Chromium's point, measured for each.
           Its absence shows as a message posted through a removed frame's port in the task that removed the
           frame reaching the other end, which Chrome 155 drops (measured headless). */
        message_port_document_destroyed(cctx);
        /* STEP 4 — the UNLOADING DOCUMENT CLEANUP STEPS, the same body §7.5.9's unload runs at ITS step 18.
           IT WAS RUN ON ONE OF ITS TWO PATHS, and the one it was missing is the one a page reaches by removing
           an `<iframe>`: destroy-a-child-navigable goes straight to destroy-a-document-and-its-descendants and
           never unloads at all, so a removed frame's map of active timers was never cleared by any step. That it
           was not OBSERVABLE is an accident of a different component — core/frame/navigable.c's tree-order walk
           filters out a navigable with no realm, so a destroyed document's timers simply never came up for
           selection, and the map died with the realm the destruction had just released. A step performed by
           somebody else's filter is a step that stops being performed when that filter changes its mind, and
           nothing here would have said so. */
        unloading_document_cleanup_steps(cctx);
        /* STEP 5 — the tasks of this document, removed WITHOUT running. A task queued by a document that no
           longer exists must not run: it would script a destroyed Document, and every one of those is a
           use-after-destroy a page can trigger by removing a frame that queued work.
           THE SECOND CALL IS THE ASSERT, not a retry: a drop that left anything behind would leave exactly the
           task that runs against a destroyed document, which is silent until it is a crash somewhere else. */
        JS_DropJobsForContext(cctx);
        DCHECK(JS_DropJobsForContext(cctx) == 0,
               "§7.5.10 step 5 dropped a destroyed Document's queued tasks and there were still more — the "
               "queues this walks are not all of them, and whichever one it missed will run page code in a "
               "document whose browsing context is null");
        /* Step 5's other task queue is the running flow's program sequence (solver/flow.h's `dyn`/`dyn_doc`):
           a row is a task, which §8.1.4.4 "Calling scripts" runs and §4.12.1.1 "Processing model" queues. Step
           2's abort removed this document's unstarted rows in this timeline only, since the destruction is per
           timeline; a started row is a program this flow may be
           suspended inside, which is the flow's own state. Step 4's cleanup steps queue none. */
        DCHECK(flow_programs_unstarted_for_document(flow_running(), document_doc(cctx)) == 0,
               "§7.5.10 step 5 found an unstarted program row of a Document whose step 2 abort removed them all — "
               "step 4's unloading document cleanup steps queued one");
        /* And the parser's `<link>` elements still owed HTML §4.6.8.20 Link type "preload"'s
           browsing-context-connected time: a task that has not been queued yet, which step 5 removes with the
           rest, in this timeline only. */
        html_link_document_destroyed(cctx);
    }
    /* STEPS 6 AND 7 — the browsing context is null, and the navigable stops naming this Document. LAST, which
       is the standard's own order and is load-bearing here: every step above reads the active document through
       active_realm, and step 7 is what makes that answer NULL from now on. */
    window_proxy_set_destroyed(ctx, proxy);
    return 0;
}

/* §7.5.9 unload a Document's salvageable state after its step 9: false, since intendToKeepInBfcache ("true if the
 * user agent intends to keep oldDocument alive in a session history entry, such that it can later be used for
 * history traversal") is false for every document; this user agent keeps no document in an entry, and a
 * cross-document traversal populates its entry anew. Its readers: pagehide's persisted (false), step 20's destroy
 * and the cleanup steps' timer clear. §7.5.10 destroy a Document step 3 writes the same false.
 * Named residual. Not covered: the back/forward cache, which Chrome 155 keeps a navigated-away document in
 * (pagehide persisted=true in every omnibox navigation measured, same-site and cross-site). Next diff builds:
 * intendToKeepInBfcache computed here from Chrome's eligibility, the kept document in its entry, and the
 * traversal that restores it (pageshow persisted=true). Absence shows as: pagehide reading persisted=false,
 * and Back loading anew a document Chrome restores. */
#define UNLOAD_SALVAGEABLE false

/* HTML §7.5.9 "Unloading documents"' unloading document cleanup steps. One body with two entries: unload a
 * Document reaches it at step 18 and HTML §7.5.10's destroy a Document at step 4, and a Document can arrive
 * by either alone (a navigation unloads and then destroys; a removed `<iframe>` is destroyed with no unload).
 *
 * Of the standard's four sets, the WebTransport loop iterates over an interface this engine does not have, so
 * it runs zero times, as §7.5.10's worker and worklet loops do. The WebSocket loop makes each of window's
 * sockets disappear (core/websockets/web_socket.h), outside the salvageable branch as the standard has it. The
 * branch forcibly closes each of window's EventSource objects (core/eventsource/event_source.h) and clears
 * window's map of active timers, which is this window's: core/timing/timer.c keeps one per realm, so clearing
 * it takes nothing from a same-origin popup.
 *
 * The EventSource close and the timer clear are both inside "if document's salvageable state is false",
 * which is read through UNLOAD_SALVAGEABLE rather than assumed away: writing them unconditionally would be
 * right for every Document this build has and wrong on the first day one is kept. */
static void unloading_document_cleanup_steps(JSContext *cctx)
{
    DCHECK(cctx != NULL,
           "the unloading document cleanup steps were run for a navigable with no active document — both of "
           "their entries read the realm before calling and neither has one to hand over");
    web_socket_make_disappear_all(cctx);
    if (!UNLOAD_SALVAGEABLE) {
        event_source_forcibly_close_all(cctx);
        timer_clear_map(cctx);
    }
}

/* ---- §7.4.2.4's FIRE BEFOREUNLOAD, one document -------------------------------------------------------------
 *
 * The steps to fire beforeunload return (unloadPromptShown, unloadPromptCanceled), and everything between the
 * fire and that pair is ONE five-part conjunction guarding an unload PROMPT. Two of its conjuncts are facts
 * about the document and the agent rather than about the event, which is why before_unload_event.h answers only
 * the fourth. Of those two, the SANDBOXING one is decided here because a document's active sandboxing flag set
 * is state this engine's policy container does not carry; the STICKY ACTIVATION one is not decided here at all
 * — §6.4 is a component (user_activation.c) with per-Window state, and a conjunct that answered it locally
 * would be one algorithm's private copy of a fact §7.3.1.7's popup rules, §7.4.2.1's source snapshot params,
 * §7.1.5's sandboxing, §7.2.4's `location` history handling, §6.6.6's focus and §4.10.5.4's showPicker all read
 * as well — and each of those would then have grown its own copy of the same excuse. */

/* §7.4.2.4's second conjunct — "document's active sandboxing flag set does not have its sandboxed modals flag
   set". §7.1.5 lists THE BEFOREUNLOAD EVENT among the modal dialogs that flag suppresses, beside `alert`,
   `confirm`, `print` and `prompt`, and `allow-modals` is what clears it. */
static bool document_sandboxes_modals(JSContext *ctx)
{
    return (document_active_sandbox_flags(ctx) & SANDBOX_MODALS) != 0;
}

#define BEFOREUNLOAD_STAGES(X) \
    X(BU_EVENT, "HTML §7.4.2.4 fire beforeunload steps 1-3 (the BeforeUnloadEvent, cancelable, whose " \
                "returnValue is the empty string)") \
    X(BU_FIRE,  "HTML §7.4.2.4 fire beforeunload steps 4-9 (fire it at the document's relevant global object " \
                "with the legacy target override flag, then the first two conjuncts of the unload prompt)") \
    X(BU_PROMPT, "HTML §7.4.2.4 step 6's third conjunct (the document's relevant global object has STICKY " \
                 "ACTIVATION — unknown external state, so this is where the flow forks and only one of the " \
                 "two worlds shows an unload prompt)") \
    X(BU_ASK,    "HTML §7.4.2.4 fire beforeunload step 6.4 (ask the user to confirm that they wish to unload the " \
                 "document, and pause while waiting for the user's response)") \
    X(BU_VICTIM, "HTML §7.4.2.4 fire beforeunload step 6.4 in a solving world: the victim's response, confirm " \
                 "or cancel, the tool's act on each of two arms")
enum { BEFOREUNLOAD_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const BEFOREUNLOAD_STEPS[] = { BEFOREUNLOAD_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    JSStepHdr hdr;
    uint8_t   fphase;   /* the fire request's own phase */
    uint8_t   ua_phase; /* the sticky-activation question's own phase (core/html/user_activation.h) */
    uint32_t  req;      /* the unload prompt's rendezvous with the zone, 0 until asked */
    JSValue   ev;       /* the BeforeUnloadEvent, minted once and read back after the dispatch (owned) */
    JSValue   over;     /* the victim's unknown answer while its fork is asked (owned): the driver reads it after
                           step_fork_run returns, and the sibling re-asks over its clone */
    EventFireCb   cb;    /* the fire request's buffer — event_target_fire_run needs four slots */
} BeforeUnloadState;

/* ---- §7.5.9's UNLOAD A DOCUMENT, one document ----------------------------------------------------------------
 *
 * WITH NO newDocument. §7.5.9's optional second argument feeds exactly one thing — `unloadTimingInfo`, the
 * document unload timing info the NEXT document reports as its previous document unload timing — and steps 2-4
 * say that with no newDocument that record is null, which makes steps 11, 13 and 22 no-ops. The one reach that
 * exists here is §7.3's definitely close, which passes null explicitly ("Unload a document and its descendants
 * given traversable's active document, NULL, and afterAllUnloads"), so this is the algorithm for that input
 * rather than the algorithm with a step left out.
 *
 * STEPS 6-8 AND 14 AND 21 count the event loop's TERMINATION NESTING LEVEL and the Document's UNLOAD COUNTER up
 * and back down. Both exist "to ignore certain operations while the below algorithms run" and both are
 * WRITE-ONLY here: the unload counter's readers are §4.5's `document.open()` and `document.close()`, and the
 * termination nesting level's are the modal dialogs (`alert`, `confirm`, `prompt`) and `window.print` — and this
 * engine has none of those interfaces, so nothing can observe either counter. A counter no algorithm reads is a
 * field that cannot be read differently; the first of those algorithms to arrive brings the counter with it.
 *
 * STEPS 15-17 AND 19 ARE BFCACHE STATE. The suspension time and the suspended timer handles are read by ONE
 * algorithm — §7.4.6's "update document for history step application", which resumes a document that came back
 * OUT of bfcache and adds the suspended duration to each timer it finds — and "not restored reasons" is the
 * report for a document that FAILED to be kept. Neither can happen where salvageable is false and step 20
 * destroys the document. "Has been scrolled by the user" is the same shape: a flag whose only reader is a
 * later scroll restoration of this same document. */
#define UNLOAD_STAGES(X) \
    X(UNLOAD_ENTER,     "HTML §7.5.9 unload a document steps 1-10.1 (salvageable becomes false; if page showing " \
                        "is true, page showing becomes false)") \
    X(UNLOAD_HIDE_FIRST, "HTML §6.2 update the visibility state to \"hidden\" before pagehide, as Chrome 155 does " \
                        "for a closing window") \
    X(UNLOAD_PAGEHIDE,  "HTML §7.5.9 unload a document step 10.2 (fire a page transition event named pagehide " \
                        "with the document's salvageable state)") \
    X(UNLOAD_HIDE,      "HTML §7.5.9 unload a document step 10.3 (update the visibility state to \"hidden\")") \
    X(UNLOAD_CLEANUP,   "HTML §7.5.9 unload a document step 18 (the unloading document cleanup steps)") \
    X(UNLOAD_DESTROY,   "HTML §7.5.9 unload a document step 20 (destroy the document, whose abort fires " \
                        "readystatechange)")
enum { UNLOAD_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const UNLOAD_STEPS[] = { UNLOAD_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    JSStepHdr hdr;
    uint8_t   fphase;
    /* WAS STEP 10's BRANCH TAKEN — step 10.3's visibility update is INSIDE "if oldDocument's page showing is
       true", and it is a stage away from the test, so the answer has to survive the suspension the pagehide
       fire is. A document whose page showing was already false fires nothing and stays visible until it is
       destroyed, which is what the standard says about a document a page never revealed. */
    uint8_t   showing;
    JSValue   ev;
    JSValue   vis;            /* the visibilitychange of §6.2's last step, JS_UNDEFINED when none is due */
    EventFireCb   cb;
    DocumentAbortRun abort;   /* step 20's destroy, whose step 2 aborts */
} UnloadState;

/* ---- the shared subtree fan-out ------------------------------------------------------------------------------
 *
 * THE TWO QUEUED TASKS ARE TWO MACHINES, because each algorithm queues two and they run at different times.
 * §7.5.10 step 4 (and §7.5.9's step 4) queues one task PER CHILD; step 6 queues one for THIS document, and
 * step 5 says the second may not begin until every one of the first has finished.
 *
 * SO THE WAIT IS NOT A PARK, AND THAT IS NOT AN OPTIMISATION — IT IS THE ONLY THING THAT TERMINATES. A machine
 * that returned JS_STEP_YIELD until its children reported in would spin: YIELD is a PREEMPT POINT, re-entered
 * immediately when nothing outranks the flow, and the children's tasks are queued BEHIND the parent's job on
 * the same flow. The parent would re-check for ever and the children would never get to run. What the spec
 * actually describes is a COMPLETION: each child's task increments a count and the parent's task is the one
 * that runs when the count is full, so the LAST CHILD TO FINISH is what queues step 6 for its parent. That is
 * a notification going up, and it is why the count lives on the WindowProxy — the record that already holds
 * this navigable's per-flow state, so two forked arms unloading the same subtree count in their own worlds
 * instead of into each other's.
 *
 * THE COUNT IS PER OPERATION, and that is not symmetry for its own sake: a page's `unload` listener may remove
 * an `<iframe>`, which is §7.3.1.6's destroy-a-child-navigable, which starts a DESTROY over a subtree while an
 * UNLOAD is still counting children in the same tree. One count would have let that destroy's report empty the
 * unload's wait and run a parent's unload before its children had finished theirs.
 *
 * THE PARENT LINK IS THE ONE THE PROXY ALREADY HAS. The child does not have to be told who is waiting for it:
 * the navigable it is nested in is exactly that. It is asked for as window_proxy_parent_navigable and NOT as
 * §7.2.2.4's `parent`, which answers the proxy ITSELF at the top of the tree — a report delivered back to its
 * own sender. And a navigable that is not itself running this operation is not waiting, which is what makes
 * the report identify the ROOT of the operation rather than being a case the sender has to test for. */
/* ONE STAGE LIST, EXPANDED ONCE PER ALGORITHM with that algorithm's own step text — the three walks rest at
   the SAME point (one child queued, then the flow is offered up) and the standards number that point
   differently, which is exactly what the list's operands are for. A stage cannot move in one of them without
   moving in all three. */
#define DESCEND_STAGES(X, SECTION, WHAT) \
    X(DESCEND_TAKE, SECTION " (bind " WHAT ", then queue one task per child, one child per rest point)")
enum { DESCEND_STAGES(JS_STEP_STAGE_ENUM, "", "") };
static const char *const BU_DESCEND_STEPS[] = {
    DESCEND_STAGES(JS_STEP_STAGE_LABEL, "HTML §7.4.2.4 check if unloading is canceled steps 1-6",
                   "documentsToFireBeforeunload") NULL };
static const char *const UNLOAD_DESCEND_STEPS[] = {
    DESCEND_STAGES(JS_STEP_STAGE_LABEL, "HTML §7.5.9 unload a document and its descendants steps 2-5",
                   "childNavigables") NULL };
static const char *const DESTROY_DESCEND_STEPS[] = {
    DESCEND_STAGES(JS_STEP_STAGE_LABEL, "HTML §7.5.10 destroy a document and its descendants steps 2-5",
                   "childNavigables") NULL };

typedef struct {
    JSStepHdr hdr;
    /* THE CHILD NAVIGABLES, TAKEN ONCE — step 2 binds `childNavigables` before step 4 queues anything, and it
       has to: a walk re-taken at each step would be a different set each time step 5's "size" was read. It is
       an Array because a step machine's state is forked and parked with its flow, and a JS value is what both
       of those already carry. */
    JSValue  kids;
    uint32_t n;      /* childNavigables's size */
    uint32_t i;      /* step 4's cursor */
    /* HAS STEP 2 RUN — a flag rather than a test on `kids`, because a zeroed state's JSValue is the INTEGER 0
       and not JS_UNDEFINED (JS_TAG_INT is 0). A machine that decided "I have not taken the list yet" by asking
       `JS_IsUndefined(kids)` would answer NO on its very first entry and walk every subtree without ever
       descending into it. The flag is the only field that can be read before anything has written one. */
    uint8_t  took;
} DescendState;

/* §7.4.2.4's unloadPromptShown and finalStatus as the task at `proxy` reads them (WP_PROMPT_*): what its own
   navigable's descendants recorded and what each ancestor whose walk still waits below it holds, up to the check's
   root. A check clears each navigable's state as its walk takes it (js_descend_step), before any task below runs. */
static int unload_check_state(JSContext *ctx, JSValueConst proxy)
{
    int bits = window_proxy_unload_prompt(proxy);
    JSValue at = window_proxy_parent_navigable(ctx, proxy);

    while (window_proxy_is(at) && !window_proxy_is_remote(at) && window_proxy_child_waiting(at, LC_BEFOREUNLOAD)) {
        JSValue up = window_proxy_parent_navigable(ctx, at);

        bits |= window_proxy_unload_prompt(at);
        JS_FreeValue(ctx, at);
        at = up;
    }
    JS_FreeValue(ctx, at);
    return bits;
}

/* `bits` recorded by the task at `proxy` for every later task of its check: on its own navigable and on each
   ancestor whose walk waits below it, so a sibling's task and the root read them. */
static void unload_check_record(JSContext *ctx, JSValueConst proxy, int bits)
{
    JSValue at = JS_DupValue(ctx, proxy);

    do {
        JSValue up = window_proxy_parent_navigable(ctx, at);

        window_proxy_unload_prompt_set(ctx, at, window_proxy_unload_prompt(at) | bits);
        JS_FreeValue(ctx, at);
        at = up;
    } while (window_proxy_is(at) && !window_proxy_is_remote(at) && window_proxy_child_waiting(at, LC_BEFOREUNLOAD));
    JS_FreeValue(ctx, at);
}

/* A SUBTREE OPERATION HAS FINISHED FOR ONE NAVIGABLE — report it upwards, and run the operation's continuation
   when there is nothing above waiting for it. The three answers are the three cases and none of them is a
   fallback: LAST is step 5's wait being over, MORE is a sibling still outstanding, and NONE means no navigable
   above is running this operation, which makes this one the root it was started at. */
static void subtree_report(JSContext *ctx, JSValueConst proxy, int op, int after)
{
    JSValue parent = window_proxy_parent_navigable(ctx, proxy);
    int r = window_proxy_is(parent) ? window_proxy_child_wait_report(ctx, parent, op) : WP_WAIT_NONE;

    if (r == WP_WAIT_LAST) {
        self_enqueue(ctx, parent, op, after);   /* the last child of a waiting parent: its own body may run */
    } else if (r == WP_WAIT_NONE) {
        switch (after) {
        case LC_AFTER_NONE:
            break;
        case LC_AFTER_UNLOAD:
            /* §7.3.1.6 definitely close step 2: a check that did not answer "continue" leaves the traversable
               open; step 3 otherwise. */
            if (!(window_proxy_unload_prompt(proxy) & WP_PROMPT_CANCELED))
                descend_enqueue(ctx, proxy, LC_UNLOAD, LC_AFTER_DESTROY_TRAVERSABLE);
            break;
        case LC_AFTER_DESTROY_TRAVERSABLE:
            destroy_a_top_level_traversable(ctx, proxy);
            break;
        case LC_AFTER_REPORT_PEER:
            /* The root of an operation the container's agent queued: its increment step runs there, and a check's
               report carries what this subtree's tasks recorded, §7.4.2.4's unloadPromptShown and finalStatus. */
            CHECK(window_proxy_is(parent) && window_proxy_is_remote(parent),
                  "a subtree operation a peer queued finished at a root whose parent navigable is not that peer's "
                  "— document_lifecycle_peer_subtree starts it only at a navigable rooted under a peer parent, "
                  "and navigable_root_take gives every timeline its proxy for that parent");
            peer_ask_enqueue(ctx, parent, LC_OP_N + op, op == LC_BEFOREUNLOAD ? window_proxy_unload_prompt(proxy) : 0);
            break;
        case LC_AFTER_STATE_CHECKED:
            /* The check's finalStatus. A world re-executing the person's states nothing: the zone waits on the
               presented instance alone. */
            if (engine_presented())
                engine_host_notify(ctx, window_proxy_unload_prompt(proxy) & WP_PROMPT_CANCELED
                                            ? "unload.checked\tcanceled-by-beforeunload"
                                            : "unload.checked\tcontinue");
            break;
        case LC_AFTER_DEACTIVATED:
            /* The leave already took the presentation, so the person's own world is the one that forks nothing. */
            if (!engine_session_forks()) engine_host_notify(ctx, "unload.done");
            break;
        case LC_AFTER_QUIT_CHECKED:
            quit_check_next(ctx, proxy);
            break;
        default:
            DFAIL("a subtree operation finished with a continuation §7.3 and §7.5.9 do not define");
        }
    }
    JS_FreeValue(ctx, parent);
}

static int js_descend_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    DescendState *s = st;
    JSValueConst proxy = step_arg(&s->hdr, 0);
    int op = s->hdr.arg, after = step_after(&s->hdr);
    JSContext *cctx;

    (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);
    DCHECK(s->hdr.stage == DESCEND_TAKE, "a subtree fan-out resumed at a stage its algorithm does not have");
    DCHECK(window_proxy_is(proxy), "a subtree fan-out was given something that is not a WindowProxy");
    DCHECK(op >= 0 && op < LC_OP_N, "a subtree fan-out was declared with an operation this file does not name");

    if (!s->took) {
        int n = 0, k;

        s->took = 1;
        /* The root of a check a peer asked keeps the asker's unloadPromptShown, which document_lifecycle_peer_subtree
           wrote on it; every other navigable starts the check with neither value. */
        if (op == LC_BEFOREUNLOAD) {
            bool asked = after == LC_AFTER_REPORT_PEER && window_proxy_parent_is_peer(proxy);

            window_proxy_unload_prompt_set(ctx, proxy, asked ? window_proxy_unload_prompt(proxy) & WP_PROMPT_SHOWN : 0);
        }
        s->kids = JS_NewArray(ctx);
        CHECK(!JS_IsException(s->kids),
              "OOM taking a subtree operation's child navigables — a walk that loses half its subtree leaves "
              "live documents under a document that has finished");
        /* AN UNMATERIALIZED NAVIGABLE HAS NO CHILD NAVIGABLES — see active_realm. */
        if ((cctx = active_realm(ctx, proxy)) != NULL) {
            n = iframe_child_navigable_count(cctx);
            for (k = 0; k < n; k++)
                JS_DefinePropertyValueUint32(ctx, s->kids, (uint32_t)k, iframe_child_navigable(cctx, k), JS_PROP_C_W_E);
        }
        s->n = (uint32_t)n;
        s->i = 0;
        /* STEP 3's numberDestroyed (§7.4.2.4's totalTasks, §7.5.9's numberUnloaded), counted DOWN and recorded
           before a single child is queued — a child that finished while the count was still being raised would
           see it hit zero early and run its parent's body with siblings still live. */
        window_proxy_child_wait_set(ctx, proxy, op, s->n);
    }
    if (s->i < s->n) {
        JSValue kid = JS_GetPropertyUint32(ctx, s->kids, s->i++);   /* step 4, one child per rest point */

        /* A CHILD WITH NO ACTIVE DOCUMENT REPORTS AT ONCE INSTEAD OF BEING QUEUED, and that is not a shortcut —
           it is what keeps step 5 from waiting for ever. Queuing it would be queuing work that returns
           immediately without reporting (descend_enqueue's own early return), so the count would sit one short
           of empty and this navigable's own body would never run at all. It is reachable whenever a subtree is
           taken apart in pieces: a frame removed first, then the frame containing it. */
        if (window_proxy_destroyed(kid)) {
            if (window_proxy_child_wait_report(ctx, proxy, op) == WP_WAIT_LAST)
                self_enqueue(ctx, proxy, op, after);
        } else {
            descend_enqueue(ctx, kid, op, after);
        }
        JS_FreeValue(ctx, kid);
        return JS_STEP_YIELD;
    }
    /* WITH NO CHILDREN THERE IS NOTHING TO WAIT FOR, so this navigable's own body is queued here; with children,
       the last one to finish queues it. Both are step 5 — "wait until numberUnloaded equals size" is already
       true for a document that has no child navigables. */
    if (s->n == 0)
        self_enqueue(ctx, proxy, op, after);
    return JS_STEP_DONE;
}

static void js_descend_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    DescendState *s = st;

    if (s->took) v->val(ctx, &s->kids);   /* before step 2 the slot holds no value to visit — see `took` */
}

/* ---- the three per-document bodies ---------------------------------------------------------------------------
 *
 * Each is the task §7.4.2.4 step 6 / §7.5.9 step 6 / §7.5.10 step 6 queues for ONE document, and each ends in
 * the report that makes the wait above it terminate. */

/* Whether the person answers the running flow's unload prompt: in the person's world, which forks nothing, and on
   the path re-executing it that no forced arm, pin or drive has left (the trunk), whose answer the zone relays from
   the person's world. Every other path's prompt is answered by the tool for the victim. */
static bool unload_prompt_asks_person(void)
{
    Flow *f = flow_running();

    DCHECK(f != NULL, "§7.4.2.4's unload prompt was reached outside a flow");
    return !engine_session_forks() ||
           (act_replay_follows_person(f) && !flow_path_forced(f) && !flow_path_pinned(f) && !flow_path_driven(f));
}

#define BU_ANSWER_SHAPE "{unload prompt confirmed}"
#define BU_ANSWER_SRC   "window.beforeunload.confirmed"
#define BU_ANSWER_OP    "HTML §7.4.2.4 unload prompt response"

/* §7.4.2.4 step 6.4's response where the tool answers for the victim: whether the victim confirmed is unknown
   external input of the document `cctx` (its source named by the document), so the prompt forks; outcome 0, the
   arm the parent keeps, is Leave, the prompt's default control in Chrome 155. Each arm is the tool's victim act,
   pushed onto the path so its requests are driven (flow_path_driven) and recorded as an `unload-prompt` act.
   `*over` is the machine's slot for the unknown, minted on the first ask and released once the arm is answered.
   JS_STEP_FORK while forking, else 0 with `*out` the answer. */
static int unload_prompt_victim_run(JSContext *cctx, JSStepHdr *h, JSValue *over, bool *out)
{
    Flow *f = flow_running();
    char *act;
    int arm = 0, rc, at;

    CHECK(f != NULL, "§7.4.2.4's victim answer was asked outside a flow");
    if (JS_IsUndefined(*over)) {
        char *src = composef("%s@%s", BU_ANSWER_SRC, world_doc_name(document_doc(cctx)));

        CHECK(src != NULL, "OOM naming §7.4.2.4's victim answer's source");
        *over = concolic_source_wrap(cctx, BU_ANSWER_SHAPE, src, CONCOLIC_TYF_BOOLEAN, JS_TRUE);
        free(src);
    }
    DCHECK(concolic_is(*over), "§7.4.2.4's victim answer was minted known in a session that forks — the source "
                               "overlay is installed in every solving session, and a known answer has one arm");
    rc = step_fork_run(cctx, h, *over, BU_ANSWER_OP, 2, JS_OUTCOME_REAL_UNSTATED, &arm);
    if (rc) return rc;
    JS_FreeValue(cctx, *over);
    *over = JS_UNDEFINED;
    *out = arm == 0;
    act = composef("{\"kind\":\"unload-prompt\",\"confirmed\":%s}", *out ? "true" : "false");
    CHECK(act != NULL, "OOM spelling §7.4.2.4's victim answer as an act");
    at = !f->orphan ? 0 : f->orphan_want ? f->orphan_claim_at : f->orphan_chain_n;
    flow_user_act_push(f, act, at);
    act_record(f, cctx, "tool", "unload-prompt", NULL, "window",
               *out ? "{\"confirmed\":true}" : "{\"confirmed\":false}");
    return 0;
}

static int js_beforeunload_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    BeforeUnloadState *s = st;
    JSValueConst proxy = step_arg(&s->hdr, 0);
    JSContext *cctx = active_realm(ctx, proxy);
    int after = step_after(&s->hdr), k;

    DCHECK(window_proxy_is(proxy), "§7.4.2.4's beforeunload task was given something that is not a WindowProxy");
    if (s->hdr.stage == BU_EVENT) {
        /* EVERY OWNED FIELD IS ON THE STATE BEFORE ANYTHING THAT CAN FAIL — the failure path tears the machine
           down through fini, which frees exactly what the state holds and nothing else. */
        s->ev = s->over = JS_UNDEFINED;
        STEP_CB_FOREACH(s->cb, k) s->cb[k] = JS_UNDEFINED;
        s->fphase = 0;
        s->ua_phase = 0;
        s->req = 0;
        STEP_GOTO(s->hdr.stage, BU_FIRE, &s->fphase, &s->ua_phase, NULL);
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        /* A document nothing has ever run in has no listener for this event and no returnValue to set, so the
           whole of the steps to fire beforeunload is empty for it — see active_realm. Chromium also fires nothing
           at a Document whose body element (HTML §3.1.7 DOM tree accessors) is null, which step 4 does not say:
           Blink's Document::DispatchBeforeUnloadEvent returns before its dispatch on `!body()` (155.0.8059.84,
           third_party/blink/renderer/core/dom/document.cc). Measured in Chrome 155.0.8059.84 closing its only
           tab, twice each: no beforeunload while the parser waits on a script in the head or after load removed
           the body, and beforeunload while it waits on a script in the body. */
        if (cctx && document_body_of(node_of(document_object(cctx))) != NULL)
            s->ev = before_unload_event_new(cctx);   /* steps 1-3, and §7.2.7.7's empty returnValue */
    }
    if (s->hdr.stage == BU_FIRE && cctx && !JS_IsUndefined(s->ev)) {
        JSValue g = JS_GetGlobalObject(cctx);
        int r;

        /* STEP 4: `beforeunload`, CANCELABLE, at the document's relevant global object — and with the LEGACY
           TARGET OVERRIDE FLAG, so the event a listener sees is targeted at the DOCUMENT. */
        r = event_target_fire_run(cctx, &s->fphase, STEP_CB(s->cb), g, s->ev, document_object(cctx), cb_result,
                                  NULL, out_cb, out_argc);
        JS_FreeValue(cctx, g);
        if (r > 0) return r;                          /* parked on the page's beforeunload listeners */
        cb_result = JS_UNDEFINED;                     /* the fire consumed it */
        /* STEP 6's CONJUNCTION — the unload prompt. Four of its five parts are decided here and the fifth is
           the user agent's own judgement ("showing an unload prompt is unlikely to be annoying, deceptive, or
           pointless"), which is not reached while an earlier part answers false.
           THE FIRST TWO ARE DECIDED HERE AND THE THIRD IS A QUESTION, which is why it is a stage below rather
           than a third `&&`. §6.4.1's sticky activation is a comparison against this Window's own last
           activation timestamp, and that timestamp is UNKNOWN EXTERNAL STATE for a Window this engine has
           dispatched no trusted input event into (core/html/user_activation.h): both answers are feasible, so
           the question FORKS and only one of the two worlds reaches the prompt. Written as one conjunction it
           would have been a C `if` over a value the solver had not decided — the arm-picking this whole
           mechanism exists to prevent — and the fire above would have been re-run on every re-entry, because a
           machine may have exactly one request outstanding and this stage already spends it on the dispatch. */
        if (!(unload_check_state(ctx, proxy) & WP_PROMPT_SHOWN)          /* unloadPromptShown is false */
            && before_unload_event_asks_to_cancel(cctx, s->ev)          /* the event's own two-part answer */
            && !document_sandboxes_modals(cctx))
            STEP_GOTO(s->hdr.stage, BU_PROMPT, &s->fphase, &s->ua_phase, NULL);
    }
    if (s->hdr.stage == BU_PROMPT) {
        bool sticky = false;
        int r;

        DCHECK(cctx != NULL, "§7.4.2.4 step 6 resumed at the sticky-activation conjunct with no realm to ask "
                             "it of — the stage is only ever set inside the branch that has one");
        r = user_activation_sticky_run(cctx, &s->hdr, &s->ua_phase, &sticky);
        if (r) return r;
        /* The fifth conjunct, the user agent's judgement, is Chrome's: it prompts wherever the other four hold. */
        if (sticky)
            STEP_GOTO(s->hdr.stage, unload_prompt_asks_person() ? BU_ASK : BU_VICTIM, &s->fphase, &s->ua_phase,
                      NULL);
    }
    if (s->hdr.stage == BU_ASK) {
        JSValue confirmed;
        int completion = ENGINE_COMPLETION_NORMAL;
        bool yes;

        /* The person answers: the zone draws the prompt for the person's world and answers the rendezvous with
           whether the person confirmed, and answers the trunk's with the same answer once the person's world
           stated it. A declined ask is one no person confirmed. */
        if (s->req == 0) {
            s->req = engine_host_request(ctx, "unload.prompt");
            return JS_STEP_YIELD;
        }
        if (!engine_host_answered(s->req, NULL)) return JS_STEP_YIELD;
        confirmed = engine_host_take(ctx, s->req, &completion);
        s->req = 0;
        DCHECKF(completion == ENGINE_COMPLETION_DECLINED || JS_IsBool(confirmed),
                "the zone answered the unload prompt with completion %d and no boolean", completion);
        yes = completion == ENGINE_COMPLETION_NORMAL && JS_ToBool(ctx, confirmed);
        JS_FreeValue(ctx, confirmed);
        if (completion == ENGINE_COMPLETION_NORMAL)
            act_record(flow_running(), cctx, "person", "unload-prompt", NULL, "window",
                       yes ? "{\"confirmed\":true}" : "{\"confirmed\":false}");
        unload_check_record(ctx, proxy, WP_PROMPT_SHOWN | (yes ? 0 : WP_PROMPT_CANCELED));
    }
    if (s->hdr.stage == BU_VICTIM) {
        bool yes = false;
        int r = unload_prompt_victim_run(cctx, &s->hdr, &s->over, &yes);

        if (r) return r;
        unload_check_record(ctx, proxy, WP_PROMPT_SHOWN | (yes ? 0 : WP_PROMPT_CANCELED));
    }
    DCHECK(s->hdr.stage == BU_FIRE || s->hdr.stage == BU_PROMPT || s->hdr.stage == BU_ASK || s->hdr.stage == BU_VICTIM,
           "§7.4.2.4's beforeunload task resumed at a stage it does not have");
    JS_FreeValue(ctx, cb_result);
    subtree_report(ctx, proxy, LC_BEFOREUNLOAD, after);
    return JS_STEP_DONE;
}

static void js_beforeunload_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    BeforeUnloadState *s = st;
    int k;

    v->val(ctx, &s->ev);
    v->val(ctx, &s->over);
    STEP_CB_FOREACH(s->cb, k) v->val(ctx, &s->cb[k]);
}

/* Whether the top-level traversable `proxy`'s navigable belongs to is closing (§7.3.1.6's is closing). */
static bool traversable_closing(JSContext *ctx, JSValueConst proxy)
{
    JSValue top = window_proxy_top_navigable(ctx, proxy);
    bool closing = window_proxy_is(top) && window_proxy_closing(top);

    JS_FreeValue(ctx, top);
    return closing;
}

/* HTML §7.5.9 step 10.2's fire of `ev`, a pagehide page transition event, at `cctx`'s relevant global object with
   the legacy target override flag set (§7.2.7.6), so a handler's `e.target` is the Document. JS_STEP_CALL while
   the listeners run, 0 once fired; `in` is consumed. */
static int pagehide_fire_run(JSContext *cctx, uint8_t *phase, JSValue *cb, int cb_cap, JSValueConst ev, JSValue in,
                             JSValue **out_cb, int *out_argc)
{
    JSValue g = JS_GetGlobalObject(cctx);
    int r = event_target_fire_run(cctx, phase, cb, cb_cap, g, ev, document_object(cctx), in, NULL, out_cb,
                                  out_argc);

    JS_FreeValue(cctx, g);
    return r;
}

/* HTML §6.2's update the visibility state to "hidden" for `cctx`'s document: the event its last step fires,
   owned, or JS_UNDEFINED when the state already was hidden (step 1). */
static JSValue hide_event(JSContext *cctx)
{
    return page_visibility_set(cctx, true) ? event_new(cctx, "visibilitychange", /*bubbles*/ true, false)
                                           : JS_UNDEFINED;
}

/* §6.2's last step: fire `*ev` (owned, released once fired) at `cctx`'s Document. JS_STEP_CALL while the listeners
   run, 0 once fired or when `*ev` is undefined; `*in` is handed to the fire. */
static int hide_fire_run(JSContext *cctx, uint8_t *phase, JSValue *cb, int cb_cap, JSValue *ev, JSValue *in,
                         JSValue **out_cb, int *out_argc)
{
    int r;

    if (JS_IsUndefined(*ev)) return 0;
    r = event_target_fire_run(cctx, phase, cb, cb_cap, document_object(cctx), *ev, JS_UNDEFINED, *in, NULL,
                              out_cb, out_argc);
    *in = JS_UNDEFINED;
    if (r > 0) return r;
    JS_FreeValue(cctx, *ev);
    *ev = JS_UNDEFINED;
    return 0;
}

static int js_unload_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    UnloadState *s = st;
    JSValueConst proxy = step_arg(&s->hdr, 0);
    JSContext *cctx = active_realm(ctx, proxy);
    int after = step_after(&s->hdr), k, r;

    DCHECK(window_proxy_is(proxy), "§7.5.9's unload task was given something that is not a WindowProxy");
    if (s->hdr.stage == UNLOAD_ENTER) {
        s->ev = s->vis = JS_UNDEFINED;
        STEP_CB_FOREACH(s->cb, k) s->cb[k] = JS_UNDEFINED;
        s->fphase = 0;
        s->showing = 0;
        STEP_GOTO(s->hdr.stage, UNLOAD_HIDE_FIRST, &s->fphase, NULL);
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        /* STEPS 9 AND 10: salvageable becomes false (see UNLOAD_SALVAGEABLE), and then — only if the document
           was ever shown — page showing becomes false and a pagehide is fired with that salvageable state.
           The two writes are here, before the fire, because step 10.1 precedes step 10.2 and a listener that
           closes another window must not find this document still showing. */
        if (cctx && document_page_showing(cctx)) {
            s->showing = 1;
            document_page_showing_set(cctx, false);                                    /* step 10.1 */
            s->ev = page_transition_event_new(cctx, "pagehide", UNLOAD_SALVAGEABLE);   /* step 10.2's event */
            /* Chrome 155 hides a window it closes before it unloads the window's documents: `close()` on a popup
               fired beforeunload, visibilitychange (hidden), then pagehide reading "hidden" (the lane measurement
               in the commit), where step 10.3 comes after step 10.2. */
            if (traversable_closing(ctx, proxy))
                s->vis = hide_event(cctx);
        }
    }
    if (s->hdr.stage == UNLOAD_HIDE_FIRST) {
        if ((r = hide_fire_run(cctx, &s->fphase, STEP_CB(s->cb), &s->vis, &cb_result, out_cb, out_argc)) > 0)
            return r;
        STEP_GOTO(s->hdr.stage, UNLOAD_PAGEHIDE, &s->fphase, NULL);
    }
    if (s->hdr.stage == UNLOAD_PAGEHIDE) {
        if (!JS_IsUndefined(s->ev)) {
            r = pagehide_fire_run(cctx, &s->fphase, STEP_CB(s->cb), s->ev, cb_result, out_cb, out_argc);
            if (r > 0) return r;                      /* parked on the page's pagehide listeners */
            cb_result = JS_UNDEFINED;
            JS_FreeValue(cctx, s->ev);
            s->ev = JS_UNDEFINED;
        }
        /* STEP 10.3, INSIDE step 10's branch: update the visibility state of oldDocument to "hidden", which fires
           `visibilitychange` at the Document when it was not hidden already. A document that was never showing
           never had a visibility state a page could have observed changing.
           STEP 12 IS NOT RUN, following Chrome 155: no `unload` event fired on a typed navigation (back/forward
           cache on or off), on an iframe's removal or on a popup's close, in the measurement the commit
           records, where step 12 fires one at every document whose salvageable state is false. */
        if (s->showing && cctx)
            s->vis = hide_event(cctx);
        STEP_GOTO(s->hdr.stage, UNLOAD_HIDE, &s->fphase, NULL);
    }
    if (s->hdr.stage == UNLOAD_HIDE) {
        if ((r = hide_fire_run(cctx, &s->fphase, STEP_CB(s->cb), &s->vis, &cb_result, out_cb, out_argc)) > 0)
            return r;
        STEP_GOTO(s->hdr.stage, UNLOAD_CLEANUP, &s->fphase, NULL);
        /* The flow is offered to the scheduler here rather than carried into the cleanup: the listeners that
           just ran are exactly when a sibling flow is most likely to have overtaken this one. */
        JS_FreeValue(ctx, cb_result);
        return JS_STEP_YIELD;
    }
    if (s->hdr.stage == UNLOAD_CLEANUP) {
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        /* Step 18's unloading document cleanup steps: the shared body, which §7.5.10's destroy reaches at its own
           step 4. What it does and why three of its four sets are empty is stated there, once. */
        if (cctx)
            unloading_document_cleanup_steps(cctx);
        STEP_GOTO(s->hdr.stage, UNLOAD_DESTROY, &s->fphase, &s->abort.fphase, NULL);
    }
    DCHECK(s->hdr.stage == UNLOAD_DESTROY, "§7.5.9's unload task resumed at a stage it does not have");
    /* STEP 20: salvageable is false, so the document is destroyed. The DESCENDANTS are already gone — each one
       ran this same body and destroyed itself at its own step 20 — so this is §7.5.10's single-document form
       and not its descendant form. */
    r = destroy_a_document_run(ctx, proxy, &s->abort, cb_result, out_cb, out_argc);
    if (r > 0) return r;                              /* parked on the abort's `readystatechange` listeners */
    if (r < 0) return JS_STEP_ABRUPT;
    subtree_report(ctx, proxy, LC_UNLOAD, after);
    return JS_STEP_DONE;
}

static void js_unload_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    UnloadState *s = st;
    int k;

    v->val(ctx, &s->ev);
    v->val(ctx, &s->vis);
    STEP_CB_FOREACH(s->cb, k) v->val(ctx, &s->cb[k]);
    document_abort_visit(ctx, &s->abort, v);
}

#define SELF_DESTROY_STAGES(X) \
    X(SELF_PAGEHIDE, "Chrome 155's pagehide at a document destroyed with no unload, as HTML §7.5.9 unload a " \
                     "document steps 10.1-10.2 fire it") \
    X(SELF_HIDE,     "Chrome 155's visibilitychange after it, as HTML §7.5.9 unload a document step 10.3 fires it") \
    X(SELF_DESTROY, "HTML §7.5.10 destroy a document and its descendants step 6 → destroy a Document, steps " \
                    "1-9, then report this destruction to the navigable that is waiting on it (step 5)")
enum { SELF_DESTROY_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const SELF_DESTROY_STEPS[] = { SELF_DESTROY_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    JSStepHdr hdr;            /* the navigable and the continuation it carries are the header's arguments */
    uint8_t   fphase;
    bool      started;        /* `ev` and `cb` are initialized (the block starts zeroed) */
    JSValue   ev;             /* the pagehide, JS_UNDEFINED when none is due or once fired */
    JSValue   vis;            /* the visibilitychange, likewise */
    EventFireCb cb;
    DocumentAbortRun abort;   /* destroy a Document's step 2 */
} SelfDestroyState;

/* HTML §7.5.10 runs no unload for a document it destroys (an iframe's removal reaches it through destroy a child
   navigable). Chrome 155 fires pagehide (persisted false, visibility still "visible") and then visibilitychange
   (hidden) at a removed iframe's document, and no unload, in the measurement the commit records; a document a
   close already unloaded is no longer page showing and fires nothing here. */
static int js_self_destroy_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    SelfDestroyState *s = st;
    JSValueConst proxy = step_arg(&s->hdr, 0);
    JSContext *cctx = active_realm(ctx, proxy);
    int r, k;

    DCHECK(window_proxy_is(proxy), "the destroy job was given something that is not a WindowProxy");
    if (s->hdr.stage == SELF_PAGEHIDE) {
        if (!s->started) {
            s->started = true;
            s->ev = s->vis = JS_UNDEFINED;
            STEP_CB_FOREACH(s->cb, k) s->cb[k] = JS_UNDEFINED;
            if (cctx && document_page_showing(cctx)) {
                document_page_showing_set(cctx, false);
                s->ev = page_transition_event_new(cctx, "pagehide", UNLOAD_SALVAGEABLE);
            }
        }
        if (!JS_IsUndefined(s->ev)) {
            r = pagehide_fire_run(cctx, &s->fphase, STEP_CB(s->cb), s->ev, cb_result, out_cb, out_argc);
            if (r > 0) return r;                      /* parked on the page's pagehide listeners */
            cb_result = JS_UNDEFINED;
            JS_FreeValue(cctx, s->ev);
            s->ev = JS_UNDEFINED;
            s->vis = hide_event(cctx);
        }
        STEP_GOTO(s->hdr.stage, SELF_HIDE, &s->fphase, NULL);
    }
    if (s->hdr.stage == SELF_HIDE) {
        if ((r = hide_fire_run(cctx, &s->fphase, STEP_CB(s->cb), &s->vis, &cb_result, out_cb, out_argc)) > 0)
            return r;
        STEP_GOTO(s->hdr.stage, SELF_DESTROY, &s->fphase, &s->abort.fphase, NULL);
    }
    DCHECK(s->hdr.stage == SELF_DESTROY, "the destroy job resumed at a stage §7.5.10 does not have");
    r = destroy_a_document_run(ctx, proxy, &s->abort, cb_result, out_cb, out_argc);
    if (r > 0) return r;                              /* parked on the abort's `readystatechange` listeners */
    if (r < 0) return JS_STEP_ABRUPT;
    subtree_report(ctx, proxy, LC_DESTROY, step_after(&s->hdr));
    return JS_STEP_DONE;
}

static void js_self_destroy_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    SelfDestroyState *s = st;
    int k;

    if (s->started) {
        v->val(ctx, &s->ev);
        v->val(ctx, &s->vis);
        STEP_CB_FOREACH(s->cb, k) v->val(ctx, &s->cb[k]);
    }
    document_abort_visit(ctx, &s->abort, v);
}

/* ---- §7.3's DEFINITELY CLOSE, the task §7.2.2.1 step 6 queues -------------------------------------------------
 *
 * It is its OWN task and not a call, because §7.2.2.1 step 6 queues one — a page that calls `close()` and then
 * reads `closed` on the next line sees true (is closing was set synchronously) while its beforeunload listener
 * has not run yet, and collapsing the two would fire that listener one task early. */
#define CLOSE_STAGES(X) \
    X(CLOSE_DEFINITELY, "HTML §7.3 definitely close a top-level traversable steps 1-3 (the active document's " \
                        "inclusive descendant navigables, then check if unloading is canceled over them)")
enum { CLOSE_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const CLOSE_STEPS[] = { CLOSE_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    JSStepHdr hdr;
    /* The rendezvous of the cross-agent close, 0 until the record is sent; a POD the frame clone copies. */
    uint32_t req;
} CloseState;

/* One cross-agent ask as a sub-sequence of the caller's machine, which owns `*req` (0 until sent): sends `verb` with
   `operand` (NULL for none), parks until a peer timeline answers, and takes the answer. Answers JS_STEP_YIELD while
   parked and JS_STEP_DONE with the completion in `*completion`. Every verb asked this way returns nothing, so the
   answer is an acknowledgement and its value is not read. */
static int peer_ask_run(JSContext *ctx, uint32_t *req, JSValueConst proxy, const char *verb, const char *operand,
                        int *completion)
{
    JSValue ack;

    if (*req == 0) {
        *req = window_proxy_peer_request(ctx, proxy, verb, operand);
        return JS_STEP_YIELD;   /* park; siblings run until the peer answers */
    }
    if (!engine_host_answered(*req, NULL)) return JS_STEP_YIELD;
    *completion = ENGINE_COMPLETION_NORMAL;
    ack = engine_host_take(ctx, *req, completion);
    *req = 0;
    DCHECKF(*completion == ENGINE_COMPLETION_NORMAL || *completion == ENGINE_COMPLETION_DECLINED,
            "a peer answered `%s` with a throw — its program is a C body of this file (through remote_op.c) that "
            "completes normally on every path", verb);
    JS_FreeValue(ctx, ack);
    return JS_STEP_DONE;
}

static int js_close_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    CloseState *s = st;
    JSValueConst proxy = step_arg(&s->hdr, 0);

    (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);
    DCHECK(s->hdr.stage == CLOSE_DEFINITELY, "definitely close resumed at a stage §7.3 does not have");
    DCHECK(window_proxy_is_top_level(proxy),
           "§7.3's definitely close was given a navigable that is not a TOP-LEVEL traversable — §7.2.2.1 step "
           "2 returns for one, and a frame is closed by removing its container");

    /* Definitely close is written over the traversable's active document: its descendants' beforeunload and
       unload fire at that document's own listeners, and the destroy tears down its Window. When another agent
       holds that document, the steps run there: this task asks that agent to close the traversable
       (document_lifecycle_close_traversable, the peer's half) and parks until it answers. The answer is the
       peer's acknowledgement, since definitely close returns nothing; its value is not read. Is closing was
       set by §7.2.2.1 step 6.1 before this task was queued, and it is monotonic, so this agent's own reads of
       `closed` are already the standard's answer. */
    if (window_proxy_is_remote(proxy)) {
        int completion;

        /* A declined close (engine_host_declined) completes too: the algorithm returns nothing, so the absent
           answer of its type is the acknowledgement itself, and whether the peer closed is the peer's unknown. */
        return peer_ask_run(ctx, &s->req, proxy, "windowproxy.close", NULL, &completion);
    }

    /* STEPS 1-2: toUnload is the active document's INCLUSIVE DESCENDANT NAVIGABLES, and checking if unloading
       is canceled over that list is the beforeunload fan-out — the subtree rooted here, one task per document.
       STEP 3 is its continuation: when the whole subtree has answered, unload the document and its descendants
       with afterAllUnloads = destroy this traversable. */
    descend_enqueue(ctx, proxy, LC_BEFOREUNLOAD, LC_AFTER_UNLOAD);
    return JS_STEP_DONE;
}

static void js_close_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    (void)ctx; (void)st; (void)v;
}

/* ---- a subtree operation across agents ------------------------------------------------------------------------
 *
 * §7.5.9 step 4 and §7.5.10 step 4 queue each child's task "given childNavigable's active window", and §7.4.2.4
 * step 7 given the document's relevant global object, so for a child whose active document another agent holds
 * the task runs in that agent: this task asks it (PEER_VERB[op]), and the child's root reports back
 * (PEER_VERB[LC_OP_N + op]) when its whole subtree has finished, which runs the increment step here
 * (document_lifecycle_peer_reported).
 * Named residual. Not covered: this agent's other tasks while an ask is in flight; the ask parks the flow's task
 * until the peer's program has run, as every cross-agent ask here does. Next diff builds: an ask whose answer is
 * queued as a task, so the asking event loop keeps running. Absence shows as: a task of the asking document that
 * the event loop would run between the ask and its answer runs after the answer. */
#define PEER_ASK_STAGES(X) \
    X(PEER_ASK, "HTML §7.5.9 / §7.5.10 step 4, §7.4.2.4 step 7: the global task queued given a peer's active " \
                "window, asked of that peer; or that peer's increment step, reported back")
enum { PEER_ASK_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const PEER_ASK_STEPS[] = { PEER_ASK_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    JSStepHdr hdr;   /* the peer's navigable and the PEER_VERB index are the header's arguments */
    uint32_t req;    /* the ask's rendezvous, 0 until it is sent; a POD the frame clone copies */
} PeerAskState;

static int js_peer_ask_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    PeerAskState *s = st;
    JSValueConst proxy = step_arg(&s->hdr, 0), vv = step_arg(&s->hdr, 1), bv = step_arg(&s->hdr, 2);
    int verb, bits, completion, r;
    char operand[8];

    (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);
    DCHECK(s->hdr.stage == PEER_ASK, "a cross-agent subtree ask resumed at a stage it does not have");
    DCHECK(window_proxy_is(proxy) && window_proxy_is_remote(proxy),
           "a cross-agent subtree ask was queued about a navigable whose active document this agent holds");
    DCHECK(JS_IsNumber(vv), "a cross-agent subtree ask was queued without its verb");
    verb = JS_VALUE_GET_INT(vv);
    DCHECK(verb >= 0 && verb < 2 * LC_OP_N, "a cross-agent subtree ask names a verb PEER_VERB does not hold");
    DCHECK(JS_IsNumber(bv), "a cross-agent subtree ask was queued without its check's WP_PROMPT_* bits");
    bits = JS_VALUE_GET_INT(bv);
    DCHECK((bits & ~(WP_PROMPT_SHOWN | WP_PROMPT_CANCELED)) == 0 && (bits == 0 || verb % LC_OP_N == LC_BEFOREUNLOAD),
           "a cross-agent subtree ask carries WP_PROMPT_* bits its verb does not take");
    /* §7.4.2.4's two values cross with the check: the ask carries unloadPromptShown as this agent's tasks recorded
       it when the ask is sent, and the report the child subtree's (unloadPromptShown, canceled). */
    if (verb == LC_BEFOREUNLOAD)
        snprintf(operand, sizeof operand, "%d", (unload_check_state(ctx, proxy) & WP_PROMPT_SHOWN) != 0);
    else if (verb == LC_OP_N + LC_BEFOREUNLOAD)
        snprintf(operand, sizeof operand, "%d\t%d", (bits & WP_PROMPT_SHOWN) != 0, (bits & WP_PROMPT_CANCELED) != 0);
    r = peer_ask_run(ctx, &s->req, proxy, PEER_VERB[verb], verb % LC_OP_N == LC_BEFOREUNLOAD ? operand : NULL,
                     &completion);
    if (r != JS_STEP_DONE) return r;
    /* A declined ask reached no peer, so the operation never runs there and no report will come: the waiting walk
       is told the child finished, the one completion its wait can still reach. A declined report is the peer's
       to lose. */
    if (completion == ENGINE_COMPLETION_DECLINED && verb < LC_OP_N) {
        int after = window_proxy_peer_wait_take(ctx, proxy, verb);

        if (after >= 0) subtree_report(ctx, proxy, verb, after);
    }
    return JS_STEP_DONE;
}

static void js_peer_ask_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    (void)ctx; (void)st; (void)v;
}

/* ---- the declarations ---------------------------------------------------------------------------------------
 *
 * THREE DEFINITIONS OVER ONE FAN-OUT: the `arg` is the operation, and the labels are the section each one is
 * performing — so a flow parked in the middle of a subtree walk says which STANDARD's step it is parked at,
 * which one shared definition could not. */
static const JSTrampStepDef js_bu_descend_def = { sizeof(DescendState), js_descend_step, NULL,
                                                  LC_BEFOREUNLOAD, .visit = js_descend_visit,
                                                  .algorithm = "HTML §7.4.2.4 check if unloading is canceled",
                                                  .steps = BU_DESCEND_STEPS,
                                                  .host_steps = 1 /* minted only as a queued task's callee */ };
static const JSTrampStepDef js_unload_descend_def = { sizeof(DescendState), js_descend_step, NULL,
                                                      LC_UNLOAD, .visit = js_descend_visit,
                                                      .algorithm = "HTML §7.5.9 unload a document and its "
                                                                   "descendants, steps 2-5",
                                                      .steps = UNLOAD_DESCEND_STEPS,
                                                      .host_steps = 1 /* minted only as a queued task's callee */ };
static const JSTrampStepDef js_destroy_descend_def = { sizeof(DescendState), js_descend_step, NULL,
                                                       LC_DESTROY, .visit = js_descend_visit,
                                                       .algorithm = "HTML §7.5.10 destroy a document and its "
                                                                    "descendants, steps 2-5",
                                                       .steps = DESTROY_DESCEND_STEPS,
                                                       .host_steps = 1 /* minted only as a queued task's callee */ };
static const JSTrampStepDef js_beforeunload_def = { sizeof(BeforeUnloadState), js_beforeunload_step,
                                                    NULL, 0, .visit = js_beforeunload_visit,
                                                    .algorithm = "HTML §7.4.2.4 the steps to fire beforeunload",
                                                    .steps = BEFOREUNLOAD_STEPS,
                                                    .host_steps = 1 /* minted only as a queued task's callee */ };
static const JSTrampStepDef js_unload_def = { sizeof(UnloadState), js_unload_step, NULL, 0,
                                              .visit = js_unload_visit,
                                              .algorithm = "HTML §7.5.9 unload a document",
                                              .steps = UNLOAD_STEPS,
                                              .host_steps = 1 /* minted only as a queued task's callee */ };
static const JSTrampStepDef js_self_destroy_def = { sizeof(SelfDestroyState), js_self_destroy_step,
                                                    NULL, 0, .visit = js_self_destroy_visit,
                                                    .algorithm = "HTML §7.5.10 destroy a document and its "
                                                                 "descendants, step 6",
                                                    .steps = SELF_DESTROY_STEPS,
                                                    .host_steps = 1 /* minted only as a queued task's callee */ };
static const JSTrampStepDef js_peer_ask_def = { sizeof(PeerAskState), js_peer_ask_step, NULL, 0,
                                                .visit = js_peer_ask_visit,
                                                .algorithm = "HTML §7.5.9 / §7.5.10 / §7.4.2.4 a subtree operation "
                                                             "across agents",
                                                .steps = PEER_ASK_STEPS,
                                                .host_steps = 1 /* minted only as a queued task's callee */ };
static const JSTrampStepDef js_close_def = { sizeof(CloseState), js_close_step, NULL, 0,
                                             .visit = js_close_visit,
                                             .algorithm = "HTML §7.3 definitely close a top-level traversable",
                                             .steps = CLOSE_STEPS,
                                             .host_steps = 1 /* minted only as a queued task's callee */ };

/* The fan-out and the body for each operation, in the operation's own order — one table so that adding an
   operation is one row rather than three switches that can disagree about which body belongs to which walk. */
static const JSTrampStepDef *const LC_DESCEND_DEF[LC_OP_N] = {
    &js_bu_descend_def, &js_unload_descend_def, &js_destroy_descend_def
};
static const JSTrampStepDef *const LC_SELF_DEF[LC_OP_N] = {
    &js_beforeunload_def, &js_unload_def, &js_self_destroy_def
};
static const char *const LC_DESCEND_NAME[LC_OP_N] = {
    "checkIfUnloadingIsCanceled", "unloadDescendants", "destroyDescendants"
};
static const char *const LC_SELF_NAME[LC_OP_N] = { "fireBeforeunload", "unloadDocument", "destroyDocument" };
static int g_descend_stepid[LC_OP_N] = { -1, -1, -1 };
static int g_self_stepid[LC_OP_N] = { -1, -1, -1 };
static int g_close_stepid = -1;
static int g_peer_ask_stepid = -1;

/* The eight machines are the runtime's, registered with the agent (core/platform.c's `document_lifecycle` row)
   so no flow writes an id. */
void document_lifecycle_init(JSContext *ctx)
{
    JSRuntime *rt = JS_GetRuntime(ctx);

    DCHECK(g_close_stepid < 0, "document_lifecycle_init ran twice in one agent");
    for (int op = 0; op < LC_OP_N; op++) {
        g_descend_stepid[op] = JS_RegisterStepDef(rt, LC_DESCEND_DEF[op]);
        g_self_stepid[op] = JS_RegisterStepDef(rt, LC_SELF_DEF[op]);
        CHECK(g_descend_stepid[op] >= 0 && g_self_stepid[op] >= 0,
              "a document-lifecycle machine could not be registered with this runtime");
        agent_state_id("document_lifecycle", &g_descend_stepid[op], LC_DESCEND_NAME[op]);
        agent_state_id("document_lifecycle", &g_self_stepid[op], LC_SELF_NAME[op]);
    }
    g_close_stepid = JS_RegisterStepDef(rt, &js_close_def);
    CHECK(g_close_stepid >= 0, "§7.3's definitely-close machine could not be registered with this runtime");
    agent_state_id("document_lifecycle", &g_close_stepid, "§7.3's definitely-close machine");
    g_peer_ask_stepid = JS_RegisterStepDef(rt, &js_peer_ask_def);
    CHECK(g_peer_ask_stepid >= 0, "the cross-agent subtree ask machine could not be registered with this runtime");
    agent_state_id("document_lifecycle", &g_peer_ask_stepid, "the cross-agent subtree ask machine");
}

/* The ids index the runtime's step table, which goes with the agent. */
void document_lifecycle_free(void)
{
    agent_state_undo("document_lifecycle");
}

/* THEY ARE QUEUED ON THE TASK QUEUE, NOT THE MICROTASK QUEUE, because every one of these algorithms queues a
   GLOBAL TASK — §7.4.2.4, §7.5.9 and §7.5.10 on the navigation and traversal task source, §7.2.2.1 step 6 on
   the DOM manipulation task source. This engine has one task queue, so what the source decides (the order two
   sources are drained in) is not modelled; what the MICROTASK/task split decides is, and it is the whole reason
   `closed` needed splitting. What a removal changes SYNCHRONOUSLY is the container's slot, so
   `frame.contentWindow` is null on the next line; what it changes LATER is the destroyed document's browsing
   context, which is the other half of the getter. A single byte written at the removal collapsed those two
   times into one and reported a destruction that had not happened — while the document it claimed to have
   destroyed was still there, still scheduled, and still entangled. */
/* `src` IS §8.1.7.1's TASK SOURCE, AND IT IS A PARAMETER BECAUSE THE PARAGRAPH ABOVE NAMES TWO. The subtree
   operations are §7.4.2.4, §7.5.9 and §7.5.10's, on the navigation and traversal task source; §7.2.2.1's
   definitely-close is on the DOM manipulation one. A constant here would state one of those for both, which is
   the two-sources-one-answer shape this whole declaration exists to make impossible. */
static void enqueue_job(JSContext *ctx, JSValueConst proxy, int stepid, const char *nm, int after, TaskSource src)
{
    JSValueConst argv[2];
    JSValue fn, cont;

    DCHECKF(stepid >= 0, "the document-lifecycle job `%s` was queued before document_lifecycle_init", nm);
    fn = JS_NewCFunction2(ctx, NULL, nm, 2, JS_CFUNC_step, stepid);
    CHECK(!JS_IsException(fn), "a document-lifecycle job's callee could not be allocated");
    cont = JS_NewInt32(ctx, after);
    argv[0] = proxy;
    argv[1] = cont;
    JS_EnqueueCallTask(ctx, fn, 2, argv, src);
    JS_FreeValue(ctx, cont);
    JS_FreeValue(ctx, fn);
}

static void descend_enqueue(JSContext *ctx, JSValueConst proxy, int op, int after)
{
    DCHECK(op >= 0 && op < LC_OP_N, "a subtree operation this file does not name was started");
    /* A NAVIGABLE WHOSE DOCUMENT IS ALREADY DESTROYED IS NOT OPERATED ON AGAIN, AND THAT IS THIS ENGINE'S
       INVARIANT RATHER THAN A STEP OF ANY STANDARD. Removing an ancestor of an already-removed frame would queue
       a second walk of the same subtree, and the second walk's report would decrement a count the first had
       already emptied — which runs a parent's body while siblings are still live. §7.4.2.4 and §7.5.9 also have
       no active document here to fire at or to unload.
       IT USED TO CITE §7.5.10 FOR IT, and that citation was worse than none: "§7.5.10's descendant form opens by
       asking whether the document is fully active" is TRUE, and its answer for a document that is not is step
       1's three substeps — pick a blocking reason, make the document unsalvageable, build not restored reasons —
       after which the algorithm CONTINUES into the child walk and the destruction. There is no return there to
       be the one taken here. A number that names a real step which says something else reads as authority and
       sends the next reader to check the wrong thing. */
    if (window_proxy_destroyed(proxy)) return;
    /* A navigable whose active document another agent holds is operated on there: its listeners, ports and child
       navigables are in that agent's heap. The walk's continuation stays here (window_proxy.h's peer wait). */
    if (window_proxy_is_remote(proxy)) {
        if (op == LC_BEFOREUNLOAD) window_proxy_unload_prompt_set(ctx, proxy, 0);   /* as js_descend_step's take */
        window_proxy_peer_wait_set(ctx, proxy, op, after);
        peer_ask_enqueue(ctx, proxy, op, 0);
        return;
    }
    enqueue_job(ctx, proxy, g_descend_stepid[op], LC_DESCEND_NAME[op], after,
                TASK_SOURCE_NAVIGATION_AND_TRAVERSAL);   /* §7.4.2.4, §7.5.9, §7.5.10 */
}

/* The ask or report `verb` (a PEER_VERB index) about `proxy`, carrying a report's WP_PROMPT_* `bits`. */
static void peer_ask_enqueue(JSContext *ctx, JSValueConst proxy, int verb, int bits)
{
    JSValueConst argv[3];
    JSValue fn, v, b;

    DCHECK(g_peer_ask_stepid >= 0, "a cross-agent subtree ask was queued before document_lifecycle_init");
    fn = JS_NewCFunction2(ctx, NULL, verb < LC_OP_N ? "askPeer" : "reportToPeer", 3, JS_CFUNC_step, g_peer_ask_stepid);
    CHECK(!JS_IsException(fn), "a cross-agent subtree ask's callee could not be allocated");
    v = JS_NewInt32(ctx, verb);
    b = JS_NewInt32(ctx, bits);
    argv[0] = proxy;
    argv[1] = v;
    argv[2] = b;
    JS_EnqueueCallTask(ctx, fn, 3, argv, TASK_SOURCE_NAVIGATION_AND_TRAVERSAL);   /* §7.4.2.4, §7.5.9, §7.5.10 */
    JS_FreeValue(ctx, fn);
}

static void self_enqueue(JSContext *ctx, JSValueConst proxy, int op, int after)
{
    DCHECK(op >= 0 && op < LC_OP_N, "a subtree operation this file does not name reached its per-document body");
    enqueue_job(ctx, proxy, g_self_stepid[op], LC_SELF_NAME[op], after,
                TASK_SOURCE_NAVIGATION_AND_TRAVERSAL);   /* §7.4.2.4, §7.5.9, §7.5.10 */
}

/* ---- §7.3's DESTROY A TOP-LEVEL TRAVERSABLE ------------------------------------------------------------------
 *
 * STEP 2 IS A WALK OF THE SESSION HISTORY ENTRIES, and this engine holds exactly one per navigable — its
 * active document's. window_proxy_navigate REPLACES the active document rather than appending an entry, so
 * there is no second entry holding a second document to destroy, and the walk over the entries this engine has
 * IS the destruction of the active document and its descendants.
 *
 * STEPS 1 AND 3 are §7.3.2.3's remove-a-browsing-context: take the browsing context out of its group's set,
 * and drop the group when its set empties. This engine has no browsing context group OBJECT — an instance is
 * an origin-keyed agent cluster, which is the heap boundary rather than the group — and the one consequence a
 * page can read is that the navigable's browsing context becomes null, which is §7.5.10 step 6 and is written
 * by the destruction step 2 just queued.
 *
 * STEPS 4 AND 5 remove the traversable from the user interface and from the user agent's top-level traversable
 * set. There is no user interface, and the set is the browser's own list of tabs, which one WASM instance per
 * document does not hold. STEP 6 is WebDriver BiDi. */
static void destroy_a_top_level_traversable(JSContext *ctx, JSValueConst proxy)
{
    DCHECK(window_proxy_is_top_level(proxy),
           "§7.3's destroy a top-level traversable was given a navigable that is not one");
    descend_enqueue(ctx, proxy, LC_DESTROY, LC_AFTER_NONE);   /* step 2 */
}

/* ---- §7.2.2.1's close() --------------------------------------------------------------------------------------
 *
 * §7.2.2.1 step 6's THREE CONJUNCTS, each decided from what this engine models. */

/* "thisTraversable is SCRIPT-CLOSABLE": a top-level traversable, and either its "is created by web content" is
   true or its session history entries's size is 1. BOTH DISJUNCTS ARE NOW REAL, and the second one stopped
   being universally true the moment §7.4.1's entries existed: this used to answer `true` unconditionally
   because "this engine keeps none — window_proxy_navigate replaces the active document rather than appending an
   entry — so every navigable has exactly the one entry its active document is in", and one `history.pushState`
   makes that two. A traversable that has routed once would then have been un-closable, which is a page that
   calls `w.close()` and watches nothing happen.
   THE ORDER IS THE STANDARD'S DISJUNCTION AND IT MATTERS HERE: `is created by web content` is answered from the
   navigable itself, so a popup a page opened stays closable however long its history grows, and only the
   navigable the instance STARTED in — which the host loaded, not web content — falls through to counting. */
static bool traversable_is_script_closable(JSContext *ctx, JSValueConst proxy)
{
    JSContext *tctx;

    DCHECK(window_proxy_is_top_level(proxy),
           "script-closable was asked of a navigable that is not a top-level traversable — §7.2.2.1 step 2 has "
           "already returned for one");
    if (window_proxy_created_by_web_content(proxy)) return true;
    /* AN UNMATERIALIZED NAVIGABLE HAS EXACTLY ONE ENTRY, and that is the computed answer rather than a skip:
       it holds the initial about:blank Document §7.4 created it with, nothing has ever run in it, so nothing
       has pushed. Asking for its realm would BUILD one — materializing a document in order to close it, which
       is active_realm's deferral running backwards. */
    tctx = active_realm(ctx, proxy);
    if (!tctx) return true;
    return session_history_length(tctx) == 1;
}

/* §7.2.2.1 close(), its stages: steps 1-6, and step 6's third conjunct when §7.4.2.4 asks for the source
   snapshot params' has transient activation. */
#define WINDOW_CLOSE_STAGES(X) \
    X(WINDOW_CLOSE_RUN = IDL_STEP_FIRST, "HTML §7.2.2.1 Opening and closing windows — close() steps 1-6") \
    X(WINDOW_CLOSE_ACTIVATION, \
      "HTML §7.4.2.4 Preventing navigation's allowed by sandboxing to navigate, steps 3.2-3.3, for close() step " \
      "6's third conjunct — does the source snapshot params' has transient activation hold (§6.4.1)")
enum { WINDOW_CLOSE_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const WINDOW_CLOSE_STEPS[] = { WINDOW_CLOSE_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    uint8_t ua_phase;   /* user_activation_transient_run's sub-sequence */
} WindowCloseState;

/* Steps 6.1-6.2, once step 6's conjunction holds. */
static void close_definitely(JSContext *ctx, JSValueConst proxy)
{
    window_proxy_set_closing(ctx, proxy);                                 /* step 6.1 */
    /* STEP 6.2: queue a task to DEFINITELY CLOSE — never a call, so the page's own line after `close()` runs
       first and reads the `closed` step 6.1 just made true. */
    enqueue_job(ctx, proxy, g_close_stepid, "definitelyClose", LC_AFTER_NONE,
                TASK_SOURCE_DOM_MANIPULATION);   /* §7.2.2.1 step 6.2 */
}

static int js_window_close_step(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                                JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    WindowCloseState *s = st;
    /* STEP 1: thisTraversable is this's navigable; both spellings' receivers name it (§3.7.7's receiver
       sentence: a detached `close` closes the incumbent realm's own navigable). */
    JSValueConst proxy = window_proxy_this_navigable(ctx, hdr->this_val);
    bool activated = false;
    int rc;

    (void)argc; (void)argv; (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);
    *presult = JS_UNDEFINED;
    if (JS_IsUninitialized(proxy)) return JS_STEP_ABRUPT;   /* §3.7.7's TypeError, already thrown */
    DCHECK(hdr->stage == WINDOW_CLOSE_RUN || hdr->stage == WINDOW_CLOSE_ACTIVATION,
           "close() resumed at a stage WINDOW_CLOSE_STAGES does not name");
    if (hdr->stage == WINDOW_CLOSE_RUN) {
        if (!window_proxy_is_top_level(proxy)) return JS_STEP_DONE;                  /* step 2 */
        if (window_proxy_closing(proxy)) return JS_STEP_DONE;                        /* step 3 */
        /* STEPS 4-5 bind the browsing context and snapshot the source snapshot params; both are operands of the
           conjunction below, which reads the state they name directly. */
        if (!traversable_is_script_closable(ctx, proxy)) return JS_STEP_DONE;        /* step 6, conjunct 1 */
        if (!window_proxy_familiar_with(ctx, proxy)) return JS_STEP_DONE;            /* step 6, conjunct 2 */
        switch (navigation_sandboxing_allowed(ctx, proxy)) {                         /* step 6, conjunct 3 */
        case NAVIGATION_SANDBOXING_DISALLOWED:
            return JS_STEP_DONE;
        case NAVIGATION_SANDBOXING_ALLOWED:
            close_definitely(ctx, proxy);
            return JS_STEP_DONE;
        case NAVIGATION_SANDBOXING_ASK_ACTIVATION:
            STEP_GOTO(hdr->stage, WINDOW_CLOSE_ACTIVATION, &s->ua_phase, NULL);
            break;
        }
    }
    rc = user_activation_transient_run(ctx, hdr, &s->ua_phase, &activated);
    if (rc) return rc;
    if (navigation_sandboxing_allowed_given_activation(ctx, activated)) close_definitely(ctx, proxy);
    return JS_STEP_DONE;
}

/* The state owns no value: its one byte is the activation read's cursor. */
static void window_close_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    (void)ctx; (void)st; (void)v;
}

const IdlStepDecl DOCUMENT_LIFECYCLE_CLOSE_DECL = { js_window_close_step, sizeof(WindowCloseState),
                                                    window_close_visit, NULL, "HTML §7.2.2.1 close()",
                                                    WINDOW_CLOSE_STEPS };

void document_lifecycle_close_traversable(JSContext *ctx)
{
    JSValueConst proxy = document_window_proxy(ctx);

    DCHECK(window_proxy_is(proxy),
           "a peer's close reached a realm whose global is not a navigable's WindowProxy");
    /* The record is another instance's text, so a navigable this agent holds as nested is refused with
       §7.2.2.1 step 2's return rather than asserted: the asker's copy and this one disagree. */
    if (!window_proxy_is_top_level(proxy)) return;
    if (window_proxy_closing(proxy)) return;      /* §7.3.1.6 close a top-level traversable, step 1 */
    window_proxy_set_closing(ctx, proxy);         /* the asker's §7.2.2.1 step 6.1, on this agent's record */
    descend_enqueue(ctx, proxy, LC_BEFOREUNLOAD, LC_AFTER_UNLOAD);   /* step 2: definitely close, steps 1-3 */
}

/* The person's request to close the browser goes through this agent's top-level traversables in turn, as Chromium's
   quit asks each browser window and each window each tab (BrowserCloseManager::TryToCloseBrowsers), each its own
   §7.4.2.4 check: the one after `done` (undefined to begin) not closing is checked next. A canceled check ends the
   quit, and so does the last one's end; the person's world states the outcome (`quit.checked`), and a world
   re-executing it states nothing, as LC_AFTER_STATE_CHECKED. */
static void quit_check_next(JSContext *ctx, JSValueConst done)
{
    int n = window_proxy_hosted_top_levels(NULL, 0), i = 0;
    bool canceled = !JS_IsUndefined(done) && (window_proxy_unload_prompt(done) & WP_PROMPT_CANCELED);
    JSValue *held = malloc(sizeof *held * (size_t)(n ? n : 1)), next = JS_UNDEFINED;

    CHECK(held != NULL, "OOM listing the top-level traversables the person's quit checks");
    CHECK(window_proxy_hosted_top_levels(held, n) == n, "the hosted top-level traversables changed between two "
                                                        "reads with nothing run between them");
    if (!JS_IsUndefined(done)) {
        while (i < n && JS_VALUE_GET_PTR(held[i]) != JS_VALUE_GET_PTR(done)) i++;
        DCHECK(i < n, "a top-level traversable's quit check ended at a traversable this agent no longer hosts — its "
                      "own last task reports, so it is hosted when the report runs");
        i++;
    }
    for (; !canceled && i < n && JS_IsUndefined(next); i++)
        if (!window_proxy_closing(held[i])) next = JS_DupValue(ctx, held[i]);
    free(held);
    if (!JS_IsUndefined(next)) {
        JSContext *realm = active_realm(ctx, next);

        descend_enqueue(realm ? realm : ctx, next, LC_BEFOREUNLOAD, LC_AFTER_QUIT_CHECKED);
        JS_FreeValue(ctx, next);
        return;
    }
    if (!engine_session_forks())
        engine_host_notify(ctx, canceled ? "quit.checked\tcanceled-by-beforeunload" : "quit.checked\tcontinue");
}

void document_lifecycle_check_unload_for_quit(JSContext *ctx)
{
    quit_check_next(ctx, JS_UNDEFINED);
}

void document_lifecycle_close_top_levels(JSContext *ctx)
{
    int n = window_proxy_hosted_top_levels(NULL, 0), i;
    JSValue *held;

    if (n == 0) return;
    held = malloc(sizeof *held * (size_t)n);
    CHECK(held != NULL, "OOM listing the top-level traversables the person's close closes");
    CHECK(window_proxy_hosted_top_levels(held, n) == n, "the hosted top-level traversables changed between two "
                                                        "reads with nothing run between them");
    /* Owned for the walk, since queueing allocates. A traversable whose document is not materialized has no realm
       to queue in and is queued in `ctx`, its agent's. */
    for (i = 0; i < n; i++) held[i] = JS_DupValue(ctx, held[i]);
    for (i = 0; i < n; i++) {
        JSContext *realm = active_realm(ctx, held[i]);

        /* close a top-level traversable, step 1; then definitely close's step 3, its step 2 having run as the quit's
           check (document_lifecycle_check_unload_for_quit), as Chromium closes its windows once every check passed. */
        if (!window_proxy_closing(held[i]))
            descend_enqueue(realm ? realm : ctx, held[i], LC_UNLOAD, LC_AFTER_DESTROY_TRAVERSABLE);
        JS_FreeValue(ctx, held[i]);
    }
    free(held);
}

void document_lifecycle_destroy_child(JSContext *ctx, JSValueConst proxy)
{
    DCHECK(window_proxy_is(proxy),
           "§7.3.1.6's destroy-a-child-navigable step 5 was asked to destroy the active document of something "
           "that is not a navigable's WindowProxy");
    descend_enqueue(ctx, proxy, LC_DESTROY, LC_AFTER_NONE);
}

/* ---- §7.4.6.1's DEACTIVATE A DOCUMENT FOR A CROSS-DOCUMENT NAVIGATION ----------------------------------------
 *
 * See the header for why this is not §7.3.1.6's entry and why it carries no `pageswap` and no `beforeunload`. What
 * is left of §7.4.6.1 is the line §7.3's definitely close reaches at its step 3, unload the document and its
 * descendants, given afterPotentialUnloads. */
void document_lifecycle_unload_replaced(JSContext *ctx)
{
    /* THE NAVIGABLE IS ASKED OF THE REALM, WHICH IS WHY THERE IS NO LONGER A PAIR TO ASSERT AGREES. §7.5.9
       "Unloading documents"' unload-a-document-and-its-descendants step 6 queues its global task on
       `document`'s relevant global object, and every step of the body below reads the SAME document back
       through active_realm — so a realm and a proxy passed separately were one fact spelled twice, and the
       only thing an assert over them could catch was a caller contradicting itself. Derived here, the state
       that assert existed for is not representable. */
    JSValueConst proxy = document_window_proxy(ctx);

    DCHECK(window_proxy_is(proxy),
           "§7.4.6.1's deactivate a document for a cross-document navigation was given a realm with no "
           "navigable — §7.5.9 step 6 queues this operation on the OUTGOING document's own relevant global "
           "object, so a realm whose global is not a navigable's WindowProxy is not a document any navigation "
           "can have replaced");
    /* Asserted here and skipped in descend_enqueue: there a destroyed navigable is a frame removed inside an
       ancestor's teardown, and here no navigation can have replaced a Document already destroyed. */
    DCHECK(!window_proxy_destroyed(proxy),
           "a navigation replaced a Document this navigable had already destroyed — the person leaves a presented "
           "document once, so this is a second leave or a leave of the wrong document; unloading again would "
           "enqueue a walk over a subtree that is gone");
    descend_enqueue(ctx, proxy, LC_UNLOAD, LC_AFTER_DEACTIVATED);
}

void document_lifecycle_check_unload_for_navigation(JSContext *ctx)
{
    JSValueConst proxy = document_window_proxy(ctx);

    DCHECK(window_proxy_is_top_level(proxy) && !window_proxy_destroyed(proxy),
           "the person's navigation was checked in a realm whose navigable is not a live top-level traversable — the "
           "zone hands it to the instance presenting the window's traversable, whose leave has not run");
    descend_enqueue(ctx, proxy, LC_BEFOREUNLOAD, LC_AFTER_STATE_CHECKED);
}

void document_lifecycle_peer_subtree(JSContext *ctx, int op, int bits)
{
    JSValueConst proxy = document_window_proxy(ctx);

    DCHECK(op >= 0 && op < LC_OP_N, "a peer's subtree operation names an operation this file does not");
    DCHECK(window_proxy_is(proxy), "a peer's subtree operation reached a realm whose global is not a navigable's");
    /* The record is another instance's text: only the agent holding this navigable's container queues its
       operation, and a destroyed navigable has no active document to operate on. */
    if (!window_proxy_parent_is_peer(proxy) || window_proxy_destroyed(proxy)) return;
    DCHECK((bits & ~WP_PROMPT_SHOWN) == 0 && (bits == 0 || op == LC_BEFOREUNLOAD),
           "a peer's subtree operation carries WP_PROMPT_* bits other than a check's unloadPromptShown — remote_op.c "
           "reads them off the record's operand");
    if (op == LC_BEFOREUNLOAD) window_proxy_unload_prompt_set(ctx, proxy, bits);   /* the walk's take keeps it */
    descend_enqueue(ctx, proxy, op, LC_AFTER_REPORT_PEER);
}

void document_lifecycle_peer_reported(JSContext *ctx, int op, const char *asker_world, int bits)
{
    WorldId w;
    const WorldId *anc;
    JSValue kid;
    int after = -1;

    DCHECK(op >= 0 && op < LC_OP_N, "a peer's subtree report names an operation this file does not");
    DCHECK((bits & ~(WP_PROMPT_SHOWN | WP_PROMPT_CANCELED)) == 0 && (bits == 0 || op == LC_BEFOREUNLOAD),
           "a peer's subtree report carries WP_PROMPT_* bits its operation does not take — remote_op.c reads them "
           "off the record's operands");
    (void)world_parse(asker_world, &w, &anc, NULL);
    /* Refused unless the reporting document is the active document of a peer's navigable nested in this document's
       navigable, with this operation asked of it: the record is another instance's text. */
    kid = window_proxy_remote_child(ctx, w.doc);
    if (!JS_IsUndefined(kid)) after = window_proxy_peer_wait_take(ctx, kid, op);
    /* §7.4.2.4 step 7's task's two writes, for the child's whole subtree, before its increment of completedTasks. */
    if (after >= 0 && op == LC_BEFOREUNLOAD) unload_check_record(ctx, kid, bits);
    if (after >= 0) subtree_report(ctx, kid, op, after);
    JS_FreeValue(ctx, kid);
}
