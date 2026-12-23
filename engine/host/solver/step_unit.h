/* WHERE A SCHEDULER STEP ENDED — the arm of flow_step a member last returned through, as a NAMED value.
 *
 * THE DEFECT THIS ENDS. flow_step has two dozen exits and it named the one it took in a file-scope
 * `const char *g_step_unit`, assigned a free-form string literal at each arm. That value had exactly two
 * readers and both were inside DFAILF MESSAGE BODIES — so the fact reached a person only on the runs that
 * ABORTED, and never on the runs a person compares. It is CLAUDE.md's computed-writer-with-no-reader defect
 * (the mirror of a defaulted field, and harder to see because the value is real), and what it cost is one
 * silence covering arms that take OPPOSITE work: a frontier looping in `queue-rendering-opportunity` or
 * `fire-due-timer` has unbounded periodic work and is a fidelity gap or a regression; one sitting in
 * `start-a-classic-program`/`resume-program` legitimately holds more script than it used to; one in the orphan
 * arms is seeding drives; one at `await-owed-reply` is parked on the host; one at `await-a-refused-request`
 * is parked on nothing the host can do at all and is asking for a per-origin widening rather than for code.
 * Those are five different diffs, and "no flow finished across the window" was the whole of what the gate
 * could say about which — and the last two are the sharpest case this file has, because they leave flow_step
 * through ONE arm under ONE verdict and the work they name is in two different zones.
 *
 * AND THE PAIR IN THAT SENTENCE IS THE ONE THIS LIST GOT WRONG, WHICH IS WORTH STATING BESIDE THE DEFECT IT
 * ENDS. `start` and `resume` are not one state read twice: a step that STARTS a program advanced this flow's
 * HTML §4.12.1.1 position and is forward progress by construction, while a step that RESUMES one advanced a program
 * counter and may have advanced nothing observable at all. Merged, the row they shared answered the question
 * `is this frontier moving through its documents or grinding inside one program` with a number that is TRUE OF
 * BOTH — and that is precisely the question a frontier which admits members and retires none is asked. The
 * merge was not a naming choice; see the arms below for how the two came to share a row.
 *
 * WHY IT IS AN ENUM AND NOT THE STRING IT WAS. A census row keyed on a free-form literal is a SECOND list of
 * the arms — one at the assignment, one at the reader — and two lists of one thing disagree eventually, which
 * is the same failure as a `@COLD` field renamed on one side. The list below is the only place an arm is
 * named: the enum constant, the string the diagnostics print, and the row the `@COLD` histogram carries are
 * all expansions of it, so an arm ADDED here appears in the census and in the abort text with nothing else to
 * remember, and an arm added anywhere ELSE cannot compile.
 *
 * `NONE` IS FIRST AND IS A REAL ANSWER, not a hole. A Flow is calloc'd, so a member that has never been handed
 * the thread reads `none` — which is a fact about that member (it pairs with the `@WFQ` census's `unrun`) and
 * not an absent measurement. It is ALSO the reset flow_step takes at its own entry, which is what makes the
 * assertion at the scheduler's convergence point able to fire: an arm that returns without naming itself
 * leaves `none` standing where a step just happened, and that crashes by name instead of silently attributing
 * the step to whatever the PREVIOUS one did.
 * SO ITS ROW READS DIFFERENTLY IN THE TWO HISTOGRAMS KEYED ON THIS LIST, and a reader who does not know that
 * will chase it. In the PER-MEMBER census (solver/cold.h's `step_units`) `none` is a real population: the
 * members that have never been handed the thread. In the LIFETIME one (solver/engine.h's EngineStepUnitRuns,
 * emitted as `stepUnitRuns`) it is ZERO for the whole life of every instance, because that census counts
 * RECORDED steps and the convergence point asserts a recorded step is never `none`. That zero is the assert
 * restated rather than a measurement, and the row is emitted anyway: both histograms are expansions of THIS
 * list, and a row dropped from one of them for being structurally zero would make the two key sets differ,
 * which is a difference every reader of either would then have to know about.
 *
 * THE PARTITION IS COMPLETE ON PURPOSE — every exit of flow_step is one of these, including the four that
 * return OWED without doing any work (`host-blocked`, `await-owed-reply`, `await-a-refused-request`,
 * `await-peer-operation`) and the one that returns DONE (`finished`). Those used to leave the previous arm's
 * name standing, so a member parked on the host was reported under whatever it last DID, which is precisely
 * the attribution this instrument exists to get right.
 * AND ONE OF THOSE FOUR IS NOT PARKED ON THE HOST AT ALL, WHICH IS WHY IT IS A ROW AND NOT A SHADE.
 * `await-owed-reply` and `await-a-refused-request` leave flow_step through ONE arm and one verdict, and they
 * are opposite facts about the same frontier: the first is a debt `engine_host_owes` bills for and a host
 * event will clear, the second is a park the trusted zone REFUSED, which appears on neither join and which no
 * host event can ever clear. A census that summed them reported a document waiting on a payment nobody could
 * identify and one whose search is parked until an origin is widened as the same number, and the two take
 * opposite work — one is a bill to pay and one is a residue to carry into the next session. */
#ifndef ENGINE_HOST_SOLVER_STEP_UNIT_H
#define ENGINE_HOST_SOLVER_STEP_UNIT_H

#include "check.h"

/* THE ONE LIST. `X(id, name, side)` — `id` becomes `STEP_UNIT_<id>` and `name` is what every reader prints and
   what the `@COLD` histogram keys its row on, so a rename here is a rename everywhere it is spoken. The names
   are the ones flow_step already used, verbatim, so a reader who has seen an abort text recognises the row.
   `side` is where flow_step writes the unit relative to the clock boundary, its rendering rung (HTML §8.1.7.3
   Processing model): BELOW for the rung and the arms after it in the unframed ladder, which a pass reaches only
   by asking that rung, ABOVE for every other. Each unit has one side, so an arm whose work is reached on both
   sides is two units; the scheduler's convergence point asserts each recorded step against its side. */
#define STEP_UNITS(X)                                                             \
    /* the member has never been stepped, and the reset flow_step enters at */    \
    X(NONE,               "none", ABOVE)                                          \
    /* the arms that PERFORM work — a step here is progress by definition */      \
    X(LEAVE_SOURCE_CUT,   "leave-a-snapshot-before-a-source-read", ABOVE)         \
    X(FORK_PEER_ANSWER,   "fork-over-a-peer-answer", ABOVE)                       \
    X(LEAVE_ANSWER_STANDBY, "leave-a-standby-for-later-peer-answers", ABOVE)      \
    X(RETIRE_EXHAUSTED_ASK, "retire-a-request-no-peer-timeline-answers", ABOVE)   \
    X(RETIRE_CONTRADICTED_DELIVERY, "retire-a-candidate-its-delivery-contradicted", ABOVE) \
    X(RETIRE_MEASURED_CANDIDATE, "retire-a-candidate-its-measurement-emitted", ABOVE) \
    /* a task boundary's drives left as one row, that row moving to its next     */ \
    /* choices, and the row ending with none left (flow.h's `row`)              */ \
    X(LEAVE_DRIVE_ROW,    "leave-the-drives-of-a-task-boundary", ABOVE)           \
    X(DRIVE_ROW,          "read-the-next-choice-of-a-drive-row", ABOVE)           \
    X(RETIRE_DRIVE_ROW,   "retire-a-drive-row-with-no-choice-left", ABOVE)        \
    /* A flow composing its delivery before it runs anything of the page's     */ \
    /* (solver/delivery_compose.h): rested between two units of a              */ \
    /* composition's search, or composed and installed.                        */ \
    X(COMPOSE_DELIVERY_RESTED, "compose-a-delivery-rested", ABOVE)                \
    X(COMPOSE_DELIVERY,   "compose-a-delivery", ABOVE)                            \
    X(FORK_DECLINED_REQ,  "fork-over-a-declined-request", ABOVE)                  \
    X(FORK_REPLY_SUCCESS, "fork-the-success-of-a-reply-that-was-not-ok", ABOVE)   \
    X(RESUME_PARKED,      "resume-parked-continuation", ABOVE)                    \
    /* the task that ends a parse's spin whose goal is met (engine.c's         */ \
    /* NEXT_SPIN_END)                                                          */ \
    X(SPIN_END,           "end-a-parsing-blocking-spin", ABOVE)                   \
    X(PARSE_END,          "the-end-readiness-interactive", ABOVE)                 \
    X(PARSE_SPIN,         "the-end-spin-before-a-deferred-script", ABOVE)         \
    /* a frame ahead of a ready task (rendering.c's RENDERING_STARVED_MS)       */ \
    X(RENDERING_STARVED,  "queue-a-rendering-opportunity-ahead-of-ready-tasks", ABOVE) \
    X(ROUTED_DELIVERY,    "routed-delivery", ABOVE)                               \
    X(ROUTED_NOT_MINE,    "routed-delivery-not-this-timeline", ABOVE)             \
    /* AND THE OTHER REFUSAL, WHICH IS A DIFFERENT FACT AND NOT A SHADE OF   */ \
    /* THE ROW ABOVE. deliver_admits refuses a record for exactly two        */ \
    /* reasons and its own banner says they "refuse different things": the   */ \
    /* row above is a world this timeline RECEIVED a contradicting arm of,   */ \
    /* so the SIBLING that timeline minted takes it; this one is a subtree   */ \
    /* this timeline FORECLOSED, so the PARENT that took it delivers it.     */ \
    /* The two are not the same claim about where the record went, and the   */ \
    /* difference is whether a loss is possible at all: an arm minted at a   */ \
    /* fork is above this flow and holds the record by construction, while   */ \
    /* the sibling the row above defers to is minted by deliver_fork_arm     */ \
    /* only for the rows deliver_commit_taken pushed — engine.c names, at    */ \
    /* that assert, a RECEIVED row a second producer makes whose arm is      */ \
    /* never forked, for which every live timeline consumes and refuses the  */ \
    /* record and `_routedZeroDelivery` is the only thing that says so       */ \
    /* afterwards. Summed, "the sibling has it" and "the parent has it" are  */ \
    /* ONE number, and only the first can contain a message nobody got.      */ \
    /* THE SPLIT IS THE SAME PREDICATE AT THE SAME TWO LINES, so the rows    */ \
    /* partition by construction rather than by two writers agreeing — the   */ \
    /* start and resume splits below are the same move for the same reason.  */ \
    /* IT NARROWS `routed-delivery-not-this-timeline`, WHICH IS THE PRICE    */ \
    /* AND IS STATED RATHER THAN DISCOVERED: a figure taken before this row  */ \
    /* existed counts foreclosed refusals and one taken after does not, so   */ \
    /* an archived census is not comparable with a new one until this row is */ \
    /* added back into it.                                                   */ \
    X(ROUTED_PARENT_TOOK, "routed-delivery-the-parent-took", ABOVE)               \
    /* AND THE THIRD REFUSAL, WHICH IS THE ONE THAT CANNOT SAY WHERE THE     */ \
    /* RECORD WENT. The two above both name a flow that holds it — the       */ \
    /* sibling a delivery-time fork minted, or the parent that took the      */ \
    /* subtree. This one is refused on a commitment whose arm is OWED by     */ \
    /* another mechanism, LATER (flow.h's FLOW_COMMIT_ARM_ANSWER_OWED): a    */ \
    /* cross-instance answer records the timeline it took at the TAKE, and   */ \
    /* the arm for the timeline it did not take is minted only if the peer   */ \
    /* answers again. So this row is the population in which a message can   */ \
    /* be lost and the row above it is not, which is the same split as the   */ \
    /* one above and made by the same read of the same commitment.           */ \
    /* IT IS NOT A SHADE OF `not-this-timeline`, AND FILING IT THERE WOULD   */ \
    /* HIDE EXACTLY THE THING THAT ROW'S OWN COMMENT SAYS IT CANNOT SEE:     */ \
    /* "a RECEIVED row a second producer makes whose arm is never forked,    */ \
    /* for which every live timeline consumes and refuses the record and     */ \
    /* `_routedZeroDelivery` is the only thing that says so afterwards".     */ \
    /* That second producer now exists and names itself here, so the gauge   */ \
    /* is no longer the only witness — this row says at the REFUSAL which    */ \
    /* refusals could have been it.                                          */ \
    /* IT NARROWS NEITHER ROW ABOVE: the population is new (no commitment    */ \
    /* carried this arm before), so an archived census is comparable with a  */ \
    /* new one wherever this row reads zero, which is every session in which */ \
    /* nothing crosses an instance boundary.                                 */ \
    X(ROUTED_ARM_OWED,    "routed-delivery-an-arm-is-owed", ABOVE)                \
    /* AND THE FOURTH REFUSAL, WHICH IS THE ONE WHERE NO FLOW HOLDS THE      */ \
    /* RECORD AFTERWARDS AND THAT IS THE CORRECT ANSWER. The three above     */ \
    /* each name a flow that still has it — the sibling a delivery-time fork */ \
    /* minted, the parent that took the subtree, or an arm another mechanism */ \
    /* owes later — so each is a claim about WHERE the message went. This    */ \
    /* one is HTML §7.5.10 "Destroying documents" step 5, "Remove any tasks  */ \
    /* whose document is document from any task queue (without running those */ \
    /* tasks)": the receiving navigable's active Document was destroyed in   */ \
    /* THIS timeline, so the one global task §9.3.3 "Posting messages" step  */ \
    /* 8 would queue is a task the standard removes, and nothing is supposed */ \
    /* to hold it. Filing it under `routed-delivery-not-this-timeline` would */ \
    /* assert the opposite of the truth — that row's own comment promises    */ \
    /* "the flow on that side holds its own copy" — and a reader hunting a   */ \
    /* lost message would go looking for a timeline that is not there.       */ \
    /* IT IS PER TIMELINE AND NOT PER DOCUMENT, which is why it is a count   */ \
    /* of ARMS and not of records: `destroyed` is COW-captured on the        */ \
    /* navigable's record (core/frame/window_proxy.h), so a sibling arm that */ \
    /* never destroyed the Document delivers its own copy of the same        */ \
    /* record, and one record legitimately reaches this row in one timeline  */ \
    /* and the fire in another.                                             */ \
    /* IT NARROWS NO ROW ABOVE, and an archived census is comparable with a  */ \
    /* new one wherever it reads zero: before this row existed the           */ \
    /* population ABORTED at solver/engine.c's doc_realm partition, so no    */ \
    /* earlier census can have filed it anywhere at all.                    */ \
    X(ROUTED_TARGET_DESTROYED,                                                    \
                          "routed-delivery-the-target-document-was-destroyed", ABOVE) \
    /* a routed record whose target Document this timeline navigated away from: */ \
    /* not fully active, so §8.1.7.1 makes its task unrunnable (flow_deliver) */   \
    X(ROUTED_TARGET_REPLACED,                                                     \
                          "routed-delivery-the-target-document-was-replaced", ABOVE) \
    /* a document joined to the agent, taken at this boundary (flow_join_take)   */ \
    X(DOCUMENT_JOIN,      "document-join", ABOVE)                                 \
    X(CROSS_AGENT_OP,     "cross-agent-operation", ABOVE)                         \
    /* an operation from a world this timeline is committed against: consumed */  \
    /* unperformed, as a routed delivery is refused (flow_perform)            */  \
    X(CROSS_AGENT_OP_NOT_MINE, "cross-agent-operation-not-this-timeline", ABOVE)  \
    X(MICROTASK,          "microtask-checkpoint", ABOVE)                          \
    X(DELIVER_REPLY,      "deliver-one-reply", ABOVE)                             \
    /* a reply's due point on the flow's path is reached and its bytes are not */ \
    /* here: only this flow waits on the host (engine.h's engine_reply_clock)  */ \
    X(AWAIT_DUE_REPLY,    "await-a-reply-at-its-due-point", ABOVE)                \
    /* an idle flow's reply clock moves to its next due point                  */ \
    /* a peer's operation, a join or a routed record the pass's own rungs made  */ \
    /* due, left to the next step's selection ahead of any clock move         */ \
    X(SOURCE_DUE_NOW,     "end-at-a-source-the-pass-made-due", BELOW)             \
    X(REPLY_CLOCK_MOVE,   "move-to-the-next-reply-due-point", BELOW)              \
    /* a member that rested before the clock move into an answer the host owed */ \
    /* resumes at that move (engine_owed_move_resume), asking no rung above it: */ \
    /* it rests again while the host owes the answer, or moves its clock        */ \
    X(OWED_MOVE_AWAIT,    "await-owed-reply-at-its-clock-move", ABOVE)            \
    X(OWED_MOVE_RESUMED,  "resume-the-owed-clock-move", ABOVE)                    \
    /* an idle flow's reply clock moves to a routed record's due point          */ \
    X(ROUTED_CLOCK_MOVE,  "move-to-a-routed-record-due-point", BELOW)             \
    /* an idle flow's reply clock moves to the point its replay owes an operation at */ \
    X(OPERATION_CLOCK_MOVE, "move-to-an-owed-operation-take-point", BELOW)        \
    /* an idle flow's reply clock moves to a peer operation's due point          */ \
    X(OPERATION_DUE_CLOCK_MOVE, "move-to-an-operation-due-point", BELOW)          \
    /* an idle flow's reply clock moves to the point its replay owes a join at   */ \
    X(JOIN_CLOCK_MOVE,    "move-to-an-owed-join-take-point", BELOW)               \
    /* an answer the pass's own rungs made due, landed above the clock         */ \
    X(LAND_DUE_NOW,       "land-an-answer-the-pass-made-due", ABOVE)              \
    /* NO `scheme-fetch-answered` ROW, AND ITS ABSENCE IS A STATEMENT. It named */ \
    /* the exit a flow took when the park it made AT ITS OWN CURSOR answered    */ \
    /* itself — Fetch §4.3 Scheme fetch building a `data:` script's response    */ \
    /* inside the agent. HTML §4.12.1.1 "Processing model" step 33 fetches when */ \
    /* the element is PREPARED, so the park is made at the row's creation now   */ \
    /* and a scheme-answered entry is taken by `deliver-one-reply` like every   */ \
    /* other answered one. There is no exit left to name.                       */ \
    X(RUN_TASK,           "run-a-task", ABOVE)                                    \
    X(LIFECYCLE,          "document-lifecycle-stage", ABOVE)                      \
    X(RENDERING,          "queue-rendering-opportunity", BELOW)                   \
    X(TIMER,              "fire-due-timer", BELOW)                                \
    /* a due timer older than the reply or callback the step would have run */   \
    X(TIMER_ARRIVED,      "fire-a-timer-that-arrived-first", ABOVE)               \
    /* a timer whose deadline the race put before the next answered arrival */    \
    X(TIMER_RACED,        "fire-a-timer-before-the-next-arrival", ABOVE)          \
    /* a frame whose moment the race put before the next answered arrival */      \
    X(RENDERING_RACED,    "queue-a-rendering-opportunity-before-the-next-arrival", ABOVE) \
    X(IDLE_PERIOD,        "start-or-run-an-idle-period", BELOW)                  \
    /* NO `unhandled-rejection-notify` ROW, AND ITS ABSENCE IS A STATEMENT. HTML  */ \
    /* §8.1.4.7 Unhandled promise rejections' "notify about rejected promises" is */ \
    /* a step of "perform a microtask checkpoint", which HTML §8.1.7.3 Processing */ \
    /* model defines and the scheduler runs at its own seam — so it is not an arm */ \
    /* of flow_step and costs no pick. It WAS one, at the bottom of this ladder   */ \
    /* behind a per-flow drain that this fixture has never once completed.        */ \
    X(ORPHAN_SEED,        "seed-one-orphan-flow", ABOVE)                          \
    X(ORPHAN_ROUTE,       "hand-a-parked-drive-its-function", ABOVE)              \
    X(ORPHAN_RETIRE,      "retire-an-orphan-of-a-destroyed-document", ABOVE)      \
    /* a take handed over a listener, which the act rung offers instead      */ \
    X(ORPHAN_LISTENER,    "leave-a-listener-to-its-act", ABOVE)                   \
    /* a take's walk gave the thread back between two stints (engine.c)      */ \
    X(ORPHAN_WALK_RESTED, "rest-inside-an-orphan-take", ABOVE)                    \
    X(ORPHAN_RESUME,      "resume-a-parked-orphan-drive", ABOVE)                  \
    /* the same call held for its record and built below the owed rest,      */ \
    /* where nothing left to run reaches the recorded seed (engine.c)         */ \
    X(ORPHAN_RESUME_HELD, "resume-a-held-orphan-drive", BELOW)                    \
    /* a flow with nothing left to run leaves its drives as a row            */ \
    X(REST_DRIVE_ROW,     "leave-the-drives-of-a-rested-world", BELOW)           \
    /* an act on a listener's target, the person's or the attacker's, minting */ \
    /* its drive (solver/engine.c's engine_listener_act)                      */ \
    X(LISTENER_ACT,       "act-on-a-listener-target", ABOVE)                      \
    /* the walk finding that act gave the thread back between two stints  */ \
    X(LISTENER_ACT_RESTED, "rest-inside-a-listener-act-walk", ABOVE)              \
    /* an inline handler compiled, so the next walk can offer its act (engine.c) */ \
    X(HANDLER_COMPILE,    "compile-an-inline-handler-for-an-act", ABOVE)          \
    /* the person scrolling an observed target into view: a modelled act, as  */ \
    /* the close request below is (solver/engine.c's engine_user_scroll), or   */ \
    /* one a re-fire's recipe states (engine_replayed_act)                     */ \
    X(USER_SCROLL,        "scroll-a-target-into-view", ABOVE)                     \
    /* the person's own act in the window presenting this world, taken at a   */ \
    /* task boundary (solver/engine.c's engine_person_act), or one relayed    */ \
    /* from that world or stated by a re-fire's recipe (engine_replayed_act)  */ \
    X(PERSON_ACT,         "the-persons-act", ABOVE)                               \
    /* AND THE ARRIVAL NOTHING PERFORMED. HTML §6.10.1 Close requests' preamble  */ \
    /* queues a global task for a potential close request, and this agent has no */ \
    /* user to send one — so the arrival is MODELLED, which is a forced          */ \
    /* exploration act of the kind the two orphan rows above already are, and    */ \
    /* everything the flow computes past it is graded FORCED. Its own row        */ \
    /* because the questions differ: a frontier seeding drives is reading the    */ \
    /* page's uncalled code, and one modelling close requests is forking worlds  */ \
    /* that run the page's own `cancel` and `close` handlers.                    */ \
    X(CLOSE_REQUEST,      "model-a-potential-close-request", ABOVE)               \
    /* the attacker opening the page's address again in a new window, an act */ \
    /* of the attacker's the tool performs (solver/engine.c's engine_open_again) */ \
    X(OPEN_AGAIN,         "open-the-page-again", ABOVE)                           \
    /* THE BLOCK THAT STARTS A PROGRAM HAS THREE EXITS AND USED TO HAVE ONE NAME */ \
    /* — §8.1.4.4 "Calling scripts" has TWO entries (run a classic script, run a */ \
    /* module script) and a compile has two outcomes, and `compile-program` was  */ \
    /* set at the head of the block for all of them. The classic arm that STARTS */ \
    /* then falls through to the resume below, which overwrites the name, so the */ \
    /* row could only ever be reached by the two exits that DO NOT run a classic */ \
    /* program: a compile that failed, and a module that evaluated. The one      */ \
    /* event the name described was the one event it never counted. See the      */ \
    /* compile site in flow_step for the derivation that replaces it.            */ \
    X(START_PROGRAM,      "start-a-classic-program", ABOVE)                       \
    X(EVALUATE_MODULE,    "evaluate-a-module-program", ABOVE)                     \
    /* a module row's run returned: HTML §4.12.1.1 step 8's `load` frame, or */ \
    /* the inline row left (engine.c's NEXT_MODULE_LOAD)                     */ \
    X(MODULE_LOAD,        "fire-a-module-script-load", ABOVE)                     \
    X(MODULE_ROW_END,     "end-an-inline-module-script", ABOVE)                   \
    X(NO_COMPILE,         "program-did-not-compile", ABOVE)                       \
    /* AND THE COMPILE THAT HANDED THE THREAD BACK PART WAY THROUGH, which is */ \
    /* neither of those and is not an OUTCOME of a compile at all: the parse  */ \
    /* is suspended at an exact production, the row's program has NOT started */ \
    /* and the cursor has NOT moved, so the next step continues the same      */ \
    /* parse. It is its own row because the three states a reader has to      */ \
    /* separate here — started, did not parse, still parsing — take opposite  */ \
    /* work, and because this is the one row that says the PARSE seam fired   */ \
    /* at all. A frontier standing in it is one whose documents are big       */ \
    /* enough that the compile is worth interleaving, which is the state that */ \
    /* used to be indistinguishable from a step that simply took a long time. */ \
    X(COMPILE_YIELDED,    "compile-handed-the-thread-back", ABOVE)                \
    /* AND THE SAME EVENT ON §8.1.4.4 "Calling scripts"' OTHER ENTRY, WHICH IS   */ \
    /* ITS OWN ROW AND NOT A SHADE OF THE ONE ABOVE — a DECISION, because the    */ \
    /* obvious answer is to share that row and sharing it makes two landed       */ \
    /* accounting identities stop meaning what their own messages say.           */ \
    /* `g_classic_compiles`' declaration states, as an EQUALITY for the life of  */ \
    /* the process, that `compile STINTS == classic_compiles +                   */ \
    /* arms[compile-handed-the-thread-back]`; engine_step_unit_runs asserts      */ \
    /* `classic_compile_overruns <= that sum` and                                */ \
    /* `classic_compile_resumed <= arms[compile-handed-the-thread-back]`, and    */ \
    /* the second's own message calls that arm "the one site that leaves a       */ \
    /* carrier on a row's body". A module park filed there would leave both      */ \
    /* inequalities TRUE and make the equality FALSE: the right-hand side would  */ \
    /* carry stints of a phase whose numerator counts none of them, so a reader  */ \
    /* subtracting `yielded - resumed` to recover "parses begun and not ended"   */ \
    /* — which is the ONE reading that row was built for — would get the classic */ \
    /* answer plus every module park, with nothing in the output saying so. Two  */ \
    /* populations behind one row, which is the collapse this whole list exists  */ \
    /* to undo.                                                                  */ \
    /* IT NARROWS NOTHING, which is the price stated rather than discovered: the */ \
    /* population is NEW (a module parse could not rest at all before this row   */ \
    /* existed — `g_eval_compile_slot` was NULL on that path, so `pd_can_yield`  */ \
    /* was false for the whole parse), so an archived census is comparable with  */ \
    /* a new one wherever this row reads zero, which is every session taken      */ \
    /* before the module entry gained a carrier.                                 */ \
    /* NO SCALAR COUNTERS COME WITH IT. The classic phase has three              */ \
    /* (`classic_compiles`, `classic_compile_overruns`, `classic_compile_        */ \
    /* resumed`) and a module stint raises none of them, deliberately: the       */ \
    /* module entry compiles AND EVALUATES in one call, so a bracket round it    */ \
    /* would time a parse and an execution together — which is what              */ \
    /* solver/engine.c's compile bracket already says in its own words and is    */ \
    /* why only the classic arm is bracketed. A counter with no reader is the    */ \
    /* write-with-no-reader defect, and this row IS the reader.                  */ \
    X(MODULE_COMPILE_YIELDED,                                                     \
                          "module-compile-handed-the-thread-back", ABOVE)         \
    /* A rest at a compile's mark while the flow paid the body's record of */    \
    /* work other worlds' stints ran (either entry): no stint ran, so no     */    \
    /* stint identity above counts it, and the row has not started.          */    \
    X(COMPILE_PAID_RESTED, "compile-paid-rested", ABOVE)                          \
    /* A rest between two pieces of a row's reply decode, before its compile  */  \
    /* (solver/engine.c's row_decode): the row has not started.               */  \
    X(DECODE_RESTED, "decode-rested", ABOVE)                                      \
    /* AND THE ROW THAT NEVER HAD A PROGRAM TO COMPILE, which is a different  */ \
    /* event and not a shade of the one above: `program-did-not-compile` is a */ \
    /* PARSER verdict on bytes that arrived, and this is HTML §4.12.1.1       */ \
    /* "Processing model"'s "execute the script element" step 4 — an element  */ \
    /* whose result is null because its load failed or was refused. Filed     */ \
    /* under NO_COMPILE it would report a page's 404'd chunk as a syntax      */ \
    /* error, and the work each names is at opposite ends of the engine: one  */ \
    /* is at the compile and one is at the network.                           */ \
    X(SCRIPT_LOAD_FAILED, "script-load-failed", ABOVE)                            \
    /* A javascript: URL task whose target's scripting is disabled: HTML         */ \
    /* §7.4.2.3.2's evaluate a javascript: URL runs no program (steps 5-6).     */ \
    X(SCRIPTING_DISABLED, "javascript-url-scripting-disabled", ABOVE)             \
    /* HTML §4.12.1.1 "execute the script element"'s `importmap` arm: a row  */ \
    /* that registers an import map and runs nothing, or installs the report  */ \
    /* of its parse result's error to rethrow.                                */ \
    X(REGISTER_IMPORT_MAP, "register-an-import-map", ABOVE)                       \
    X(NAVIGATE_JAVASCRIPT_URL, "navigate-to-a-javascript-url", ABOVE)             \
    X(RESUME_PROGRAM,     "resume-program", ABOVE)                                \
    /* a step of an agent other than the window's (a dedicated worker's):     */ \
    /* its parked continuation, its program, or one of its queued jobs        */ \
    X(AGENT_RESUME_PARKED, "another-agent-resume-parked-continuation", ABOVE)     \
    X(AGENT_RESUME_PROGRAM, "another-agent-resume-program", ABOVE)                \
    X(AGENT_EVAL_MODULE,  "another-agent-evaluate-module", ABOVE)                 \
    X(AGENT_COMPILE_PROGRAM, "another-agent-compile-classic-program", ABOVE)      \
    X(AGENT_RUN_JOB,      "another-agent-run-a-job", ABOVE)                       \
    /* AND THE RESUME HAS FOUR OUTCOMES AND HAD ONE NAME, which is the SAME   */ \
    /* defect as the block above and one rung lower down. A resume ends in    */ \
    /* exactly one of the four states flow_step already branches on: the      */ \
    /* frame was PREEMPTED and is still live; it RAN TO ITS END and the slot  */ \
    /* is now empty; it completed ABRUPTLY and §8.1.4.4 "Calling scripts"     */ \
    /* step 8's report took the slot it vacated; or it DETACHED its base into */ \
    /* an awaited promise. Two of those four leave the member FRAMED and two  */ \
    /* do not, and that is not a shade of one fact: every job, delivery,      */ \
    /* task, lifecycle and retirement arm of flow_step is under               */ \
    /* `frame == NULL`, so whether a step left its member framed is exactly   */ \
    /* whether it made that whole ladder reachable — and it was the one thing */ \
    /* this row could not say. `resume-program` therefore means, and only     */ \
    /* means, A RESUME THAT LEFT THE FRAME LIVE.                              */ \
    /* MEASURED, AND IT IS WHY THIS EXISTS: a census reporting 2582 of 2630   */ \
    /* lifetime steps in this row beside `finished: 0` is consistent with a   */ \
    /* frontier ending a program on nearly every step and being refilled by   */ \
    /* forks, AND with one that has ended nothing since its first — two       */ \
    /* opposite diagnoses, and the row was the whole of the evidence for      */ \
    /* both. `completed` cannot settle it: it is a MAX over cursors, so it    */ \
    /* reads the same for one member at program 5 and for every member there. */ \
    /* THE REPORT IS ITS OWN ROW AND NOT A FLAVOUR OF THE END, because it is  */ \
    /* the one of the four that ENDS a program and leaves the member framed   */ \
    /* anyway — filed under either neighbour it would put a framed member in  */ \
    /* the unframed population or an ended program in the row of programs     */ \
    /* that did not end. `report an exception` is HTML §8.1.4.6 "Runtime      */ \
    /* script errors"' own algorithm name, which is why the row is spelled    */ \
    /* that way rather than after the frame it installs.                      */ \
    X(END_FRAME,          "resume-ended-its-frame", ABOVE)                        \
    X(REPORT_EXCEPTION,   "report-an-exception", ABOVE)                           \
    X(DETACH_PROGRAM,     "program-detached-its-base", ABOVE)                     \
    /* AND THE THREE A START REACHES, which are the same three outcomes over  */ \
    /* the OTHER entry of HTML §8.1.4.4 "Calling scripts" and not shades of   */ \
    /* the rows above. `start-a-classic-program` spanned all four of a        */ \
    /* start's outcomes because both re-naming sites are guarded on          */ \
    /* `!started_here`, so the frame-cleared population was a sum of whole    */ \
    /* rows PLUS PART OF ONE and nothing said which part. That was carried    */ \
    /* as a named residual at the end site, and its predicted symptom has     */ \
    /* since been measured on a real page: mass in `start-a-classic-program`  */ \
    /* beside `finished: 0`, with no row able to say whether those starts     */ \
    /* ENDED. A reader took it for "one program was started" — which it       */ \
    /* never meant, because the completion arms overwrite it.                 */ \
    /* THE SPLIT IS THE SAME PREDICATE AT THE SAME TWO LINES, so the rows     */ \
    /* partition by construction rather than by two writers agreeing:         */ \
    /* START_PROGRAM now means a start that returned with its frame LIVE,     */ \
    /* and these three are its frame-clearing outcomes. The detach one is     */ \
    /* unreachable today — a module that starts returns at EVALUATE_MODULE    */ \
    /* and never reaches that line — and is named anyway for the reason the   */ \
    /* predicate there is written as a predicate: the day a started frame     */ \
    /* detaches, an unconditional assignment would silently take that step    */ \
    /* out of the row HTML §4.12.1.1 position advances are counted in.               */ \
    X(START_ENDED_FRAME,  "start-ended-its-frame", ABOVE)                        \
    X(START_REPORTED,     "start-reported-an-exception", ABOVE)                  \
    X(START_DETACHED,     "start-detached-its-base", ABOVE)                      \
    /* AND THE ONE SPLIT OF THE TWO FRAME-LIVE ROWS ABOVE, which is the half   */ \
    /* a reader of `resume-program` most needs and the half neither row can    */ \
    /* state. A resume that returns with its frame LIVE is one of two things   */ \
    /* and they take OPPOSITE work: the flow was PREEMPTED mid-program, in     */ \
    /* which case the turn ADVANCED it and the thread is doing exactly what    */ \
    /* the design asks of it; or it suspended inside a machine holding an      */ \
    /* UNANSWERED SYNCHRONOUS HOST REQUEST, in which case it has no work at    */ \
    /* all until the host answers and every re-dispatch of it advances         */ \
    /* nothing. Summed, "the thread is busy resuming programs" and "the        */ \
    /* frontier is standing on the reply door" are ONE number, and only the    */ \
    /* first is a statement about throughput — the second is one component     */ \
    /* over, at the door, and is repaired by something else entirely.          */ \
    /* THE PREDICATE IS ALREADY EVALUATED AT THAT LINE: `flow_blocked` is what */ \
    /* chooses FLOW_STEP_OWED over 0 there, and the engine's own comment names */ \
    /* the state in as many words ("no work at all until the host answers").   */ \
    /* So this is the same SELECT-rather-than-skip the start split above is —  */ \
    /* one read, spending its answer twice — and the four rows partition by    */ \
    /* construction rather than by two writers agreeing.                       */ \
    /* IT NARROWS `resume-program` AND `start-a-classic-program`, WHICH IS THE */ \
    /* PRICE AND IS STATED RATHER THAN DISCOVERED: a figure taken before these */ \
    /* rows existed counts blocked resumes and one taken after does not, so an */ \
    /* archived census is not comparable with a new one until these rows are   */ \
    /* added back into it. That is the same trade the start split made, made   */ \
    /* for the same reason and recorded so the next reader of an old number    */ \
    /* does not difference two populations.                                    */ \
    X(RESUME_BLOCKED,     "resume-blocked-on-a-host-answer", ABOVE)              \
    X(START_BLOCKED,      "start-blocked-on-a-host-answer", ABOVE)               \
    /* …and the arms that perform NO work: five flavours of waiting, and done. */ \
    /* The count said THREE and the list held four, which is the cheapest      */ \
    /* check there is and needs no tree: a number beside its own enumeration.  */ \
    X(AWAIT_FETCH_RECORD, "await-fetch-record", BELOW)                            \
    X(HOST_BLOCKED,       "host-blocked", ABOVE)                                  \
    /* the next timer or frame is ahead of the clock of a paced instance, whose */ \
    /* host has not said real time reached it (engine.h's engine_pace_clock)    */ \
    X(AWAIT_PACE,         "await-real-time", ABOVE)                               \
    X(AWAIT_OWED_REPLY,   "await-owed-reply", BELOW)                              \
    /* THE SAME ARM AND THE SAME VERDICT AS THE ROW ABOVE, AND THE OPPOSITE   */ \
    /* FACT. flow_step reaches both through `pending_outstanding` — a refused */ \
    /* entry is still owed TO THE FLOW, which is what keeps the timeline from */ \
    /* being torn down — and they diverge on `pending_host_outstanding`: the  */ \
    /* row above is a debt a host event will clear, and this one is a park    */ \
    /* the trusted zone declined, which `engine_pending_fetches` and          */ \
    /* `engine_host_requests` both skip so it is not re-asked and re-refused. */ \
    /* It is §@S's search-not-yet-solved, waiting on a per-origin widening in */ \
    /* a LATER SESSION, and it is the one resting arm whose residue has to be */ \
    /* WRITTEN DOWN rather than paid — see engine_sched_slice's close.        */ \
    X(AWAIT_DECLINED,     "await-a-refused-request", BELOW)                       \
    /* a record an arm held for its replay to reach, delivered at the finish */ \
    /* branch once nothing else is left to run; whatever deliver_admits     */ \
    /* answers, the step is this one arm (ROUTED_DELIVERY is the rung above) */ \
    X(HELD_DELIVERY,      "held-delivery", BELOW)                                 \
    /* a refusal or a reply held for the replay to reach where its record took */ \
    /* it, found due at the resting arm: its rung takes it on the next step    */ \
    X(HELD_ARRIVAL,       "held-arrival-is-due", BELOW)                           \
    /* the answers held back for a recorded act the resting path cannot take    */ \
    /* arrive (solver/act_replay.h's act_replay_yield)                          */ \
    X(HOLD_YIELDED,       "held-answers-arrive", BELOW)                           \
    X(AWAIT_PEER,         "await-peer-operation", BELOW)                          \
    /* the person's world with its task sources drained while a window presents */ \
    /* it, or its re-execution having performed every act relayed: the next act */ \
    /* is the person's (engine_set_presented, solver/act_replay.h)              */ \
    X(AWAIT_PERSON,       "await-the-person", BELOW)                              \
    /* the person's act, or one a re-fire's recipe states (engine_replayed_act), */ \
    /* taken where the timeline would otherwise rest on it                       */ \
    X(ACT_AT_REST,        "an-act-at-rest", BELOW)                                \
    X(FINISHED,           "finished", BELOW)

#define STEP_UNIT_ENUM(id, name, side) STEP_UNIT_##id,
typedef enum { STEP_UNITS(STEP_UNIT_ENUM) STEP_UNIT_N } StepUnit;
#undef STEP_UNIT_ENUM

/* HOW WIDE THE HISTOGRAM IS AS JSON, DERIVED FROM THE LIST RATHER THAN COUNTED BY HAND. This block used to
   justify itself against solver/result.c's census buffer, which was sized by hand-counted terms under the
   instruction "RE-DO THE COUNTS WHEN YOU ADD A ROW … there is no way to be nearly right" — the point being
   that adding an arm HERE must not silently truncate a document somebody has to re-derive a typed number for.
   THAT COUNT IS GONE: every composer on the result seam is now sized by what it WRITES (solver/compose.h), so
   the hazard the sentence guarded against no longer exists and the sentence would have gone on citing a
   paragraph that had been deleted. The derivation below stays, and its reason is now its own rather than
   borrowed: this width sizes a STACK buffer that `cold_hist_json` fills row by row, which is the one place on
   this seam where a length must be known BEFORE the bytes exist — so it is derived from the list it renders,
   and an arm added above widens it in the same edit that adds it.
   One row is `"<name>":<long>,` — a quote, the name, a quote, a colon, up to 20 digits of `long`, a comma —
   so 24 characters beside the name; plus the two braces and the terminator. */
#define STEP_UNIT_WIDTH(id, name, side) + (sizeof(name) - 1) + 24
enum { STEP_UNITS_JSON_MAX = 2 STEP_UNITS(STEP_UNIT_WIDTH) + 1 };
#undef STEP_UNIT_WIDTH

/* THE NAME, FROM THE SAME LIST. A switch rather than a table indexed by the enum, so the two cannot get out of
   step by an entry being inserted in one and appended to the other; it is generated from `STEP_UNITS`, so it
   is complete by construction and a missing case is not expressible. `static inline` because the whole body is
   the list and every translation unit that prints one should print the same bytes — there is no state here to
   have one copy of. */
#define STEP_UNIT_CASE(id, name, side) case STEP_UNIT_##id: return name;
static inline const char *step_unit_name(StepUnit u)
{
    switch (u) { STEP_UNITS(STEP_UNIT_CASE) case STEP_UNIT_N: break; }
    DFAIL("a scheduler step reported an arm that is not in solver/step_unit.h's list — the enum and the name "
          "are two expansions of ONE macro, so a value outside it did not come from an assignment in "
          "flow_step; it is a cast, an uninitialised read, or a field this value was stored in too narrow to "
          "hold it");
    return "(not a step unit)";
}
#undef STEP_UNIT_CASE

/* Whether `u` is written at or below the clock boundary, from the same list. */
#define STEP_UNIT_SIDE_ABOVE 0
#define STEP_UNIT_SIDE_BELOW 1
#define STEP_UNIT_SIDE_CASE(id, name, side) case STEP_UNIT_##id: return STEP_UNIT_SIDE_##side;
static inline int step_unit_below_clock(StepUnit u)
{
    switch (u) { STEP_UNITS(STEP_UNIT_SIDE_CASE) case STEP_UNIT_N: break; }
    DFAIL("a clock side was asked of a value outside solver/step_unit.h's list");
    return 0;
}
#undef STEP_UNIT_SIDE_CASE

#endif
