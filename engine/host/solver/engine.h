/* The dispatch loop: drains the WFQ frontier. A flow runs the page's scripts in document order, each its own
 * preemptible program (JS_FlowNew, never concatenated) sharing globals and the flow's COW delta, and replays
 * the flow's decision vector; the first flow is the empty vector. A concolic branch forks a sibling flow
 * (decide.c), and the loop keeps running the highest-value flow until the frontier is empty. Boot is the first
 * flow, and an @S candidate re-fire is a flow seeded onto the same frontier (solve_seed_candidates), so one
 * scheduler runs exploration and verification alike. */
#ifndef ENGINE_HOST_SOLVER_ENGINE_H
#define ENGINE_HOST_SOLVER_ENGINE_H

#include <stdbool.h>
#include <stddef.h>   /* size_t: every program crosses this header as (text, length) */
#include <stdint.h>   /* int64_t: EngineStepUnitRuns' `step_us` is a microsecond accumulator; included here so
                         its width does not depend on include order */

#include <lexbor/dom/dom.h>

#include "core/fetch/fetch.h"
#include "core/json_buf.h"   /* JsonBuf: engine_sale_census_json writes into the caller's */
#include "core/loader/script_type.h"   /* ScriptType: which HTML §8.1.4.4 run algorithm runs a row */
#include "core/timing/task_source.h"   /* TaskSource: the HTML §8.1.7.1 task source, if any, that queued a row */
#include "solver/journal.h"
#include "solver/step_unit.h"          /* the arms of flow_step; EngineStepUnitRuns counts per arm */
#include "solver/step_answer.h"        /* what engine_sched_step answers its host */
#include "solver/reply_record.h"       /* the words a provide states its answer in */
#include "solver/pending_index.h"      /* PendRequestKey: the identity a provide, a decline and a read name */
#include "quickjs.h"

/* Declared, not included: solver/flow.h owns the definition, and the entries here that name a flow only pass
   it through, so the engine's public surface does not pull in the scheduler's private record. */
struct Flow;

/* What kind of program a queued body is: one queue, since all are code the page caused to run (or the host asked
   to run). The kind decides whether the program may fail to compile and whether anything reads its completion.
   - DYN_PAGE_SCRIPT, DYN_JAVASCRIPT_URL, and DYN_JAVASCRIPT_URL_INSERTED (initialInsertion true): page programs.
   - DYN_CROSS_AGENT_OP: the engine's own text (a compile failure is this engine's bug); its completion is the answer
     a peer's flow is parked on. DYN_CROSS_AGENT_REPLAY: that program re-performed by a replay from its path's record
     (flow.h's `op_log`); it answers nobody, the recording run having answered the peer (or handed it back unasked).
   - DYN_SCRIPT_SRC: an external script's address, holding its program's position (HTML §4.12.1.1's two ordered
     lists; the pending parsing-blocking script is the parse's, engine_park_parser_script); the flow waits at it, and the reply replaces the
     address with source text and the kind with DYN_PAGE_SCRIPT (flow_deliver_one_reply).
   - DYN_SCRIPT_FAILED: an element whose §4.12.1.1 result is "null (representing an error)": it runs nothing, and
     "execute the script element" step 4 fires `error` at its position. Its body is the address whose load failed.
   - DYN_VALUE_DUMP: a host instrument's program (testing/render_diff.js's collector); a compile failure is the
     instrument's bug and the completion is dumped as JSON with unknowns on their examples (solver/value_dump.h). A
     row, not a C evaluation between steps (preempt_hook asserts no slice-less evaluation consults the policy),
     attached to every live timeline, since each flow's DOM answers differently and each record carries its world. */
typedef enum { DYN_PAGE_SCRIPT = 0, DYN_JAVASCRIPT_URL, DYN_CROSS_AGENT_OP,
               DYN_SCRIPT_SRC, DYN_SCRIPT_FAILED, DYN_VALUE_DUMP, DYN_CROSS_AGENT_REPLAY, DYN_JAVASCRIPT_URL_INSERTED,
               /* A `javascript:` URL whose task has not begun, held as the URL. The task's checks
                  (core/frame/javascript_url.h) run as the row's first frame, and what they admit replaces the URL
                  with the script source and the kind with the page program's. */
               DYN_JAVASCRIPT_NAV, DYN_JAVASCRIPT_NAV_INSERTED, DYN_KIND_N } DynKind;

/* Queue a program whose bytes came from a response (a lazy chunk's reply) to run in the running flow after the
   current program, sharing its globals and COW delta. Lazy loading is not a separate system: a load sits
   behind a branch, so different arms discover different chunks. The body is copied.
   `doc` names the document whose realm compiles the program (solver/flow.h's `dyn_doc`). An instance is an
   origin-keyed agent cluster, so it may be a child navigable's document; the caller always knows which.
   `url` is the HTML §8.1.4.1 "Scripts" base URL and is required: §8.1.4.2 "Fetching scripts" creates the
   script with the response's URL, which error reports and nested `import()` resolve against. A NULL address
   means "the document's" (an inline script's answer) and the compile then sets JS_EVAL_FLAG_INLINE_SCRIPT.
   `body_n` is the length: a decoded response may hold U+0000 (ECMAScript §11.1 "Source Text").
   The row is a classic script (no element behind it, HTML §8.1.4.4 "Calling scripts") on HTML §8.1.7.4's
   networking task source, so it takes the tail.
   HTML §8.7 "Timers" string handlers are not queued here: core/timing/timer.c compiles and runs them inside the
   timer task on the firing flow's trampoline, which keeps the timer task source on one queue. */
void engine_queue_fetched_script(uint32_t doc, const char *body, size_t body_n, const char *url);
/* Queue a `<script>` element's inline program at the tail of the running flow's sequence. HTML §4.12.1.1
   "Processing model"'s "execute the script element" switches on the element's type, so the row carries
   `stype` and flow_step routes it to §8.1.4.4's classic or module run. Callers are the two ways a document
   other than the session's gets inline programs: a child navigable (core/frame/navigable.c) and an element
   page code inserted (core/html/html_script.c).
   The tail is §4.12.1.1's position for parsed scripts and for every module or external destination; only an
   inline classic script a page inserted or wrote runs in place, nested in the operation that prepared it
   (core/dom/element.c's tree-steps machine, core/html/document_write.c's paused write). The task source is
   TASK_SOURCE_NOT_A_TASK: the parse that reached the element runs it.
   `el` is the element. The classic arm sets the document's §3.1.7 `currentScript` to it for the whole run, and
   the run spans scheduler steps, so the row carries it (solver/flow.h's `dyn_el`).
   `body_n` is the length, not strlen: an inserted element's `.textContent` never passed HTML §13.2.5.4
   "Script data state", so it may hold a NUL; DOM §4.11 "Interface Text"'s child text content supplies it. */
void engine_queue_element_script(uint32_t doc, const char *body, size_t body_n, ScriptType stype,
                                 lxb_dom_element_t *el);
/* Hold an external `<script src>`'s position in the running flow's sequence. HTML §4.12.1.1 fixes its order
   against its neighbours (the list of scripts that will execute in order as soon as possible, and the list of
   scripts that execute when parsing finishes, run in order by §13.2.7), so the row holds only the URL, the flow
   waits at it, and
   the reply becomes the program in that slot. The request is issued by this call, not when the flow reaches
   the slot: §4.12.1.1 step 33 fetches at prepare time and step 35 only decides where the result runs. The
   as-soon-as-possible set has no position and uses engine_pending_script_url.
   `url` is already resolved against the element's document, which only the caller knows. `stype` and `el`
   survive the reply: §8.1.4.2 "Fetching scripts" decodes a module as UTF-8 and a classic script by its
   charset, and creates the script with the response's URL (the base for nested `import()` and a module's map
   key). `parser_inserted` is whether `el` has a non-null parser document; only the inserting party knows it,
   it cannot be re-derived at the park (core/html/html_script.h leaves it unstated for a loaded document's own
   markup), and it feeds the request's provenance (solver/pending.h's `pending_prov_compose`). The task source
   is TASK_SOURCE_NOT_A_TASK: the row is a position, and the reply's networking task is delivered separately. */
void engine_queue_docscript_url(uint32_t doc, const char *url, ScriptType stype, lxb_dom_element_t *el,
                                int parser_inserted);
/* Whether the running flow's current program is a javascript: URL's evaluation (engine_queue_javascript_url)
   whose source holds the `n` bytes at `s`. */
int engine_running_javascript_url_holding(const char *s, size_t n);
/* The attacker sources naming the `data` and `origin` of the message chain member `k` of drive `f` delivers (a
   member whose act is a `message` act), as engine_orphan_call minted them: `message.data:<id>` and
   `message.origin:<id>`, each written into a room of `cap` bytes. Every member's origin is the attacker
   document's one source. */
void engine_orphan_message_sources(const struct Flow *f, int k, char *data, char *origin, size_t cap);
/* Queue the task that navigates to the serialized `javascript:` URL `url` (HTML §7.4.2.2 step 21): its checks, then
   its script source as the program evaluate a javascript: URL runs. The program may fail to compile: "create a
   classic script" with a syntax error yields an abrupt completion and a navigation that does not happen. Its
   completion value decides a navigation (step 9: a String replaces the Document with an HTML parse of it), and the
   scheduler is the only place that value exists.
   `doc` is the target navigable's active document (step 5's settings object), not always the session's.
   The task source is HTML §8.1.7.4's navigation and traversal source (§7.4.2.2 "Beginning navigation" step
   21), which also reaches `jobs` through JS_EnqueueCallTask (core/frame/navigable.c). One arrival clock
   across carriers (solver/flow.c's g_work_seq) orders flow_step's task ladder, which keeps §8.1.7.1's
   per-source order whichever carrier an item rides.
   Reply deliveries are stamped on the same clock (solver/pending.h's PEND_WORK_SEQ) but still precede every
   row of the sequence; that residual is stated at the delivery arm in solver/engine.c. */
void engine_queue_javascript_url(uint32_t doc, const char *url, size_t url_n, bool initial_insertion);
/* Run a host instrument's program in every live timeline of the session's document and record its completion
 * value. A driver outside the engine (testing/render_diff.js's collector) needs a JS value computed in a
 * document's realm with unknowns on their concrete examples; the console printer cannot carry one, and the
 * fetch/@H surface is the product's finding surface.
 *   It is a queued row (TASK_SOURCE_NOT_A_TASK), not an evaluation, because the host calls it between steps
 * where preempt_hook asserts the policy may not be consulted; the scheduler runs it and engine_take_dumps
 * returns the answers. Every live timeline gets it because the DOM is per-flow, and each answer names its
 * world. Requires a live session. `program` is copied.
 *   The value is dumped (solver/value_dump.h); a throw reports as the document's page error and aborts the dev
 * build. The program runs in the analysed realm and can write there, so it is trusted-zone text only, and a
 * production host does not call this. */
void engine_request_dump(const char *program);
/* Drain the dumps recorded since the last call, newline-joined, or "" when there are none. The engine owns the
 * returned buffer until the next call. Each record is `<world><TAB><json>`: the world in `world_name`'s
 * spelling (`doc:session:serial`, the head of solver/world.h's grammar with no ancestry) and the JSON on one
 * line (value_dump.h), one record per timeline in completion order. It is not `world_serialize`'s spelling
 * because serializing marks a world as having crossed (see flow_emit_dump). */
const char *engine_take_dumps(void);
/* Photograph every world this run mints from now on (@PERWORLD). The solver holds no painter: this marks the
 * members standing now (paint_mark_standing_members, which reaches the boot flow) and makes flow_new mark every
 * later member (flow_paint_every_world). The scheduler discharges a mark by returning the thread with that
 * member switched in, and the host's own `qjs_paint` (main.c) renders it. Requires a live session with a
 * non-empty frontier.
 *   The return is taken at the closing edge of the member's turn, because only that edge holds what the member
 * did: engine.c's FLOW_STEP_DONE arm (flow_finish, which unapplies the deltas, is deferred across the return)
 * or a slice-end yield that leaves the member standing. An ask made before the first step is answered at the
 * end of that member's first turn.
 *   A mark changes no ranking: it is not in flow_weight, the eligible set or the pick's filter, and a switch-in
 * made for a picture would forge flow_switch_in's ranking record. A mark is one bit, so re-marking is a no-op,
 * except that a member whose finish is deferred for a picture is skipped and the deferred-finish path asserts
 * against it. It is one-way (see flow_paint_every_world) so an image directory is never a silent sample of a
 * run's worlds. Each member that ends costs one extra return and one painting-order walk. */
void engine_request_paint_every_world(void);
/* Park the running flow on a `<script src>` with no position to hold: an element a page inserted, or a member
   of HTML §4.12.1.1's set of scripts that will execute as soon as possible (§13.2.7 waits for that set only
   before the load event, so arrival order is a correct order). The host fetches it and the reply becomes this
   flow's next program. An element whose position §4.12.1.1 fixes uses engine_queue_docscript_url.
   `stype` travels with the park because "execute the script element" switches on it; `el` rides the register
   (solver/pending.h's `scriptEl`) onto the row the drain makes; `parser_inserted` is as for
   engine_queue_docscript_url, and is not the park's kind because a parser-inserted `<script async src>` also
   comes here. */
void engine_pending_script_url(JSContext *ctx, const char *url, ScriptType stype, lxb_dom_element_t *el,
                               int parser_inserted);
/* HTML §4.12.1.1 "Processing model" step 33's fetch for an element step 35 makes its parser document's pending
   parsing-blocking script: a classic `<script src>` the running flow's parse waits on, parked through the same
   door, zone and egress policy as every script fetch. Answers the park slot that names it to
   engine_parser_script_take. `url` is step 33's encoding-parsed address. */
int64_t engine_park_parser_script(JSContext *ctx, const char *url, lxb_dom_element_t *el);
/* The reply to the park `slot` names, once it has landed on the running flow's path: 1 with `*reply` the reply
   record or a network error's null (owned) and the park gone from the register; 0 while it has not landed, and
   the parse asking spins (step_spin_run, under `slot`) and is re-entered once it has; -1 when no such park is held,
   which is HTML §7.5.11 "Aborting a document load" step 2 cancelling it; and ENGINE_PARSER_SCRIPT_OWED where the path
   is past its point and the host still owes an answer, the rest taken: the machine yields and asks again. */
enum { ENGINE_PARSER_SCRIPT_OWED = 2 };
int engine_parser_script_take(JSContext *ctx, int64_t slot, JSValue *reply);
struct DynBody;
/* HTML §8.1.4.2 "Fetching scripts"' classic decode of `reply`'s body in `doc_ctx`'s encoding, as a shared body
   (solver/dyn_body.h, owned) the decode below fills; NULL for no memory. */
struct DynBody *engine_classic_script_source(JSContext *ctx, JSValueConst reply, JSContext *doc_ctx);
/* One stint of that decode on the running flow, paid as a row's decode is: 1 when the text is whole, 0 when the
   scheduler took the thread back and the caller rests and asks again. */
int engine_classic_script_decode(struct DynBody *b);
/* HTML §4.12.1.1 step 36's nested run of a parser-executed classic script, compiled as a row's program is: the
   stored body (owned) over `text[0 .. n)` for `ctx`'s realm, keyed by step 34's base URL `name` and the eval
   `flags` (JS_EVAL_FLAG_INLINE_SCRIPT for inline text), NULL for no memory; and one step of its compile on the
   running flow, paid from the body's record: 1 with `*prog` the closure (owned), -1 with the SyntaxError
   pending, 0 when the scheduler took the thread back and the caller rests and asks again. */
struct DynBody *engine_classic_script_body(JSContext *ctx, const char *text, size_t n, const char *name, int flags);
int engine_classic_script_compile(JSContext *ctx, struct DynBody *b, JSValue *prog);
/* A step machine's declaration of a held body. A body is immutable text whose decode record every holder shares
   (solver/dyn_body.h), so an arm's copy is one more reference and the destroy gives it back. */
struct JSStepTreeOps;
extern const struct JSStepTreeOps engine_dyn_body_step_ops;
/* The event loop's timer step (timer.h), registered by the timer component and asked when a flow is idle. The
   browser components below register hooks for the same reason: the scheduler may not depend on the browser
   half. */
void engine_set_timer_hook(int (*fn)(JSContext *ctx));
/* The timer source's arrival stamp for its next task when that task is already due, as a read
   (core/timing/timer.h's timer_due_stamp), and the write it reads (timer_stamp_due), which the scheduler performs
   before the running flow queues a task and at the end of each of its steps. Registered by the timer component beside
   the step above. */
void engine_set_timer_due_hooks(uint64_t (*due)(JSContext *ctx), void (*stamp)(JSContext *ctx));
/* Banks the work the running flow's open step has retired since the interpreter's last poll, when `ctx` is in the
   flow's selected agent, so the agent's charge a fork's arm copies is the flow's at the branch. A no-op outside a
   step. */
void engine_work_settle(JSContext *ctx);
/* The running flow's path coordinate now (flow.h's `path_work`, with what its open step has run): the work its path
   retired, a compile left out, which a replay of the path reaches at the same point. 0 with no flow running, the
   baseline's coordinate, from which every path starts. */
int64_t engine_clock_coord(void);
/* The reply clock every agent's event-loop clock reads (core/timing/event_loop.h's event_loop_now): the running
   flow's (engine_reply_clock); while an arm re-dispatches what precedes its re-ask, what its parent read there last
   (flow.h's `reask_clock`), so a question composed over the clock is the one its fork asked; 0 with no flow running,
   the baseline's.
   Named residual. Not covered: a re-dispatched native that reads the clock at two coordinates before its ask.
   Next diff builds: the parent's coordinate at the resume point, counted from. Absence shows as: "a member forked
   before re-asking the question its own fork asked" from a question over two moments. */
int64_t engine_loop_clock(void);
/* Whether `f` re-executes below the coordinate its rebuild recorded, read at the running member's clock now
   (engine_clock_coord) and at a parked member's step boundary. flow_in_prefix asks it of the open step's start,
   which a step past the coordinate still answers yes until it ends; a question asked mid-step asks this. */
int engine_below_coordinate(const struct Flow *f);
/* The path work `f` stands at: the running member's now, a parked one's at its step boundary. */
int64_t engine_path_coord(const struct Flow *f);
/* The delivery arm's half of the deadline race, registered by the event loop (core/timing/event_loop.h's
   event_loop_deadline_pending and event_loop_race_arrival). `pending` is a read: some clock-driven source may
   hold a deadline. `race` answers which task the arrival about to be delivered follows; `stamped` is 1 where the
   timer source's task arrived ahead of it by the stamps. */
typedef enum { ENGINE_RACE_ARRIVAL_FIRST, ENGINE_RACE_RENDERING, ENGINE_RACE_TIMER, ENGINE_RACE_PACED } EngineDeadlineRace;
void engine_set_deadline_race_hooks(int (*pending)(JSContext *ctx),
                                    EngineDeadlineRace (*race)(JSContext *ctx, int stamped));
/* How many timers stand in the maps of active timers (core/timing/timer.h's timer_active_count), registered by
   the timer component beside the two above. */
void engine_set_timer_active_hook(int (*fn)(JSContext *ctx));
/* The next task this agent queues arrived at `seq` (a stamp flow_work_seq_next issued, or FLOW_WORK_SEQ_AHEAD), so it is ordered by that
   arrival rather than by the enqueue. Named immediately before one enqueue and consumed by it; naming 0 after
   the enqueue asserts that it was. */
void engine_task_arrival(uint64_t seq);
/* HTML §8.1.7.3's in-parallel half, the rendering task source (rendering.h). Asked immediately before the timer
   step: both are due on the one virtual clock, and this one defers to a timer that expires first. `goes_ahead` reads
   whether rendering can go ahead of a ready task, `at_once` or when it is starved, and `queue_ahead` queues its task there. */
void engine_set_rendering_hooks(int (*fn)(JSContext *ctx), bool (*goes_ahead)(JSContext *ctx, bool at_once),
                                void (*queue_ahead)(JSContext *ctx));
/* The event loop's idle rung: Cooperative Scheduling of Background Tasks §5.1 Start an idle period algorithm
   and §5.2 Invoke idle callbacks algorithm (core/scheduling/idle_callback.h). Asked below rendering and timers,
   because §5.1's note runs it when the event loop is "otherwise idle". Answers 1 when it started a period or
   queued one callback. */
void engine_set_idle_hook(int (*fn)(JSContext *ctx));
/* The document load lifecycle (core/dom/document.c's document_lifecycle_step), asked when a flow has run
   everything its documents gave it. Each call advances one document's HTML §13.2.7 stage (DOMContentLoaded or
   load), queueing its task, and answers 1, or answers 0 when no document has a stage due. One claimant at a time
   (asserted); NULL releases the slot. A scheduler with no document (the solver fixture) has no hook. */
void engine_set_document_done_hook(int (*fn)(JSContext *ctx));
/* HTML §13.2.7 "The end" step 4 (core/dom/document.c's document_parse_end_step), asked above the sequence once the
   execution context stack and the microtask queue are empty: it runs in the parser's own task, before step 7's
   spin. `due` reads whether a document owes it and writes nothing; `step` is asked only on that yes and returns
   the step as a call base over the realm it writes to `*realm`, which the flow installs and runs next. One
   claimant at a time (asserted); NULL releases the slot. */
void engine_set_parse_end_hooks(int (*due)(JSContext *ctx), JSValue *(*step)(JSContext *ctx, JSContext **realm));
/* HTML §13.2.7 "The end", asked of document `doc` in the running flow. The first is true while the document owes
   a script DOMContentLoaded waits for (step 7's list, and the parse's own scripts before it); the second while
   it owes any script `load` waits for, adding step 9's two as-soon-as-possible lists. */
int  engine_document_dcl_scripts_held(uint32_t doc);
int  engine_document_load_scripts_held(uint32_t doc);
/* The end of a microtask checkpoint: HTML §8.1.7.3's "perform a microtask checkpoint" step after the microtask
   queue drains and before the flag clears, asked when the flow that just ran a unit of work holds no
   microtask. Registered by the component that owns the steps HTML runs there: Indexed Database §2.7.1
   "cleanup Indexed Database transactions", whose at-most-once-per-transaction note makes asking at every step
   free. */
void engine_set_checkpoint_hook(void (*fn)(JSContext *ctx));

/* Decide where a prepared fork's sibling comes back. decide.c calls this with the sibling's decision and pin
 * blobs already built, and exactly one consumer takes them:
 *   - An activation that will be cloned: the interpreter at an OP_if, or the step driver for a machine that
 *     yielded JS_STEP_FORK, asking through engine.c's flow-control hook wrappers. The blobs are stashed and
 *     engine_fork_finalize assembles the sibling from them plus the clone. Returns 1: the caller owes the
 *     snapshot.
 *   - The flow's own scheduler step, when `restartable` (solver_decide_restartable) says re-running the step
 *     reaches the asking code again. The sibling is assembled here with no frame and replays its recorded arm.
 *     Returns 0: nothing is owed and the FORKED bit is not raised.
 * A C body that is neither has no resume point, and this DFAILs naming `site`: declare it with JS_CFUNC_STEP_DEF. An
 * unconsumed stash would abort the next fork far from its cause, so it stashes for no other caller. `asked` is the constraint key, or NULL. `assumed_slot` and `env_slot`
 * are the sibling's priced arm (solver/flow.h's FlowPathMarks) and `priced_name` its subject's root, non-NULL
 * exactly when one of them is a slot; `against` is that arm's FlowForcedBy where its example contradicts it,
 * `branch` the question it answers (FlowBranchKind). Requires a running flow in a forking session (asserted). */
int engine_prepare_fork(JSContext *ctx, void *dec_blob, void *pin_blob, const char *asked, int restartable,
                        const char *site, int assumed_slot, int env_slot, const char *priced_name, int against,
                        int branch);

/* Whether this session forks at all (explore vs verify). The interpreter and step driver read the policy
 * through the flow-control hook table, whose absent `branch`/`outcome` already mean the ordinary arm (-1, or
 * outcome 0). A caller that asks the decision seam by symbol (a browser component with no OP_if and no
 * machine) consults neither, so decide.c asks this and takes the arm that site declared (solver/decide.h's
 * `nonforking`). It is asked rather than passed in so the bit has one copy, written where the session
 * declares its policy; a second copy could disagree with the hook table and mint frontier members inside a
 * verification. */
int engine_session_forks(void);
/* Whether page code stands on the running step's stack, its caller's frame included. */
bool engine_page_code_on_stack(void);
/* A decision that made or consumed a slot of the running member's vector in a forking session (decide.c's
   decide_arm) stands the member at the code it was asked at, named by the page frame standing there: a fork's
   parent before its arm copies its site, a replay where the fork that recorded the slot stood, so a path
   re-executed from its vector makes the forked path's moves at the same framed coordinates. `forked` says the
   branch's fork hook assembles an arm next (engine_prepare_fork answered 1). No-op with no page frame standing. */
void engine_stand_at_decision(JSContext *ctx, int forked);

/* Run the root document to frontier exhaustion in one call: seed the first flow, bracket each run with the
   decision state and per-flow COW delta, and drain the frontier by WFQ order. It is a forking session stepped
   to the end with no program rows: the root's scripts run as its parse task (engine_set_root_parse_task)
   reaches them, and `recipes` is engine_sched_begin's (the parked residue, or NULL/""). */
void engine_run(JSContext *ctx, const char *recipes);
/* The same of a session that forks nothing, as the person's world runs: each unknown's example decides, and the person's
   acts are handed to it (engine_person_pointer) and stated as `person.act` notices. */
void engine_run_person_world(JSContext *ctx);

/* Install the Level-1 eviction seam, asked at each step boundary of the one-call driver. The host decides
   whether this engine should leave memory (only it sees the other engines and the summed working set); the
   engine decides when (the next boundary with no flow switched in, where every flow's state is in its own
   blob). A non-zero answer requests the park (engine_request_park), which writes every frontier member for the
   host to store, so it decides when the residue leaves memory, never how much of it survives. A host that has
   what it came for answers it too: there is no "stop driving" seam, because a driver that merely stopped would
   leave flows suspended mid-frame with replies outstanding, which flow_release asserts against. A host that
   never evicts installs nothing. */
void engine_set_park_hook(int (*want_park)(void));

/* Work this engine has performed: forks taken, flows created, jobs run and context switches, a lifetime sum.
   Exported so a host reporting on its run uses the same cadence quantity as the engine's own progress stream. */
long engine_sched_events(void);

/* How many times the scheduler's preempt policy was asked: suspend points reached, which differs from preempts
   wanted (JS_FlowPreemptStats) and rescans performed (solver/flow.h's `scanRivalRuns`). A lifetime count,
   never reset, so a rate is a difference between two censuses. It is the denominator of the hook cache's miss
   rate: flow_rival_of's one caller is that policy's rescan branch, which runs after this count is raised, and
   solver/result.c asserts `scanRivalRuns` never exceeds it. No policy reads it. */
uint64_t engine_preempt_asks(void);

/* Which key of the preempt hook's rival cache had moved when it missed; a partition of `scanRivalRuns`. The
   cache is keyed on the frontier generation or the incumbent's tenure (flow_running_switches), and the two
   misses call for different work: a generation miss is the page branching, a `cur` miss a rescan over an
   unmoved generation.
   A cached top-two fold does not answer a `cur` miss: the running family's notch moves members of other
   families relative to its own with no generation bump, and flow_pick_skipped drops the excluded member before
   weighing, so the old incumbent re-enters a population the pair never held. A sound fold retains the pair over the
   full eligible set and is used only when a recomputed weight strictly exceeds the retained third best, which
   bounds every other member because weights do not increase between generations. `both` counts intervals in
   which removing either invalidator alone would still have forced the walk.
   The raise sits in the rescan branch after the key compare, under the `cur != NULL` test that decides whether
   flow_rival_of runs, and solver/result.c asserts `gen + cur + both == scanRivalRuns` at the census. One
   struct and one call so the three are one sample. Lifetime counts, raised in every build like the total they
   partition; no policy reads them. */
typedef struct {
    uint64_t gen;    /* the frontier generation had moved and the incumbent had not */
    uint64_t cur;    /* the incumbent's tenure had changed and the generation had not */
    uint64_t both;   /* both had moved in one interval — neither invalidator alone explains this walk */
} EngineRivalMiss;
EngineRivalMiss engine_rival_miss(void);

/* The session: the same dispatch loop, stepped by its host instead of drained, so a host with other work
   between quanta (its message port, other engines, streamed findings) gets the cooperative-quantum return and
   then resumes the byte-identical frontier. engine_run is these entries in a loop. A step answers one of four
   values and every host keeps them apart: a yield and a stall ask for opposite things, and only the
   engine knows which it meant.
   Its answers are solver/step_answer.h's, which a host includes without this header. */
/* The cooperative slice, in engine work: retired opcodes and regexp back-edges plus host work charged in the
   opcode unit by its input (core/timing/thread_work.h). A thread-sharing floor, never a cap: nothing is dropped
   across it. 54000 units is about 12 ms of the native dev build at thread_work.h's 0.222 us per opcode, and it
   fits flow.c's per-residue census domain (at most 65536). */
#define ENGINE_QUANTUM_WORK ((int64_t)54000)
/* The pull: a fixed amount of engine work that Level 1 counts a document's service in and Level 2's optimism counts
   a code site's service in. CLAUDE.md's "a pull is one quantum of work" names the amount, not the slice: a count of
   pulls is a statistic over a fixed unit, so it may not move when the scheduler changes where its slices end. It
   equals today's slice, and stays fixed if the slice is retuned. */
#define ENGINE_PULL_WORK ((int64_t)54000)
/* Picks by where the picked member resumes (program start, other between-units rung, program frame, parked
   continuation, checkpoint), each [picks standing at a site with no service yet, picks]. A lifetime report. */
void engine_pick_fresh(long out[5][2]);
/* How often the slice's budget is asked, in interpreter dispatches (JSFlowControlHooks.budget_period, since
   quickjs.c includes no host header). The ask is a load and a compare, so the period only bounds the overshoot
   past the budget: at most one period, under 2% of the slice. The gate counts down, so it need not be a power
   of two. */
#define ENGINE_QUANTUM_ASK_EVERY 1024
/* Dev-build diagnostic margin, in scheduler events one step performs (forks + flows created + jobs run): a step
   that does this much without consulting the preempt hook has no suspend/resume seam on that path. It sits far
   above an ordinary step's few forks between suspend points. It truncates and drops nothing. */
#define ENGINE_SEAMLESS_EVENTS 1000
/* The same verdict in retired work: 400 slices of the flow's own work in one step with no seam offered. An
   interpreted stretch cannot reach it (the dispatch-counted budget raises within a slice), so what it names is
   host work charged by its input in one span with no rest point. Dev-build only; it truncates and drops nothing. */
#define ENGINE_SEAMLESS_STEP_WORK (ENGINE_QUANTUM_WORK * 400)
/* Whether the host owes anything: non-zero if any frontier member waits on something only the host can supply,
   the union of engine_pending_fetches and engine_host_requests read from the same registers, or a moment of a paced
   clock the host has yet to say real time reached (engine_paced_wait). It is the
   scheduler's last question before calling a frontier exhausted (STALLED rather than DONE), so a host does not
   report it; a host may still ask (the fixture's park hook does). */
int engine_host_owes(void);

/* The first frontier member that is neither held, cold, nor parked on a request the trusted zone refused (outstanding
   to its own flow, so the timeline is not torn down, and owed by nobody, because the joins skip a refused entry so it
   is not re-asked), or NULL. engine_host_owes answers 0 for a refused park; a NULL here says that 0 is final, a
   frontier that ranks last (`-inf`) and whose residue engine_sched_slice's close writes down. */
struct Flow *engine_frontier_unrested(void);

/* Mark this instance's document as one another instance holds a reference into (a WindowProxy), so its
   timelines may not run out: a peer can ask it something at any time, and a fresh flow seeded from the
   baseline would answer about a document in which none of the page's scripts ran. The last timeline reports
   itself host-owed (flow.h) instead of finishing and the session stalls instead of closing; a host-owed flow
   is out of the pick, so nothing spins, and the arriving operation resumes it. Raised by the host, which sees
   provisioning (another agent created this instance's navigable), and by core/frame/navigable.c when this
   document creates a navigable another agent hosts, whose `parent` or `opener` is then a proxy for it. It
   belongs to the instance, survives session boundaries and only rises (asserted). */
void engine_set_referenced(int referenced);
/* The flag above, for the ABI's readers. It is the one copy. */
int  engine_referenced(void);
/* Mark this instance's top-level traversable as presented in a window the person acts in, so its timeline may
   not run out while the window is open: like a referenced document's, the last timeline reports itself host-owed
   instead of finishing, and the person's next act or the host's stop resumes it. Stated by the host before
   qjs_begin, for the person's own world only. */
void engine_set_presented(void);
/* The zone's view state `records` (`len` bytes, core/frame/view_state.h's records) for the presented document:
   queued for its next task boundary, where its timeline applies them. Host time, between steps; only for a
   presented instance (asserted). The bytes are copied. */
void engine_view_state(const char *records, size_t len);
/* The person's back or forward button, a traversal of the presented traversable by `delta` (never 0) to an entry
   of its active document's, as the zone's session history found it: queued for the document's next task boundary,
   where its timeline runs §7.4.3 from the browser UI (core/frame/session_history.h). Host time, between steps;
   only for a presented instance (asserted). */
void engine_person_traverse(int32_t delta);
/* The person entered an address that differs from the presented document's in its fragment alone, as the zone's session
   history has it: queued for the document's next task boundary, where its timeline navigates to the fragment from the
   browser UI (HTML §7.4.2.3.3), or, where the page has moved its active entry meanwhile, states
   `navigation.restart` and the zone loads the address. Host time, between steps; only for a presented instance
   (asserted). `url` is copied. */
void engine_person_fragment(const char *url);
/* The person chose the editing command `command`, one of core/editing/editing_behavior.h's names, in the window's own
   menu, or its stop button, "Stop": queued for the document's next task boundary, where its timeline performs it as the
   command's key would, or stops the navigable's loading (core/frame/document_abort.h). Host time, between steps; only for a presented instance (asserted). `command` is copied. */
void engine_person_command(const char *command);
/* The person resized the window presenting this instance to display reading `display_call` (solver/env_record.h),
   which the record holds: queued for the document's next task boundary, where its timeline's top-level traversable
   moves to it. Host time, between steps; only for a presented instance (asserted). */
void engine_person_resize(uint32_t display_call);
/* A key the person pressed or released in the presented window, in UI Events §3.5.1 Interface KeyboardEvent's
   terms: the key and code values, the §3.5.2 location constant, the §7.3.1 legacy keyCode, the ENGINE_KEY_*
   modifiers held and locks on, whether it repeats, and the text the press enters ("" for a release and for a press
   that enters none). The strings are NUL-terminated and borrowed. */
#define ENGINE_KEY_SHIFT     1u
#define ENGINE_KEY_CONTROL   2u
#define ENGINE_KEY_ALT       4u
#define ENGINE_KEY_META      8u
#define ENGINE_KEY_ALT_GRAPH 16u
#define ENGINE_KEY_CAPS_LOCK 32u
#define ENGINE_KEY_NUM_LOCK  64u
#define ENGINE_KEY_ALL       127u
typedef struct {
    bool        pressed, repeat;
    const char *key, *code, *text;
    uint32_t    location, key_code, modifiers;
} EngineKey;
/* The person's key `k`, copied and queued for the document's next task boundary, where its timeline runs
   core/input/keyboard_event_manager.h's key. Host time, between steps; only for a presented instance (asserted). */
void engine_person_key(const EngineKey *k);
/* The person's mouse over a document: a move, a press or release of a button, or its leaving the document. */
typedef enum { ENGINE_POINTER_MOVE = 0, ENGINE_POINTER_PRESS, ENGINE_POINTER_RELEASE, ENGINE_POINTER_LEAVE } EnginePointerKind;
typedef struct {
    EnginePointerKind kind;
    double   client_x, client_y;       /* CSS pixels from the document's viewport's origin; outside it during a drag */
    double   screen_x, screen_y;       /* the same point on the screen */
    double   movement_x, movement_y;   /* a move: from the last act's screen point (Pointer Lock 2.0 §6) */
    int32_t  button;                   /* a press or release: UI Events' `button`; else 0 */
    uint32_t buttons;                  /* the buttons held after the act, UI Events' `buttons` */
    uint32_t modifiers;                /* the ENGINE_KEY_* held */
    int32_t  clicks;                   /* a press or release: the press's click count; else 0 */
    uint32_t act;                      /* the zone's number of the act, which its record states back */
} EnginePointer;
/* The person's pointer act `a` over document `doc` (an interned world.h document name), queued for that document's next
   task boundary, where the timeline runs core/input/mouse_event_manager.h's. Host time, between steps; only in the
   person's non-forking world (asserted). */
void engine_person_pointer(uint32_t doc, const EnginePointer *a);
/* Whether a move or a wheel the zone handed waits for its timeline, which takes one a frame (engine.c's engine_act_turn): the
   zone holds the next one until none does, and gathers the wheels, so a busy page's queue holds one at most between two
   presses. */
int engine_person_gathered_waiting(void);
/* How many of the person's acts have come to the running timeline: the ones it performed and, in the person's world, the ones
   waiting for it. */
int64_t engine_person_acts_come(void);
/* A mouse wheel the person turned over a document: the pointer's point, the delta in CSS pixels as WheelEvent states it
   (positive rightwards and downwards) and the ENGINE_KEY_* modifiers held. */
typedef struct {
    double   client_x, client_y, screen_x, screen_y, delta_x, delta_y;
    uint32_t modifiers;
} EngineWheel;
/* The person's wheel `w` over document `doc`, queued and routed as a pointer act is, for
   core/input/mouse_wheel_event_manager.h's wheel. Host time, between steps; only in the person's world (asserted). */
void engine_person_wheel(uint32_t doc, const EngineWheel *w);
/* The person left the presented top-level traversable by navigating it to a document another instance holds, or
   closed the window (`closed`), which quits the user agent. Queued for the next task boundary, where the timeline
   unloads the document left (HTML §7.4.6.1's deactivate a document for a cross-document navigation) or closes
   every top-level traversable this instance holds the active document of (§7.3.1.6's close a top-level
   traversable), and the window presents this instance no more. A navigation is handed to the presented instance
   only; a close to any instance of the person's world. The last act the zone hands an instance. Host time,
   between steps (asserted). */
void engine_person_leave(bool closed);
/* The person asked to close the browser (the window's close, SIGINT, SIGHUP): queued for the next task boundary, where
   the timeline runs HTML §7.4.2.4's check if unloading is canceled for each top-level traversable this instance holds
   the active document of, one after another, and states the outcome to the zone (core/frame/document_lifecycle.h).
   Nothing unloads; a leave with `closed` follows once every instance's check continued. Handed to any instance of the
   person's world. Host time, between steps (asserted). */
void engine_person_quit(void);
/* The person began a navigation of the presented top-level traversable from the browser UI: queued for the next task
   boundary, where the timeline runs HTML §7.4.2.2 navigate's in-parallel check if unloading is canceled over the
   active document's inclusive descendant navigables (core/frame/document_lifecycle.h), whose end it states to the
   zone. The traversable stays presented: a leave follows once the zone seats the navigation's document. Host time,
   between steps; only for a presented instance (asserted). */
void engine_person_navigate(void);
/* Whether a peer's reference, a window's presentation or the person's world this instance re-executes keeps its last
   timeline from finishing. */
int  engine_held_open(void);
/* This solving instance re-executes the person's presented world (solver/act_replay.h), stated before the frontier
   is seeded; the person's act that world performed, relayed (NULL, or why the record is refused); and that world's
   end. A relayed act and the end wake every timeline resting on the person. */
void        engine_replays_person(void);
const char *engine_person_act_relayed(const char *record);
void        engine_person_world_ended(void);
/* This instance's timelines keep real time: none reaches a timer's or a frame's moment ahead of its clock before the
   host says real time has (engine_paced_reached), so its page asks for nothing sooner than a browser's would. HTML
   §8.7 Timers and §8.1.7.3 state a wait there, which an instance not paced replaces by a jump: a solving world's
   clock is work alone, since what it asks is answered from a record or not sent. A timeline that must wait is
   host-owed, and the order of its tasks is the jump's: only when each runs differs. The host states it before the
   frontier is seeded, reads engine_paced_wait after a step that stalled, and alone reads a real clock. */
void engine_pace_clock(void);
bool engine_clock_paced(void);
/* The earliest moment, in milliseconds of the timeline's clock, a resting timeline waits for; 0 when none does. */
double engine_paced_wait(void);
/* Real time has reached moment `ms`: every timeline waiting for one no later goes on. Never lowered. */
void engine_paced_reached(double ms);
/* Whether the running timeline must wait before its clock moves to moment `ms`, which it then rests for. Asked by
   core/timing/event_loop.c of a deadline ahead of the clock. */
bool engine_paced_holds(double ms);
/* Whether a window presents this instance's top-level traversable (engine_set_presented). */
int  engine_presented(void);
/* Whether the document of `ctx` is the one that window shows: the active document of the session page's traversable, and
   not of an auxiliary one this agent also holds. */
bool engine_presents(JSContext *ctx);
struct SourceCutLog;
/* An arm forked off held snapshot `standby` (solver/source_cut.h), standing on frozen path `path` (borrowed;
   decide_blob_on_path) at the snapshot's cursor, assembled while the standby is switched in and returned with no
   flow switched in and the baseline shown, as it is on entry. `log` (borrowed, may be NULL) is the path's delivery log, which the arm's deliveries wait on
   (source_cut_hold_install). Called from the scheduler's pick, where no member is switched in. */
struct Flow *engine_cut_arm(JSContext *ctx, struct Flow *standby, const void *path, const struct SourceCutLog *log);

/* How another instance's flow stood when its act reached a timeline here: the navigation that produced a
   document, or the sending flow of a routed record. For a document it is stated by the host that provisioned
   it: the trusted zone's reach grade for the navigation (solver/pending.h's PROV_*, `observed` for a document a
   person named), whether that navigation was a drive of this tool's (`driven`), and whether its address rested
   on a pin (`pinned`).
   Each creating world names its own navigable, so each arrival is one document's. A document reached past a
   forced gate is evidence only that gate produced, so its timelines start with the navigation's marks
   (flow.h's flow_take_peer_marks): forced, pinned and driven carry into every request they make. */
typedef struct { int prov, driven, pinned; } EngineArrival;
/* The root document's arrival. engine_sched_begin's seed hook marks each root flow before its seed parks
   anything. Required before the first session (asserted there), stated once per instance and never changed
   (asserted), and it survives session boundaries, since a cold-resumed residue is the same arrival. */
void engine_set_arrival(EngineArrival a);
/* The wire spelling of an arrival, `<provenance>,<drive mark>,<witness mark>` in engine.h's PENDING_* words
   (none holds a comma), parsed for a host stating one (qjs_set_arrival, qjs_join). Anything else is fatal
   (CHECK): the release arm would grade a forced document's timelines as the page's own. */
EngineArrival engine_arrival_of_token(const char *token);
/* The one writer of that spelling, for the engine's records (engine_record_head) and a host standing in for a
   peer. CHECKs the fit. */
void engine_arrival_token(EngineArrival a, char *buf, size_t cap);

/* Install how the host pays what it owes, for the one-call driver (engine_run), which has no caller to return a
   stall to. The provider fills what engine_pending_fetches and engine_host_requests name and answers how many
   entries it filled, and what engine_pending_awaits names from the sends it took before. run_scheduler calls it
   after every engine_sched_step and asserts nothing was left outstanding but what `holds` (NULL: nothing) says
   it owes and writes at a later payment, as the trusted zone writes an answer at its due point; `holds` takes
   one line of either list. A stall with `filled == 0` ends the run, since nothing this host holds will move it. */
void engine_set_provider(int (*provide)(JSContext *ctx), int (*holds)(const char *line));
/* What the provider owes of engine_host_requests and answers at a later payment, asked of one `id<TAB>asker<TAB>op`
   record by the same completeness check (NULL: nothing), as `holds` is asked of the bill. */
void engine_set_provider_host_holds(int (*holds)(const char *record));

/* Begin a stepped session over `n` scripts. `forking` is the explore/verify policy engine_session_forks
   answers. `recipes` is the parked residue the host stored for this bundle (';'-joined records, solver/cold.h),
   or NULL/"" for none; it seeds the frontier instead of the boot flow, never beside it, because a resumed flow
   already re-runs the document under its recorded arms.
   `types[i]` is entry i's HTML §4.12.1.1 script type: a classic script runs in a preemptible program frame
   (JS_FlowNew) and completes with a value, a module is linked and evaluated (JS_FlowEvalModuleRecord) and completes
   with a promise, and the body cannot say which (top-level `await`).
   `bodies[i]` and `srcs[i]` are two independent items, source text and the HTML §8.1.4.1 "Scripts" base URL; an
   already-fetched external entry passes both, and an entry with no source text is refused. The rows are a host's
   synthesized program list, run in its own order with §3.1.7's `currentScript` null: a document's own scripts
   run as its parse task reaches them (engine_set_root_parse_task), and a session has rows or a parse task, not
   both. The arrays are borrowed for the life of the session. One session at a time (asserted). */
/* The root document's parse (core/loader/document_parse_task.h): a call task, queued at creation into every
   timeline engine_sched_begin's seed mints from the baseline, in place of a script inventory. Stated before the
   session; the session's end releases it. */
void engine_set_root_parse_task(JSContext *ctx, JSValueConst fn);
void engine_sched_begin(JSContext *ctx, char **bodies, char **srcs, const ScriptType *types, int n, int forking,
                        const char *recipes);
int  engine_sched_step(void);

/* Emit the periodic census for a host whose output is a stream of lines: @SWAP, @COLD, @HEAP, @WFQ, @FORKAT, in
 * that order, from the composers that put the same bytes on the result document. Call it after each step; it
 * decides whether a sample is due (`ENGINE_PROGRESS_WORK` units of engine work, `stepWork`, or a new @S candidate),
 * because a cadence in work performed belongs to the engine, and an elapsed-time cadence would describe the
 * machine. A host needs it because the result document is built only when the frontier drains or stalls, which
 * a real page may never do; rising or frozen counters tell exploration from one member holding the thread.
 * Callers are run_scheduler and test_forced.c's `--abi` arm. The wasm ABI hosts read the result document
 * instead, and engine_sched_step does not emit, so a console host is not handed a record stream. A sample is
 * O(frontier members) and weighs each member twice (solver/flow.h's FLOW_SCAN_CENSUS), visible as @WFQ's
 * `scanCensusWeights` against `scanNextWeights`.
 * Returns 1 when the lines went out and 0 when not due, so a line-stream host can emit its findings at the
 * census's instant. With `keep` non-NULL the five composed objects pass to it when the lines went out (it is
 * untouched when they did not), so that host hands them to main.c's qjs_emit_partial_census instead of composing
 * the frontier walks a second time; NULL frees them here. */
struct ResultCensus;
int engine_census_emit(struct ResultCensus *keep);
/* The scheduler event count (engine_sched_events) a host's next sample waits for: `least` events on, or half as many
   as the frontier has members. A sample walks the frontier, and a frontier grows by at most a member an event, so
   the samples of a run cost a fixed number of walks of its last frontier however large it grew. */
long engine_sample_events(long least);

/* End the session when the host stops stepping. Call it unconditionally where the host leaves its loop, never
 * behind `if (r != ENGINE_STEP_DONE)`. Only DONE closes a session by itself; any other exit leaves the hooks
 * installed and one flow switched in (its heap delta applied, its DOM nodes in the document, its decision
 * state in decide.c's globals), and a teardown would then release state the scheduler still holds, which
 * flow_release asserts against. Ending performs the ordinary suspend on the running flow, as a park does, so
 * the frontier left behind is a set of snapshots and nothing is dropped. After DONE it does nothing. */
void engine_sched_end(void);

/* Puts the heap and the document back at the agent's baseline for a host act that builds there: the flow
 * the scheduler holds across a yield (engine_sched_slice returns without switching it out) is switched out,
 * and the next slice picks as a session's first one does. A host-handed document's realm, tree and time
 * origin are baseline facts; built over a held flow's applied delta they would read that flow's writes (its
 * event-loop clock among them) while every flow layers its own delta over them. Requires a live session
 * and no flow running (the host's own time). */
void engine_host_baseline(void);

/* Join a second document of this agent (`qjs_join`): its scripts run on the frontier already running. An
 * instance is an origin-keyed agent cluster with one event loop, and a host-handed document is built at the
 * baseline, unlike an HTML §7.3.1.3 "Child navigables" document, which is built inside its creating flow and
 * whose scripts that flow queues (core/frame/navigable.c). A flow is a timeline of the whole agent, so `parse`,
 * the document's networking task (core/loader/document_parse_task.h's document_parse_task_new), is owed to every
 * flow on the frontier (asserted non-empty) and to every timeline minted from the baseline after this call, each
 * queueing it at a boundary of its own step, and no flow is added: each timeline builds the tree and runs its
 * scripts as its parser reaches them.
 * `cctx` is that document's realm, asserted to be the realm `doc` names; `parse` is borrowed. Requires a live
 * session and a document other than the session's (asserted). `arrival` is how this document was reached
 * (engine_set_arrival), so every flow takes that navigation's marks. */
void engine_join_document_parse(JSContext *cctx, uint32_t doc, JSValueConst parse, EngineArrival arrival);
/* Request the RAM-to-disk park. The host sees the pressure; the engine takes it at the first slice that schedules
   flows (a collection owed or standing takes the steps before it, each a collector slice answering
   ENGINE_STEP_YIELD), writes the park document (read by main.c's qjs_park_next) a quantum of members a step, each
   answering ENGINE_STEP_PARKING until the last answers ENGINE_STEP_DONE, and the flows' memory goes with the instance the host then tears down. Nothing is dropped:
   the residue comes back through the same admission step it left by. Requires a live session (asserted). */
void engine_request_park(void);
/* One member's write in a park (cold.c), funded at the RAM floor as a sale is: `begin` gives the sale's block back
   for the write, formed first where the floor will not hold it by moving written stubs' bytes and loose frozen
   segments to the disk tier, arms the refusal edge for those moves alone, and answers whether a block was held;
   `end`, handed that answer, disarms the edge and takes the block again out of what is left, sized by the write's
   span. Between steps, one write at a time (asserted). `census` answers the writes each arm funded, lifetime. */
int  engine_park_fund_begin(void);
void engine_park_fund_end(int funded);
void engine_park_fund_census(long *funded, long *unfunded);
/* Makes `f`, whose record the open park has written, an unwritten stub: its frames, heap and document deltas, pins and
   queued tasks are freed, and what the park's end still reads of it (its path, its trail, its messages) stays. */
void engine_park_give_back(struct Flow *f);
/* Sell the frontier's lowest-value flow as the RAM floor's reclaim does (engine_reclaim_tail), for an allocation
   made between steps: the host's result composition, which walks the frontier and so runs with the safepoint
   closed. The caller holds no position in the frontier. Returns 1 if a flow was sold, so the caller retries, and 0
   at the floor or with no session, where its own CHECK is the answer. */
int engine_reclaim_at_rest(void);
/* A host act between steps whose allocations the refusal edge funds, from engine_rest_arm to engine_rest_disarm:
   an allocation the allocator refuses there sells at rest, as engine_reclaim_at_rest does, and is asked again, so
   only the floor refuses it. The act holds no position in the frontier and builds only host records (stamp 0),
   which no sale reaches. Requires a live session, no flow stepping and no act already armed (asserted). */
void engine_rest_arm(void);
void engine_rest_disarm(void);
/* RAM pressure, the scheduler's policy for when the cold tail relocates: at rest between two steps, while the
   instance's live bytes (solver/c_alloc.h's c_alloc_live) stand above `share` permille of its known limit, the lowest-value
   flow is sold to the cold tier. The limit is solver/ram_limit.h's: the wasm build's maximum linear memory or the heap
   size its platform would grant now, or the native process's RLIMIT_AS or memory cgroup, or the address space at which the platform last refused to grow
   below either, read at each check; with none the census says `ramLimitSource`
   `{"none":1}` and only the refusal edge sells. The margin below the wall is room for the allocations that do not ask the edge, and for
   those made where the safepoint is closed. ENGINE_RAM_SHARE_DEFAULT is the share until a host states one, 1 to
   1000; a person states it to test_forced.c's native program as `--ram-share <permille>`.
   Named residual. Not covered: the shipped host's instances have no setting. Next diff builds: a qjs_set_ram_share
   export the native host calls from its stored settings. Absence shows as: every census of an apiclient-host run
   reading `ramShare` 850. */
/* A placeholder no real site chose: on https://excalidraw.com in Chrome 155 the limit held steady (heap plus room)
   while the footprint pressure's own sales added overran the margin it leaves, so no share is yet measured. */
#define ENGINE_RAM_SHARE_DEFAULT 850
void engine_set_ram_share(unsigned permille);
/* A host's forced pressure act: at every slice's pressure point every resting layout job pressure may shed is shed,
   whatever the live bytes, so a fixture can compare a run that re-derives with its no-pressure twin. */
void engine_force_layout_shed(void);
/* A composition between steps (the census lines, the result document), whose allocations cannot sell a flow
   because its walks hold the frontier with the safepoint closed. `compose` builds the whole of it and answers 1,
   or answers 0 having released every piece when a block was refused; `need` is the caller's record of the last fitted composition's allocation
   span, which funds the first attempt and is rewritten when one fits. Each attempt is funded first: the platform's
   limit is read again and members are sold or moved at rest (engine_reclaim_at_rest) until the target in pages
   fits, the target doubling past every refused attempt's span, so the attempts are bounded by the need's bit
   length. Returns 1 once composed; 0 when an attempt made at the floor was refused too, where the caller's CHECK is
   the answer. The census's restCompositions, restComposeAttempts and restComposeAttemptsMax count the attempts,
   and restRefusals, restRefusedBits (engine_rest_refused_json, by the refused request's bit length) and the last
   refusal's sizes (solver/ram_limit.h's ram_sizes_read, read at it) the refused ones. The caller holds no position
   in the frontier. */
int engine_compose_at_rest(int (*compose)(void *arg), void *arg, size_t *need);
#define ENGINE_REST_REFUSED_JSON_MAX 2048
void engine_rest_refused_json(char *buf, size_t cap);
/* Whether this whole frontier was written out rather than drained. The instance teardown's asserts (main.c)
   read it: owed replies and outstanding synchronous requests are re-issued by each recipe's replay, so neither
   is a dropped work item. It is engine-wide; a single flow's release asks the flow's own `paged`
   (solver/flow.h), because a partial self-park writes a tail while the rest keeps running. */
int  engine_frontier_paged(void);
/* Whether the frontier is being written down, between the step that began it and the one that answers DONE. */
bool engine_parking(void);
/* Why this session's residue was written, for the result document's `_parkWhy`: "refused" when the whole frontier
   was written because every member rests on a request the trusted zone or this engine refused (nothing but a
   change of egress policy or of program can move it), "requested" when the residue holds members written for
   any other reason (the host's park, a sale at the RAM floor), and "none" when nothing was written. */
const char *engine_park_why(void);

/* `{kind:{"steps":…,"widestUs":…,"widestWork":…}}` over the kinds of step: one that ran flows, a collection, a RAM
   relief, a park. The widest is on the pricing clock and `widestWork` is that step's service and residency work, so a
   pass that holds the thread uncharged reads as a wide step of little work; the stretch census sees only turns, which a park and a
   relief are not. Static storage. */
const char *engine_step_widest_json(void);

/* Park the running flow on a fetch only the trusted host can make. The reply arrives later through
   engine_provide, and until then the flow cannot finish, which keeps reply-gated code reachable. The park is
   on the flow's own register because the reaction the resolve enqueues belongs to that flow and its delta. */
void engine_pending_fetch_url(JSContext *ctx, JSValueConst resolve, JSValueConst value,
                              const FetchRequest *req);
/* Abort that park (core/fetch/fetch.h's FetchProvider `cancel`): the running flow's still-owed entry whose
   resolve is `deliver` leaves its register. The request stays with the zone, which was handed it at the park,
   and its reply reaches no flow that let go of it. A park already answered, or absent, is left as it is. */
void engine_pending_fetch_cancel(JSContext *ctx, JSValueConst deliver);
/* The same park for an import's module fetch (HTML §8.1.6.7.3 HostLoadImportedModule's fetch a single imported
   module script), issued only for a module map entry the map does not hold: the delivery calls `settle`, the
   entry's processResponseConsumeBody (core/loader/module_map.h), with the reply record or a failure's null. */
void engine_pending_module_url(JSContext *ctx, JSValueConst settle, const char *url);
/* The same park for a browser algorithm's own subresource fetch: HTML §4.2.4.3 "Fetching and processing a
   resource from a link element"'s built link types and HTML §4.8.4.3.5 "Updating the image data". The reply
   record goes to that algorithm's completion steps and nothing is queued as a program (solver/pending.h's
   FLOW_PENDING_RESOURCE): HTML §4.6.8.20 Link type "preload" fills the preload cache, HTML §4.6.8.12 Link type
   "modulepreload" fills the module map "already ready (but not evaluated)", and §4.8.4.3.5 decodes an image.
   `deliver` is called for a failure too, because HTML §4.6.8.12 step 14.1's `error` event and §4.6.8.20's
   network-error branch are the failure arm, and they live at the element. */
void engine_pending_resource_url(JSContext *ctx, JSValueConst deliver, const FetchRequest *req);
/* Abort that park, as engine_pending_fetch_cancel aborts a fetch()'s: the running flow's still-owed entry
   whose completion steps are `deliver` leaves its register. WebSockets §3.1's close() on a connection not yet
   established fails it, which ends the handshake's fetch. */
void engine_pending_resource_cancel(JSContext *ctx, JSValueConst deliver);
/* Called with an agent's realm when that agent's program has run (HTML §10.2.4 Processing model's run a worker:
   after "run the classic script script" or "run the module script", the ports' queues are enabled): `ran` true,
   with a module's evaluation promise in `evaluation` (JS_UNDEFINED for a classic script), or `ran` false for a
   module that did not parse (onComplete's null-script arm). One hook, set by core/workers/worker.c; NULL clears
   it. */
void engine_set_agent_program_done_hook(void (*hook)(JSContext *realm, bool ran, JSValueConst evaluation));
/* Whether a member can be handed the thread now (flow_next_to_run with no incumbent finds one): 0 for an empty
   frontier and a fully host-owed one alike, since neither can convert a slice into work. It reads runnable
   members, not flow_best, because a stall code says "pay me" and host-owed marks last until the host acts. The
   trusted zone's Level-1 order ranks a non-runnable engine last (-Infinity) and reads nothing else of this
   frontier's order: no flow weight crosses documents. */
int engine_runnable(void);
/* The instance's two accounts of engine work, lifetime counters never reset at a session boundary.
   Retired: what its flows' paths cost. It moves a path's clock, coordinate and stand, the same on every host and at a replay.
   Served: what the thread did for the flow that held it. The slice, a rest, the share, the turn, the site and Level 1, which
   divides a document's novel value by it, count this one.
   They differ by layout's and style's answers (core/layout/layout_cost.h). The flow that computes one is served as it does, and
   a path retires what an answer cost when it reads it, so a path that reads what another flow computed moves its clock and is
   served nothing. Work computed is work served: at every step's end served is retired, and computed, less paid (asserted).
   `engine_service_work` is what is banked, between steps; the other two count what stands in the interpreter as well. */
int64_t engine_service_work(void);
int64_t engine_work_retired(void);
int64_t engine_thread_work(void);
/* Whether a step of a flow is open: what is computed or read outside one (the host's own hit test or picture between two
   slices) is on neither account. */
bool engine_in_step(void);
/* The modelled network latency in engine work: a network answer is due this far along its flow's reply clock past
   the point its request was sent, whole, whatever its size. Requests share nothing: several sent together are due
   together, as over one multiplexed connection of unlimited bandwidth, and one sent after another's answer is due a
   whole latency later. A placeholder heuristic with no evidence: 50 ms at core/timing/event_loop.h's
   EVENT_LOOP_WORK_PER_MS. The evidence that would set it is the distribution of
   request-to-response-end times in the Chromium captures of real target pages, converted at that rate. */
#define ENGINE_REPLY_LATENCY_WORK 5000000
struct Flow;
/* A flow's reply clock (its path counters' path_work plus reply_skip, plus what the open step has run for the running
   flow): where on its own path its network answers land, so a reply's arrival point does not depend on what its
   siblings run or how fast the wire answered. `engine_reply_due` is the due point of an answer asked now.
   `engine_reply_wait` moves the running flow's reply clock `work` units on: the event loop's jump to a deadline
   (core/timing/event_loop.c's event_loop_advance_to) is a wait the network spends too. */
int64_t engine_reply_clock(const struct Flow *f);
int64_t engine_reply_due(const struct Flow *f);
/* The running flow `f`'s earliest peer arrival still ahead of its reply clock: a routed record at its delivery
   queue's head, a peer's operation at its operation queue's head, or the operation a replay owes next, whose due
   point (its take point for an owed one) lies past the clock. Answers 0 for none; else 1, with the point at `*due`
   and in `name` (`cap` bytes) the key the arrival's take lands under, which names the arrival in the deadline race
   (core/timing/event_loop.c's event_loop_deadline_first). */
int engine_peer_arrival_ahead(const struct Flow *f, int64_t *due, char *name, size_t cap);
/* The example `f`'s path holds for the peer arrival named `name` (engine_peer_arrival_ahead's name), a source the
   deadline race mints once: whether it is held, and then its value at `*at`. engine_peer_arrival_hold is the mint's
   one write, of an arrival not yet held. */
bool engine_peer_arrival_held(const struct Flow *f, const char *name, double *at);
/* Whether an arrival still to come to the running flow (a register entry not yet delivered, or a peer's record or
   operation ahead) can run the page's code when it is delivered: a program's bytes, a peer's task, a fetch() reply
   whose settle runs it (fetch_delivery_runs_page_code), or a reply whose listeners are not inspected. False means
   no delivery runs page code; one may still settle a promise the page holds, which page code can then observe. */
bool engine_arrivals_run_page_code(JSContext *ctx);
/* The running flow's framed coordinate now (flow.h's `framed_work`, with what its open step has run under a page
   frame): it moves exactly when the page's code runs. */
int64_t engine_framed_coord(void);
void engine_peer_arrival_hold(struct Flow *f, const char *name, double at);
/* Gives the register entry `e` of the running flow `f` the due point of an answer asked now and the event loop's
   moment of the ask (solver/pending.h's PEND_DUE and PEND_ASKED_AT), which the deadline race reads as the earliest
   moment the answer can arrive. */
void engine_reply_owe(JSContext *ctx, struct Flow *f, JSValueConst e);
/* HTML §13.2.8 "Speculative HTML parsing": a document's speculative parser reads ahead of its parser over the same
   response, so an element of that markup finds its request sent when the speculative parser began, however late the
   parser reaches it. Between the two calls the running flow reads such markup, and a request the speculative parser
   makes too (a script's, a link's, an image's) has its due point counted from `at`, that beginning on the flow's
   reply clock. A script's own insertions, a module's imports and document.write's characters stand in no such span:
   each is asked for where it runs. `engine_speculative_at` is the standing span's, for work the markup queues (HTML
   §4.8.4.3.5's microtask), which takes it along.
   Named residual. Not covered: the request reaches the host at the parser's ask, not at the speculative parser's.
   Next diff builds: the speculative parser's requests, from core/html/html_preload_scanner.h's scan, stated to the
   host when the parse opens. Absence shows as: a page of parsing-blocking scripts with no `<link rel=preload>`
   sending each request only after the script before it has run. */
#define ENGINE_NOT_SPECULATED ((int64_t)-1)
void engine_speculative_begin(int64_t at);
int64_t engine_speculative_at(void);
void engine_speculative_end(void);
void engine_reply_wait(struct Flow *f, int64_t work);
/* The running flow `f`'s current unit begins at its reply clock now (flow.h's `task_at`), HTML §8.1.7.3 Processing
   model step 2.2's taskStartTime: asked where a rung begins a unit and where the event loop's jump to a deadline
   makes that deadline's task due. A peer arrival due before it was queued when step 2.1 chose that task. */
void engine_task_begins(struct Flow *f);
/* The running flow's reply clock as the decimal a notice states it in, the point on the emitting path a peer's
   due point is placed by; 0 for a pre-boot baseline act, which precedes every path. ENGINE_CLOCK_TOKEN_CAP holds
   any int64_t. CHECKs that a flow is running once a session has begun. */
#define ENGINE_CLOCK_TOKEN_CAP 24
void engine_notice_clock(char buf[ENGINE_CLOCK_TOKEN_CAP]);

/* The disk tier a written stub's bytes and a frozen heap segment's entries move to at the RAM floor and are read
   back from within the session (engine.c's engine_reclaim_tail, engine_sale_restore, cow.c's chain fill): a file
   in the native host, IndexedDB in the extension. `write` stores the `n` parts, names the entry in `*key` (never
   0) and answers 0, allocating nothing (it runs at the allocator's floor); `read` fills each part's buffer with
   the bytes stored under `key` from byte `off` of the entry on and answers 0, allocating nothing; `drop` forgets
   `key`, an entry of `len` bytes. The host installs it before the first session. */
typedef struct { const uint8_t *b; size_t n; } EngineSpillPart;
typedef struct {
    int (*write)(const EngineSpillPart *parts, int n, uint64_t *key);
    int (*read)(uint64_t key, size_t off, uint8_t *const *bufs, const size_t *lens, int n);
    void (*drop)(uint64_t key, size_t len);
} EngineSpillStore;
void engine_set_spill_store(const EngineSpillStore *store);
/* The installed store's three answers: `engine_spill_write` answers -1 with no store installed or a refusal;
   `engine_spill_read` CHECKs the read, since the entry is the only copy of what it holds. */
int  engine_spill_write(const EngineSpillPart *parts, int n, uint64_t *key);
void engine_spill_read(uint64_t key, size_t off, uint8_t *buf, size_t len);
/* Forgets what the disk tier holds under `key`, `len` bytes (a written stub released with its bytes there). */
void engine_spill_drop(uint64_t key, size_t len);
/* The work residency caused, banked apart from engine_service_work: the collector's in a residency-owed collection
   (solver/engine.c's engine_collect_slice), and the host work of residency spans (core/timing/thread_work.h),
   lifetime. */
int64_t engine_residency_work(void);
/* Lifetime: root module rows whose parse finished, the source bytes of those bodies, and root modules evaluated
   from a record another flow's parse produced. */
long    engine_module_compiles(void);
int64_t engine_module_compile_bytes(void);
long    engine_module_parse_shared(void);
/* Lifetime: imports' module fetches parked, one per world whose own module map lacked the entry. */
long    engine_module_fetch_parks(void);
/* Lifetime, for a root module row: the worlds that reached its compile arm, the modules whose evaluation started,
   and the source bytes the tokenizer consumed over every compile stint. */
long    engine_module_rows_reached(void);
long    engine_module_starts(void);
int64_t engine_module_parse_bytes(void);
/* Lifetime: the row compiles' work, paid from a body's record or run in a stint (a report). */
int64_t engine_row_compile_work(void);
/* Issue a synchronous request only the host can answer (see engine.c) and return its id; the asking step
   machine returns JS_STEP_YIELD and the flow suspends until the answer lands while siblings run. The id is the
   rendezvous, never the request text: the answer is computed under the asking flow's world, so two identical
   questions from two flows have two answers. */
uint32_t engine_host_request(JSContext *ctx, const char *op);
/* The same rendezvous, with the running flow NOT blocked on it: XHR §3.5.6's asynchronous send() fetches in
   parallel, so the flow runs on and, when the answer lands, `deliver` is called with it as a task of this flow
   (Fetch §4.1 "Main fetch"'s processResponse is queued on the networking task source). The entry is the
   flow's own, forked per arm as every rendezvous is; the flow cannot finish while it is owed. Returns the
   machine name, which the caller keeps as its fetch controller for engine_host_withdraw. */
uint32_t engine_host_request_async(JSContext *ctx, const char *op, JSValueConst deliver);
/* States what Fetch's report timing names the send `req` by, just asked in parallel: its initiator type, and its URL,
   a String or an unknown (borrowed). Its reply's delivery makes the resource timing entry. */
void engine_host_request_timing(JSContext *ctx, uint32_t req, const char *initiator, JSValueConst url);
/* Fetch §2 Infrastructure's abort or terminate of the controller `req` names, from the page's own code on the
   flow that holds it (XHR §3.5.7 "The abort() method" step 1, §3.5.1 "The open() method" step 10): the
   running flow's async rendezvous whose machine name is `req` leaves its register. The send was handed to the
   zone at its park (Fetch §4.1 "Main fetch" runs in parallel), so it stays listed until the zone answers, and
   that answer reaches no flow. An answer that has landed but not been delivered is dropped with the entry.
   Returns 1 if an entry was withdrawn. */
int      engine_host_withdraw(JSContext *ctx, uint32_t req);
/* Cancel the register entry at `slot` of `f` (Fetch §2 Infrastructure: its controller is canceled): it leaves
   the register with any answer already on it. A park's request and an async send's both stay with the zone,
   which was handed them at the park. A blocking rendezvous cannot be cancelled here (asserted): its flow runs
   no code that could ask. */
void     engine_cancel_entry(JSContext *ctx, struct Flow *f, int slot);
/* Whether request `req` has been answered. `*out` is borrowed, so a machine re-entered before it is ready to
   consume may read it again. It reports the answer's arrival, whatever its completion type. */
int      engine_host_answered(uint32_t req, JSValueConst *out);

/* An answer is a completion (ECMA-262 6.2.4), not a value: a peer resolves a cross-instance operation by
 * running a program, which may throw, and a channel without the type would deliver a throw as `undefined` and
 * skip the asker's `catch`. So every delivery and take states the type. A thrown Error crosses as a name
 * (remote_object.h) like any object. */
enum { ENGINE_COMPLETION_NORMAL, ENGINE_COMPLETION_THROW,
       /* The trusted zone refused the operation, so nobody asked the peer and its answer is unknown: the
          failure arm of a declined cross-agent operation (flow_decline_fork). It never crosses the wire; the
          asking machine builds an absent value of its member's type (engine_host_declined). */
       ENGINE_COMPLETION_DECLINED };

/* Take the answer, removing the request from the register. The caller owns the returned value, and
   `*pcompletion` (required) says whether it is a result or a thrown value to re-raise. */
JSValue  engine_host_take(JSContext *ctx, uint32_t req, int *pcompletion);
/* Take the answer as the completion it is, for a cross-instance step machine: a normal value goes to
   `*presult` and returns JS_STEP_DONE; a throw is re-raised in the asking flow at the parked call site, as a
   local operation would raise it, and returns JS_STEP_ABRUPT (quickjs-step.h). */
int      engine_host_take_completion(JSContext *ctx, uint32_t req, JSValue *presult);
/* Whether the answer on request `req` of the running flow is ENGINE_COMPLETION_DECLINED. Asked by a cross-agent
   operation's machine after engine_host_answered and before the take, because only that machine knows the
   type the absent value must have; engine_host_take_completion refuses such an answer. */
int      engine_host_declined(uint32_t req);

/* Withdraw a rendezvous at its asker's teardown: Fetch §2 Infrastructure's "To terminate a fetch controller
 * controller, set controller's state to 'terminated'", for XHR §3.2 "Garbage collection" when a synchronous
 * send's machine is torn down with its request outstanding. A flow with an unanswered synchronous request is
 * blocked (pending_blocked) until a host event, so a destroyed machine's entry would leave the flow blocked
 * forever by nobody; this removes the entry and runs flow_clear_host_owed, so the flow is askable on the next
 * pick with its snapshot untouched. It walks the frontier by the host's name, since a teardown need not run on
 * the holding flow. A withdrawal the page makes is engine_host_withdraw, on its own flow.
 *   It is terminate, not abort: terminate carries no error, and at these callers nothing is left to catch one.
 * The send stays with the zone, which was handed it at the park, and its answer finds no register:
 * engine_host_answer returns 0. Withdrawals are counted (EngineFrontierCensus's host_terminated). */
void     engine_host_terminate(JSContext *ctx, uint32_t req);

/* Who computed an answer; a parameter because the two have different multiplicities. A host answer is a value
 * the trusted zone computed itself (a load, an XHR fetch), so there is exactly one, and a second is the zone's
 * bug. A peer answer is a completion one of another instance's timelines produced by running a program, so one
 * question has N true answers, and the asking flow forks one arm per distinct answer (engine.c). The caller
 * states it because sniffing the op text would be a recognizer. */
enum { ENGINE_ANSWER_HOST, ENGINE_ANSWER_PEER };

/* Deliver an answer, routed by id to one call site (never broadcast like a fetched body). Returns 0 when the
   asking flow is gone, which means nobody is waiting. `world` names the timeline that computed the answer in
   world_serialize's grammar: required for ENGINE_ANSWER_PEER, so N true answers are told apart from one answer
   relayed twice, and NULL for ENGINE_ANSWER_HOST, which has no flow to name. `marks` is that timeline's
   arrival word (engine_arrival_token), present exactly when `world` is; the arm that takes the answer takes it.
   `sent` is the answering timeline's reply clock at its answer, WORLD_AT_NONE exactly when `world` is NULL. */
int      engine_host_answer(JSContext *ctx, uint32_t req, const char *world, const char *marks, int64_t sent,
                            JSValueConst value, int completion, int source);
/* The trusted zone's answer to a rendezvous that is a network send (XHR §3.5.6's fetch, an `xhr.send` op): its reply
   record `value`, whose body is null for the network error, and the statements engine_provide takes, `how`
   (solver/reply_record.h's words), `grants` (its grants text) and `reach` (a provenance word). Recorded in the reply store under the request's
   identity and stamped on the asking entry, whose flow's trail then names it, and delivered as a host answer,
   the network error as JS_NULL. Returns engine_host_answer's answer. A send's answer arrives through here only, and nothing else does. */
int      engine_host_reply(JSContext *ctx, uint32_t req, const char *how, const char *grants, const char *reach,
                           JSValueConst value);
/* The peer's word that no timeline holding the rendezvous `req` names will answer again (`remoteop.exhausted`).
   Marks every entry of the request; an unanswered one, a standby or an issuer nothing answered, retires at its
   flow's next step. Returns how many waiting entries it reached. */
int      engine_host_exhausted(JSContext *ctx, uint32_t req);
/* What the host still owes, as `id<TAB>asker<TAB>op` lines, `asker` naming the asking document as the fetch
   bill's ASKERS does. Pulled each step and not deduped (see engine_retract_operations). */
const char *engine_host_requests(void);

/* Emit a one-way notice to the host: never answered, so never a suspend. HTML §4.8.5 creates a child navigable
   inside the insertion steps, which cannot ask anything, so its name is minted here (world.h) and the host is
   told. A notice is immutable once sent, so nothing un-sends it when the flow parks or is outranked, and it
   needs no COW capture. */
void        engine_host_notify(JSContext *ctx, const char *op);
/* The same for a routed record (engine_record_head), which the running flow's path sends a peer once: a member the
   pager rebuilt re-executes the call without sending, since its first run sent the record in this session.
   Named residual. Not covered: a member resumed from a park sends again what the earlier session sent, and its peer,
   resumed from its own park, holds that record too. Next diff builds: the park stating whether the peer's document was
   parked with it, and the resumed member withholding as a rebuilt one does. Absence shows as: a resumed peer's
   listener called twice for one post. */
void        engine_routed_notify(JSContext *ctx, const char *op);
/* Drain the notices posted since the last call, newline-joined; "" when there are none. */
const char *engine_host_notices(void);

/* Build a TAB-delimited notice record from `op` and its fields, sized exactly; the caller frees. It replaces a
   format string beside a hand-computed slack constant, which drift apart and let snprintf truncate silently.
   `nfields` is the caller's `sizeof a / sizeof a[0]`, never a NULL terminator, so a field added to the array
   is counted by the same edit (a variadic list missing its terminator is undefined behaviour the optimiser
   exploits). No field may hold a TAB or a newline, since either would shift every later field past a reader's
   count; both are asserted here. A value that may hold one crosses encoded (navigable_notice.h's BASE64). */
char       *engine_notice_build(const char *op, const char *const *fields, size_t nfields);

/* Announce the death of worlds: one `world.gone<TAB><world name>` notice per name, the one writer of that
   record. Names come from world_flow_gone (a flow left the frontier) or world_session_gone (the whole frontier
   parked); both are lists because a death frees every ancestor whose last live descendant it was. It is a
   notice because nothing waits on it. The trusted zone broadcasts it to every other instance: the sender does
   not track which peers a flow reached, since releasing a world with no segment is a no-op (world.h). */
void        engine_notify_worlds_gone(JSContext *ctx, const char *const *names, int n);

/* Announce, at the park, each foreign world segment the residue carries: one `world.parked<TAB><world vector>`
 * notice per segment. A `world.gone` is broadcast only to live instances, so a death announced while this
 * document is cold would miss it and the resuming instance would hold a dead world's segment for the rest of
 * its process. The trusted zone, which knows the instance is parked, holds deaths for exactly the worlds this
 * record names. */
void        engine_notify_worlds_parked(JSContext *ctx, const char *const *vectors, int n);

/* Hand back every cross-agent operation this instance was asked: one `remoteop.retracted<TAB><token>` notice
 * per distinct token, taken at the park before the residue is written, so no member owes an answer when it
 * returns and the park's asserts stay at full strength. A started operation is handed back like a queued one:
 * its partial work is the parked flow's own COW delta, and what the peer is owed is a call (HTML §7.2.1.3.5
 * "CrossOriginGet ( O, P, Receiver )" ends "Return ? Call(getter, Receiver)"), which the re-ask makes once.
 *   The notice belongs to the last holder leaving: an operation is attached to every live timeline
 * (engine_perform), and a notice sent while another timeline holds it would make the zone forget a token that
 * timeline is about to answer under.
 *   It is returned rather than parked because a token is minted by the zone, names an entry in its in-memory
 * routing table and has no generation, so it does not outlive the zone session, while a residue does. Within
 * the session the asker is still suspended and the zone re-asks; after a restart the asker's own recipe
 * re-issues the request. The zone suppresses re-asking a carried request (an operation has the page's side
 * effects); this notice lifts that, and engine_host_requests, which does not dedupe, reports it again. */
void        engine_retract_operations(JSContext *ctx);

/* What the hand-back did, as lifetime counts taken at the retraction so they agree with the notices sent.
   `flows` is how many members held a question, `started` how many program rows were returned, `handed_back`
   how many notices left (distinct questions, not holders). `handed_back` equal to `flows` on a forked frontier
   means the last-holder rule is not being applied. */
void        engine_retract_census(long *flows, long *started, long *handed_back);

/* Inbound: a peer says one of its worlds is gone, so the segment this instance holds for it can go. It seeds
   no work. */
void engine_world_gone(JSContext *ctx, const char *world);
/* Inbound: a record another instance emitted as a notice, routed here by the trusted zone because this
   instance holds the document it names, with the sender's origin stamped by that zone (SECURITY.md: the
   untrusted engine may not compute it). It becomes a work item of every live timeline of the receiving
   document, and each flow delivers it in its own world when next run, because the page's `message` listener
   lives in the delta of the flow that registered it. The sender's world contributes its segment in this
   instance (engine.c states the conjunction and crashes on the part not yet built). The frontier is the only
   inbound queue. `due` is the zone's point on this instance's reply clocks (engine_reply_clock) at which the
   record arrives: a timeline delivers it once its own clock has reached that point, as a network answer lands,
   and may be negative where the sender's post precedes this instance's origin. `sent` is the sender's own reply
   clock at the notice, which the zone read off it: the point the record's world vector names (world.h's
   WORLD_AT_NONE). A record whose vector or point is malformed is refused and counted. */
void engine_route(JSContext *ctx, const char *record, const char *sender_origin, int64_t due, int64_t sent);

struct FlowArrival;
/* Put a routed record the cold tier rebuilt back on flow `f`'s delivery queue, registering its arrival on the
   ledger (engine_routed_census's `zero_delivery`, keyed on record text) in the same call. The pair is one entry
   so it cannot be separated: an unregistered push would fire `routed_rec_admitted`'s abort a session later. It
   registers before it attaches, as engine_route does, so a record whose attach aborts still counts. A rebuilt
   record is a new arrival: the ledger is process-lifetime and a park crosses a process, so a residue resumed
   and never delivered is a loss this census states. `at` is its points as the park wrote them. */
void engine_routed_rebuilt(JSContext *ctx, struct Flow *f, const char *record, const char *sender_origin,
                           struct FlowArrival at);
/* Append an operation the cold tier read off `f`'s path to its log (flow.h's `op_log`), taken at reply clock `at`
   and asked at the asker's point `sent`: `performed` when the member is restored and its parked run had performed
   it, so its delta holds what the program did, and `handed_back` (only with `performed`) when its program had not
   answered at the park; owed otherwise. */
void engine_perform_rebuilt(struct Flow *f, const char *record, int64_t at, int64_t sent, bool performed,
                            bool handed_back);
/* Append a question `f`'s path held queued when its park handed it back (flow.h's `op_back`), as the cold tier read
   it, in queue order. */
void engine_perform_back_rebuilt(struct Flow *f, const char *record);
/* An entry of `f`'s journal as the cold tier read it (solver/journal.h), each kind in the order the park wrote it: a join
   of the document `name` (its world-registry name) due at reply clock `due`, `taken` where the member is restored past
   its take; and a refusal `why` of the park at `slot`, whose request was `req` (`method url`), recorded by another
   build's run when `foreign`. */
void engine_join_rebuilt(struct Flow *f, const char *name, int64_t due, bool taken);
void engine_refusal_rebuilt(struct Flow *f, int64_t slot, int64_t due, const char *req, const char *why, bool foreign);
/* A candidate `f` standing on a route whose path took the operations `log` at the reply clocks `at`, asked at the
   points `sent` (`n` of them, its flow.h `op_log`, `op_at` and `op_sent`): those past what `f` already holds (a cut
   arm holds its snapshot's, a prefix, whose entries past `op_done` its snapshot's replay still owed) are owed to its
   replay. */
void engine_perform_route_owed(struct Flow *f, char *const *log, const int64_t *at, const int64_t *sent, int n);
/* …and the joins that route's path was handed, `route`, in place of `f`'s own of the same documents; one the route never
   was is taken after them. */
void engine_join_route_owed(struct Flow *f, const Journal *route);
/* Writes where the page's own run stands (flow.h's flow_page_run) as one JSON object at the end of `b`: how many paths are
   of it; what the furthest is doing (waiting for an answer, compiling, running, or rebuilding, which runs its path again up
   to where it stood), or was when it was stored, and whether the cold tier holds it, as the session's close leaves every path;
   its work, the requests it made and the person's acts it took
   again, out of those it was given; the request or operation it waits for; what its class was served, an open step's work
   left out; where none stands, why the last one left; and the uncaught errors the page's own run reported. */
void engine_page_run_json(JsonBuf *b);
/* A member the cold tier restored stands at a cursor its prefix advanced in the session that parked it: the rows
   it left and the deepest program it started are this document's, raised into the row census (the deepest row
   left, the deepest program started) as ENGINE_LEAVE_ROW and the compile raise them for a cursor moved here. */
void engine_rows_restored(const struct Flow *f);
/* …and a drive the cold tier restored with a claim no body was handed yet opens the routing latch, so the body its
   own run builds is handed to it (engine_orphan_born), as a sale's rebuild opens it. */
void engine_drive_restored(const struct Flow *f);
/* Whether `hash` is a name a chain of drives calls the closure `fn` by: its own (JS_OrphanClosureName), which a take
   records, or its body's (JS_OrphanHash), which a listener's act does, since a listener is found again by its target
   and its body and not by how many closures the path made. */
bool engine_drive_named(JSContext *ctx, JSValueConst fn, uint64_t hash);
void engine_nest_ran(JSContext *ctx);

/* Inbound: a cross-agent operation (core/frame/remote_op.h) another instance's flow is parked on, routed here
   because this instance holds the document it names. It is attached to every live timeline, because one
   question has an answer per timeline. Each flow performs it as its own next program (a peer answers by
   running one, never by reading a property from C) and emits the completion as a notice naming `token`, which
   the zone routes back to the asker. `token` is the zone's rendezvous, opaque here, since a request id is
   unique only inside the instance that minted it. `due` is the zone's point on this instance's reply clocks at
   which the question arrives, as engine_route's is: a timeline takes it once its own clock has reached that
   point, and `sent` the asker's own clock at the ask, as engine_route's is. Nothing runs inside this call. */
void engine_perform(JSContext *ctx, const char *token, const char *record, int64_t due, int64_t sent);

/* What the ask side did, as lifetime counts. `asks` is how many cross-agent operations reached this instance,
 * raised before any check can refuse them; `attached` is how many (operation, timeline) pairs engine_perform
 * made; `inherited` is how many fork arms began holding a question their parent held. Together they split a
 * zero `flows` in engine_retract_census three ways: nothing arrived; every live timeline contradicted the
 * addressee; or every holder left before the park. `flows <= attached + inherited` is asserted in
 * test_forced.c's park ladder, since a holder got its question one of those two ways. `attached` and `asks`
 * have no order, since one arrival attaches to every live timeline. */
void        engine_perform_census(long *asks, long *attached, long *inherited);

/* Which timeline of `doc_name` flow `f` has already committed to: the addressee a cross-agent operation
 * carries, read from the commitment record (flow.h). Heap; the caller frees. NULL means the flow addresses
 * nobody, which is common and positive. The asker states it because the receiver holds the flows but not the
 * commitment: once a flow takes a peer answer it is in that sending world (engine.c's answer_commit_taken), so
 * its next operation is a question of that timeline.
 *   Received rows for one document form a chain (flow.c's push aborts on a contradicting pair), and the
 * deepest row is used: a shallower one would admit both arms of a branch the flow already took, and the first
 * row would depend on push order. Independent rows (different generations, as a park replay produces) have no
 * meaningful order, so the answer is then NULL.
 *   Named residual: not covered is a target that is a same-origin child document of the peer agent, because
 * rows carry the agent's root document name (`mint` stamps `g_doc`), so such reads go unaddressed; the next
 * diff records the document a read was answered for beside the row's vector, a solver/cold.c 'r' grammar
 * change; its absence shows as the timelines answering one token equalling the peer's whole live frontier for
 * reads naming a non-root document but a strict subset for the root. An unmatched key only loses narrowing: a
 * wrong-agent addressee refuses nothing (world.h's world_vec_relate_held). */
char *engine_flow_addressee(JSContext *ctx, struct Flow *f, const char *doc_name);

/* The spelled absence of an addressee: "this flow addresses nobody". It cannot be read as a vector, because
   world.c writes every head as `<name>:<generation>:<serial>` and this has no colon. */
#define ENGINE_ADDRESSEE_NONE "-"

/* The HTML §7.1.7 policy container of document `doc`, which this instance must host, read at host time for a
   question the trusted zone asks about it (main.c's qjs_check_request_policy). A document's container is the
   document record's, not a timeline's, so no flow is switched in to answer. */
const PolicyContainer *engine_document_policy(uint32_t doc);

/* Who asked for a request, a fact about the park: HTML §4.12.1.1 "Processing model" gives a parser-inserted
 * script a parser document, so `parser` names bytes the zone itself fetched, and every other park is made by
 * running code. It is one of the two facts the provenance is composed from (solver/pending.h's PROV_*, with
 * solver/flow.h's `path_forced`). It is read off the record (pending.h's `parserIns`, stamped from what the
 * inserting component stated), never derived from the park's kind, which answers wrongly both ways: the
 * in-order list holds an element whose `async` setter cleared `force async`, and the as-soon-as-possible set
 * holds a parser-inserted `<script async src>`. Equal token length is not relied on: engine_pending_fetches
 * writes each line's fields once, after its fold. */
#define PENDING_INITIATOR_PARSER "parser"   /* HTML §4.12.1.1's parser-inserted script of the loaded document */
#define PENDING_INITIATOR_SCRIPT "script"   /* a park made by running code: fetch(), import(), an injected src */

/* What a request is evidence of, spelled on the wire; the values and composition are solver/pending.h's PROV_*,
 * which the park stamps. The engine states it and the trusted zone (`safeFetch`) decides; a branch here that
 * refused to list a park would put network policy in the engine and leave the flow waiting silently. A
 * deduped set states the most observed of its members, since it is one request and any clean member makes it
 * real (argued at the join). */
#define PENDING_PROVENANCE_OBSERVED "observed" /* a real load of this document makes exactly this request */
#define PENDING_PROVENANCE_DERIVED  "derived"  /* the page's own code computed it from real inputs */
#define PENDING_PROVENANCE_FORCED   "forced"   /* a value in it exists only because a gate was forced */
/* The engine's own refusal of a request whose address holds an unknown no example grounds (core/fetch/fetch.h's
   FETCH_ADDRESS_UNKNOWN): written where the zone writes its reasons, so the record states why its flow is parked. */
#define PENDING_DECLINED_UNADDRESSED "unaddressed: the address holds a value this run has no bytes for"
/* The same refusal of a request whose METHOD has no bytes (core/fetch/fetch.h's FETCH_METHOD_UNKNOWN: an unknown
   method with no example), whose method field is its display shape and no token a host could send. */
#define PENDING_DECLINED_UNMETHODED "unmethoded: the method holds a value this run has no bytes for"
/* The same refusal of a request whose REFERRER has no bytes (core/fetch/fetch.h's FetchRequest.referrer_unknown:
   §5.4 step 14's URL arm over an unknown with no example), from which no `Referer` could be composed. */
#define PENDING_DECLINED_UNREFERRED "unreferred: the referrer holds a value this run has no bytes for"
/* How many requests the engine declined that way, over both channels (the pending lines and the synchronous
   rendezvous). */
long engine_unaddressed_total(void);
/* engine_host_request for a request whose address has no bytes (core/fetch/fetch.h's FETCH_ADDRESS_UNKNOWN):
   the rendezvous is opened on the running flow and refused with PENDING_DECLINED_UNADDRESSED when the step
   returns, before any host is shown it, so the flow takes flow_decline_fork's two arms. `address` is the
   unknown the request's URL was parsed from (borrowed); the record carries it and Fetch §4.1 step 12's
   same-origin test over it, as a park of an unknown address does. Returns the rendezvous id. */
uint32_t engine_host_request_unaddressed(JSContext *ctx, const char *op, JSValueConst address);
/* engine_host_request_async's form of the same refusal: the failure arm's network error is delivered. */
uint32_t engine_host_request_unaddressed_async(JSContext *ctx, const char *op, JSValueConst address,
                                              JSValueConst deliver);

/* Whether the address may rest on a witness this engine chose: a second field, not a fourth provenance word,
 * because provenance grades what a reply is worth while this decides whether the act may be spent, and a
 * fourth word would hide `forced` from every consumer that reads it. `pinned` means the parking flow, before
 * building the request, determined some source's value on an arm no example confirmed (solver/flow.h's
 * `path_pinned`), after which concretize-on-pin answers reads with the chosen spelling. Any provenance word
 * may stand beside either mark.
 * `unpinned` means every byte came from the document, the server or the page's own text.
 *   It is a property of the path, a may-rest-on: a pinned read yields a bare primitive (`pin_mint`,
 * solver/concolic.c) and concolic_add_hook derives nothing from bare operands, so tracing bytes into the URL
 * would need a taint tracker, which the design bans. A deduped set states one member's pair whole: the most
 * observed, and among those one with the mark clear, since a member that composed the same bytes unpinned
 * refutes the mark for this address (solver/engine.c's join). */
#define PENDING_PINNED_YES "pinned"     /* the path determined a witness before building this address */
#define PENDING_PINNED_NO  "unpinned"   /* it had not: every byte of the address came from outside this engine */

/* The provenance word for a request built by running the page's code rather than by a park: a navigation
 * (core/frame/navigable.c's §7.4.5 "Populating a session history entry" load and `navigable.create`) or a route
 * declaration (solver/route_seed.c). One composition in one place, read off the running flow.
 *   It answers `derived` or `forced`, never `observed`: `observed`'s first conjunct is HTML §4.12.1.1's parser
 * document, which only a park record carries, and no element is in scope where code runs. With no running flow
 * the answer is `derived`, which under-claims (costing a per-origin authorisation) rather than over-claims
 * into the observed pool; a caller for which a flow-less act is a broken invariant asserts it (route_seed.c
 * does). The engine states; `host/zone/src/egress_policy.rs` and its callers decide.
 *   Named residual: not covered is a child navigable whose `<iframe src>` came from parsing bytes the zone
 * fetched, which should be `observed` and is answered `derived`; the next diff threads the parser-inserted bit
 * as a parameter from core/html/html_iframe.c's `iframe_post_connection_steps` through `iframe_create_navigable`,
 * `navigable_create` and `navigable_load_enqueue`; its absence shows when a host first treats `observed` and
 * `derived` navigations differently, as every parser-inserted child navigable landing on the wrong side. */
const char *engine_provenance_of_running_path(void);

/* The same answer as a number, for solver/endpoint.c, which stores and compares grades. The string form above
 * is engine_provenance_token of this, so the two cannot disagree. */
int engine_prov_of_running_path(void);

/* The provenance's wire spelling, shared by the pending line and the @H record so the three words are one
 * vocabulary; a second mapping could drift toward the stronger word. An unknown value is fatal (CHECK), since
 * a release fall-through would print garbage. */
const char *engine_provenance_token(int prov);
/* The inverse, for a host stating a grade it was handed on the wire (engine_arrival_of_token's first word). A
 * word outside the three is fatal (CHECK): the release arm would grade a forced document as the page's own. */
int engine_provenance_of_token(const char *token);

/* The witness mark (`PENDING_PINNED_*`) for a request built by running the page's code, read off the running
 * flow; core/xhr/xml_http_request.c's §3.5.6 "The send() method" request is the caller it was written for. It
 * reads the flow itself, as engine_prov_of_running_path does, so a caller cannot pass a different one.
 *   A flow-less call is a broken invariant at every caller (DCHECKed here); the release answer is `pinned`, the
 * word under which the data-request default fires nothing. The zone's third word, `unstated`, is what a reader
 * composes for a record with no mark; this never spells it. */
int engine_pinned_of_running_path(void);

/* The witness mark's word for an act of the running path that may have no flow: a navigation (`navigable.c`'s
 * load job and create notice, solver/route_seed.c's declaration) or a console line (core/console's Printer).
 * A document install creates the markup's child navigables before any flow runs, and an act no code produced
 * chose no witness, so that arm answers `unpinned`, as engine_provenance_of_running_path answers `derived`. */
const char *engine_path_pinned_token(void);

/* The witness mark's wire spelling, shared by every writer of the field so the two words are one vocabulary
 * for the firing decision that reads them. An unknown value is fatal (CHECK), as for engine_provenance_token. */
const char *engine_pinned_token(int pinned);

/* Whose act a request is: `driven` means driven by this tool — the flow that made it is a drive of a function
 * the page never called or a candidate session re-running the page with a payload this engine chose
 * (solver/flow.h's `flow_path_driven`, inherited by every fork) — and `undriven` that the page's own code ran.
 * A third field beside provenance and the witness mark, independent of both: a drive that forced no arm
 * computes its values from real inputs, so its provenance stays `derived` and its values stay offerable as
 * examples, while host/zone/src/egress_policy.rs's `actor` row reads this field alone and refuses it as this
 * tool's act. A deduped set states `undriven` if any member's flow was not driven, since then the page makes
 * the request. */
#define PENDING_DRIVEN_YES "driven"
#define PENDING_DRIVEN_NO  "undriven"
/* The keepalive word of a pending line (engine_pending_fetches). */
#define PENDING_KEEPALIVE_YES "keepalive"
#define PENDING_KEEPALIVE_NO  "-"

/* The drive mark for an act that is not a park, read off the running flow. With no running flow the answer is
 * 0, which is the fact: a drive is always a flow (engine.c's orphan seed), so no flow is no drive. */
int engine_driven_of_running_path(void);
/* Does only this tool's exploration reach the running path: a forced arm, or a drive no person's act performs (a
   function the page never called, a candidate's payload, a delivery from one)? What such a path throws is no error of
   the page's. 0 outside a flow. */
int engine_path_explored(void);
/* State that survives a fresh open of the page was changed on the running flow's path: a bottle of the user
   agent's local shed (core/storage/storage_shed.h's one door), the cookie jar, or an IndexedDB database (a
   committed transaction that changed it, or its deletion). It is the precondition of the open-again act
   (engine.c), since without such a change a second load is the first load again. A caller notes a change, not a
   write that leaves the state as it was. No flow running (the pre-boot baseline) records nothing. */
void engine_note_persistent_write(void);

/* The drive mark's wire spelling, shared by every writer of the field. An unknown value is fatal (CHECK). */
const char *engine_driven_token(int driven);

/* The transport head `<op>\t<doc>\t<world>\t<marks>` of a record `f` emits (caller frees). `<marks>` is `f`'s
   marks at this instant in the arrival word's grammar (engine_arrival_token): a handler or program the record
   makes run in the receiving instance is on `f`'s path, so the receiving timeline takes them (engine.c's
   deliver_take_marks). Every writer of a cross-instance record composes its head here. */
char *engine_record_head(const char *op, const char *doc, const struct Flow *f);

/* What the bytes are for: Fetch §2.2.5 "Requests"' destination, stated verbatim off the request record the park
 * carried (core/fetch/fetch.h), never derived here. It is a different fact from the initiator: an injected
 * `<script src>`, a dynamic `import()` and a `fetch()` all have initiator `script`, and only the first two
 * are code loads. The vocabulary is §2.2.5's whole destination enumeration, and the empty string is a value
 * (data, as for `fetch()` and XMLHttpRequest). The consumer reads §2.2.5's script-like predicate
 * ("audioworklet", "paintworklet", "script", "serviceworker", "sharedworker", "worker"), which is the CORB
 * class. The join asserts every value is a destination type, so a new one crashes at the producer rather than
 * reaching the zone as data.
 *   Only `script` is declared, because it is the one the solver's own script parks emit (§8.1.4.2 "Fetching
 * scripts" creates classic and module requests with it); every other destination is the literal written by
 * the component whose algorithm names it (`image` at HTML §4.8.4.3.5, `document` at a navigation). */
#define PENDING_DESTINATION_SCRIPT "script"
/* The destination enumeration and the script-like predicate are statics of solver/engine.c, since every use is
   there: the join refuses to write a value §2.2.5 does not define, the split refuses to believe one, and the
   join's fold states a deduped set's strictest destination, because one reply satisfies every park in it. The
   fold decides what the line says, never what is fetched; the CORB decision is the trusted zone's, which asks
   the same predicate in `host/zone/src/egress_policy.rs` over the bytes it read. */

/* What the host still owes the frontier's network parks: one `METHOD<TAB>DESTINATION<TAB>INITIATOR<TAB>
 * PROVENANCE<TAB>PINNED<TAB>DRIVEN<TAB>CREDENTIALS<TAB>MODE<TAB>REFERRER_POLICY<TAB>REFERRER<TAB>HEADERS<TAB>BODY<TAB>
 * OCCURRENCE<TAB>ADDRESS<TAB>KEEPALIVE<TAB>ASKED<TAB>ASKERS<TAB>URL` line per outstanding request, newline-terminated, "" for
 * none, deduped by the request's identity (solver/pending_index.h's PendRequestKey: HEADERS and BODY are its digest
 * words, OCCURRENCE its occurrence word); engine_pending_split owns the shape, and the buffer lives until the next
 * call. The destination (Fetch §2.2.5) lets the chokepoint apply CORB; the credentials mode says whose session
 * pays. The referrer policy is the request's after Fetch §4.1 "Main fetch" gave an empty one the policy
 * container's, and the referrer is "no-referrer" or a URL (fetch_referrer_for_wire). ADDRESS is the address class
 * (`concrete` or `example`), folded with the (provenance, witness, drive) vector. KEEPALIVE is
 * PENDING_KEEPALIVE_YES when any member's request has Fetch §2.2.5's keepalive, which the zone keeps owed after the
 * asking instance ends (Fetch §2.4 Fetch groups). ASKED is the earliest member's reply clock at its ask
 * (engine_loop_clock), which the zone sends no sooner than on a real clock. ASKERS is the comma-joined set of the asking documents' world
 * names, which the zone judges the request against. No field can hold a TAB (URL Standard §4.4 URL parsing
 * strips tabs, a method is an RFC 9110 §5.6.2 token, the vocabularies are lowercase ASCII); the join asserts it. */
const char *engine_pending_fetches(void);
/* Fetch §4.6 "HTTP-network-or-cache fetch"'s inflightKeepaliveBytes for `client`'s fetch group (Fetch §2.4
   Fetch groups): the body lengths of the running flow's parks from `client`'s document whose request has
   keepalive, `except` aside (JS_UNDEFINED for none). Every park its flow still holds is in flight: the flow
   drops it in the task that delivers its reply, which is where §4.1's fetch response handover sets the done
   flag. Requires a running flow. */
size_t engine_keepalive_inflight_bytes(JSContext *client, JSValueConst except);
/* The requests the frontier awaits from a send the zone took in an earlier session (a restored member's record in
   flight at the park, cold.c's 'e' standing 3), in the same grammar and never on engine_pending_fetches: the zone
   answers each from that send (engine_provide) or refuses it (engine_decline), and never sends it again. The
   buffer is valid until the next call. */
const char *engine_pending_awaits(void);
/* Split one engine_pending_fetches line where it was joined, so hosts do not each re-derive the grammar. `line`
   is the host's own mutable copy of one line without its newline; each TAB becomes a NUL and the eighteen fields
   are returned pointing into it. Every out-parameter is required (asserted): a host that skipped the
   destination would fetch a script as data, one that skipped the provenance would carry a forced reply as an
   observation, one that skipped the credentials mode would decide by silence whose session pays, and one that
   skipped the mode could not deliver the reply against the request it answers. A missing TAB is fatal (CHECK). */
void engine_pending_split(char *line, const char **method, const char **destination,
                          const char **initiator, const char **provenance, const char **pinned,
                          const char **driven, const char **credentials, const char **mode,
                          const char **referrer_policy, const char **referrer, const char **headers,
                          const char **body, const char **occurrence, const char **address,
                          const char **keepalive, const char **asked, const char **askers, const char **url);
/* The header list and body of the outstanding request `key` names, as the JSON text
   `{"headers":[[name,value,class],…],"body":<RFC 4648 §4 base64>|null,"bodyClass":<word>,"integrity":<text>}`, for the host to
   send what the page composed (Fetch §2.2.5 "Requests"' header list and body). A header's `class` is
   header_value_class_token of its value, which is the example's bytes for `example` and the display shape for
   `unknown`. `bodyClass` is fetch_body_class_token of the member the line is judged as. Owned by the caller (free()); NULL for a key with no outstanding park,
   which is a host reading a request it was not shown (asserted). */
char *engine_pending_request(JSContext *ctx, const PendRequestKey *key);
/* Deliver a body for one request, keyed on the identity the flow parked on (solver/pending_index.h's
   PendRequestKey). Returns how many entries it filled. A reply for a pair with no outstanding park is the zone writing an
   answer it does not owe (answered, refused, withdrawn or never shown), asserted here. `how`, `grants` and
   `reach` are the zone's statements about its answer, required on every provide: how it was produced
   (solver/reply_record.h's REPLY_HOW_TOKEN_ words), the grants its sends relied on (reply_grants_well_formed's
   text) and the asking document's reach (a PENDING_PROVENANCE_ word). The answer is recorded under them
   (solver/reply_record.h). */
int engine_provide(JSContext *ctx, const PendRequestKey *key, const char *how, const char *grants, const char *reach,
                   JSValueConst value);
/* The reply record a host hands engine_provide, built from the trusted zone's two halves (main.c's qjs_provide):
   `json`, the record's metadata as JSON text (`null` for a network error), and `body`/`n`, §2.2.4's bytes beside
   it, which core/fetch/fetch.h's fetch_reply_set_body writes onto the record. A network error carries no bytes
   (asserted). Built in the host's time, between steps, and funded there (engine_rest_arm). Returns the record,
   owned, or JS_NULL for a network error. */
JSValue engine_reply_record(JSContext *ctx, const char *json, const uint8_t *body, size_t n);

/* Refuse one request: `line` is the engine_pending_fetches line the zone judged, verbatim; the refusal is
 * written onto the parks that line absorbs, and a park that joined while the answer was owed and is not absorbed
 * stays outstanding and is listed on its own line. Returns how many records it newly refused (refusing a request
 * with no outstanding park is asserted, as engine_provide asserts a reply). It is not a network error: a refusal a real browser
 * also makes (a blocked scheme, Fetch §4.3 "Scheme fetch"; a §4.10 "CORS check" failure; a CORB-blocked body)
 * arrives through engine_provide as Fetch §5.6 "Fetch methods"' network error. This is for a refusal only this
 * tool makes, where a network error would be an observation that does not exist and would spend the page's
 * failure path before the person could widen the origin. The zone grades its own refusal
 *.
 *   The refusal makes the flow fork: one arm keeps waiting with no invented reply, one takes the network error
 * with its path marked forced, and for a `fetch()` one takes a reply no server sent, with an unknown body, also
 * forced (core/fetch/fetch.h's fetch_reply_unknown). flow_decline_fork builds the arms at a scheduler step, because an arm
 * minted between steps would clone whichever flow ran last; this only records the fact. `reason` is the zone's
 * own words and is copied. */
int engine_decline(JSContext *ctx, const char *line, const char *reason);

/* The same refusal for a synchronous request, keyed on the rendezvous id from engine_host_requests: such a
 * request has no (method, mode, url), and pending_push keeps FLOW_PENDING_HOSTREQ out of the pair index, so
 * engine_decline cannot reach it (a §7.4 navigation is the first case). It is a separate entry, not a third
 * completion: a decline means the operation did not happen, and a refusal arriving at engine_host_take as a
 * value is what flow_decline_fork asserts against. One record answers to the id: a fork re-issues an unanswered
 * cross-agent operation under a fresh rendezvous and shares a network send's one record, whose every register
 * the walk reaches. It records the fact and does not settle the rendezvous; flow_decline_fork builds the pair.
 * Returns 1 if a record was marked, 0 if no flow is parked on that id. */
int engine_host_decline(JSContext *ctx, uint32_t req, const char *reason);

/* Install as JSTimeTravelHooks.gen_fork: a concolic branch inside a generator or async generator body forked
   the flow, and clone_deep_flow built a per-flow clone of its record (`kind` says which). Stash the swap;
   engine_fork_finalize drains it onto the new sibling's COW delta (so the shared object resolves per-flow). */
void engine_gen_fork(JSContext *ctx, JSValueConst genobj, JSForkRecordKind kind, void *base_gd, void *cur_gd);
/* Install as JSTimeTravelHooks.timeline: the running flow's world (solver/world.h) packed, or 0 when no flow runs.
   A fork mints a fresh world for each arm, so two readings are equal only inside one timeline since its last fork. */
uint64_t engine_flow_timeline(void);
/* Install as JSTimeTravelHooks.timeline_handle and .timeline_continues: a creation made now in the timeline
   engine_flow_timeline reads, as its interned handle (flow_creation_handle), or 0 when no flow runs; and whether
   that timeline continues the creation a handle names (flow_continues). Host time continues no timeline. And, as
   .timeline_chain, every handle it continues (flow_continued_handles). */
uint32_t engine_flow_timeline_handle(void);
int      engine_flow_timeline_continues(uint32_t handle);
uint32_t engine_flow_timeline_chain(const uint32_t **chain);

/* How many times the dispatch loop context-switched between flows, reported because an interleaving scheduler
   and a FIFO one agree on easy pages, so the interleave has to be observable on its own. Then the jobs queued
   and the jobs run. */
int  engine_switch_count(void);
long engine_jobs_queued(void);
long engine_jobs_run(void);
/* How many completed units of work this instance's flows have been credited: HTML §8.1.4.4 "Calling scripts"
   step 3 of clean up after running script, "if the JavaScript execution context stack is now empty". It is the
   precondition for running a queued job, which is what makes `jobsRun` readable. */
long engine_units_done(void);

/* Lifetime step traffic per arm of flow_step, filled in one call so every row is one reading. It is not
 * solver/cold.h's `step_units`, a gauge of members standing in each arm: a zero there says nobody is in that
 * arm now, a zero here says the ladder never reached it, and the two take opposite work. A report, never a
 * bound: nothing in the engine reads any row. The array extents are solver/step_unit.h's own list, so a caller
 * cannot size them from a second copy.
 * Microsecond rows are int64_t because `long` is 32 bits on wasm32, where a microsecond sum saturates in 35.8
 * minutes and signed overflow would read as a negative cost; solver/engine.c asserts the width at `g_step_us`.
 * They are the pricing clock (`quantum_thread_us()`, CPU or wall as @QUANTUM's `price` says), which prices the
 * engine's own overhead on this host and decides nothing; a reading is a ratio within one run. Work rows are
 * a function of the path and compare across runs and hosts. */
typedef struct {
    long steps;              /* scheduler steps: every entry into flow_step, counted at its own entry */
    long arms[STEP_UNIT_N];  /* …and how many ran each arm, in solver/step_unit.h's order, counted at the
                                scheduler's convergence point; engine.c asserts `sum(arms) == steps` there */
    /* Passes through flow_step's work ladder, the `if (!flow_frame(f))` block every non-frame arm sits in, so a
       step on a framed member is in none of its arms. It is not derivable from published rows:
       `unit_mid_program` reads the frame after the step, step_unit.h labels no arm's side of the block, and
       solver/flow.h's `unframed_picks_lifetime` counts switch-ins, not descents. It separates the readings of
       `orphansAsked == 0`: zero here puts the cause upstream of the ladder, a large value puts it in an arm
       above the orphan rung. It counts passes, not entries, so it is not comparable with `steps` (the loop body
       iterates); it contains engine_orphan_census's `asked`, asserted at engine_step_unit_runs. It is per
       instance while `asked` is per session, so across a restart only the containment holds. */
    long unframed_steps;
    /* Thread measure each dispatch-loop turn that stepped a flow cost, charged at the line that computes the
       delta for flow_age_running. Charges telescope from the previous turn's end (or the slice's entry), so a
       turn includes its pick (solve_seed_candidates, flow_next_to_run), both delta swaps and the step, and
       excludes the host's time between slices. `step_us / steps` against the slice separates a slice-bound loop
       from one given little thread time; take the slice from `@QUANTUM`, the artifact's own report. */
    int64_t step_us;
    /* The engine work the same turns' paths retired, and what the instance was served (the two accounts above), so
       `service_work / steps` against `@QUANTUM`'s `sliceWork` separates a slice-bound loop from one given little work; it is
       the same on every host, while `step_us` prices it on this one. */
    int64_t step_work;
    int64_t service_work;
    /* The split of step_us: `slice_us` is the step's own bracket and `sched_us` everything else in the turn,
     * which, because charges telescope, includes the previous turn's tail (checkpoint, finish). A step that
     * overruns the slice points at the quantum's transport; a large pick and swap points at the frontier's
     * shape. Two rows rather than a subtraction, so `slice_us + sched_us == step_us` (asserted) breaks when a
     * phase is added. */
    int64_t slice_us;
    int64_t sched_us;
    /* Thread measure since this instance's dispatch loop first ran, on the same clock as `step_us`, so
     * `step_us / instance_us` is the share of the engine's thread spent in turns; `step_us / steps` alone
     * cannot tell cheap turns from a loop barely entered. Taken in the same reading as `steps` and `step_us`;
     * `step_us <= instance_us` is asserted. */
    int64_t instance_us;
    /* The partition of instance_us: `loop_us` is thread measure inside engine_sched_step's bracket over every
     * slice, `between_slices_us` the measure between one slice's return and the next entry plus the span since
     * the last return (the host's). `loop_us + between_slices_us == instance_us` and `step_us <= loop_us` are
     * asserted, and engine_step_unit_runs asserts `!quantum_slice_open()` so the open tail is the host's. A
     * small `loop_us` means the engine was barely given the thread (look at the driver); a large `loop_us` with
     * a small `step_us` is time in the loop outside turns, first of all slices that dispatched nobody, which
     * `slices` against `steps` reads. `slices` is counted in engine_sched_step beside quantum_begin(). */
    int64_t loop_us;
    int64_t between_slices_us;
    long    slices;
    /* FNV-1a over the birth sequence of every turn's picked member, in turn order, low 52 bits so it is an exact
       JSON number: two runs of one artifact over one fixture agree on it exactly when they picked the same
       members in the same order, which is the witness that the order is a function of the paths. */
    int64_t pick_digest;
    /* The stand series (solver/flow.h's flow_stand_series): the sum over members of their digests, low 52 bits, and
       of their moves. Functions of the members' paths, so they agree between two runs of one fixture whose slices
       end at different points, where the pick digest does not. */
    int64_t stand_series, stand_moves;
    /* Turns whose step alone retired at least a slice's work, so `slice_overruns / steps` is a fraction of a
     * published denominator; the lifetime mean `step_work / steps` hides that a few long turns usually carry the
     * work. It compares the step's work against the slice's budget (quantum_slice_work), the inequality
     * engine_quantum_spent asks, so an overrun is a turn that met the budget between two of its asks. Neither seam verdict
     * in engine_sched_step can judge these turns: both require `g_preempt_asked == pa0`, and an overrunning turn
     * consulted the hook to end. A count, not a maximum, so it cannot plateau like a ceiling. */
    int64_t slice_overruns;
    /* slice_overruns per arm, in solver/step_unit.h's order; `sum(over_arms) == slice_overruns` is asserted
     * with the turn in hand. Read it as a rate against `arms` as well as a count, and against the arm's real
     * population: `start-a-classic-program` is only a start that returned with its frame live, one of four
     * start rows. It says which arm cannot rest, not where time went. It is not the count of turns that ended
     * on the quantum: a slice holds many turns and at most one ends on that clause, so those are bounded by
     * `slices`, and how a turn in a given arm ended (quantum, outranked, blocked) is not readable per arm. */
    long over_arms[STEP_UNIT_N];
    /* Suspend points offered over the overrunning turns (the `g_preempt_asked` delta across each turn's step
     * bracket), and how many of those turns offered none. A seamless overrun is a C activation with no step
     * boundary, fixed by a step-machine conversion in that component; one that offered points is the page's
     * own back-edge-free stretch, which is not capped. `slice_overrun_asks == 0` iff `slice_overrun_seamless ==
     * slice_overruns`, and `slice_overrun_asks <= engine_preempt_asks()`, both asserted. A seamless overrun
     * also performed no rival rescan, since flow_rival_of runs only after a consultation. Every build. */
    uint64_t slice_overrun_asks;      /* suspend points offered, summed over the turns that met the slice */
    long     slice_overrun_seamless;  /* …and how many of those turns offered none */
    /* slice_overrun_seamless per arm: a partition of it and a subset of `over_arms` per arm, both asserted in
     * the overrun branch with the turn in hand. Lifetime, every build. */
    long     over_seamless_arms[STEP_UNIT_N];
    /* slice_overrun_asks per arm (`sum == slice_overrun_asks`, asserted in the overrun branch), because arms
     * differ in density by orders of magnitude. Its denominator is `over_arms - over_seamless_arms`, since a
     * seamless turn adds nothing. A `long` because solver/result.c composes step-unit rows through one
     * `cold_hist_json` that takes `long`; the add asserts its headroom. Lifetime, every build. */
    long     over_ask_arms[STEP_UNIT_N];
    /* The longest stretch of work with no suspend point offered, over non-seamless overrunning turns, overall
     * and per arm; seamless turns are excluded because their stretch is the whole turn. engine_quantum_spent is
     * monotone within a slice and a true answer ends the turn, so every consultation of an overrunning turn falls
     * within ENGINE_QUANTUM_WORK of the slice's start and the gap lies in [span - ENGINE_QUANTUM_WORK, span]: to
     * within one budget it is the arm's worst turn span. A gap far below that bound
     * means a wanted preempt was dropped (the `requested > fired` seam message). A maximum, read as a floor
     * against the budget and never as a ceiling; `max(over_gap_arms) == slice_overrun_gap_work` is asserted in the
     * overrun branch. It is not engine.c's dev-only wall `g_max_gap`, which covers seamless turns. The per-arm
     * row is `long` for `over_ask_arms`' reason, with its headroom asserted. Every build. The census over every
     * turn, by the pass that held the thread, is solver/stretch_census.h's. */
    int64_t  slice_overrun_gap_work;  /* the worst no-suspend-point stretch of any non-seamless overrunning turn */
    long     over_gap_arms[STEP_UNIT_N];
    /* The classic compile phase of a start step. A compile rests: JS_FlowCompileStep polls the preempt hook in
     * the parse's own dispatch and parks on the row's body (`compile-handed-the-thread-back`).
     * `classic_compiles` is one per program, raised when a parse finishes; `classic_compile_overruns` is one
     * per stint whose parse retired a slice's work, so neither is a subset of the other. Stints are `classic_compiles +
     * arms[STEP_UNIT_COMPILE_YIELDED]`, and overruns are asserted under that and under `slice_overruns`. Module
     * compiles are in none of these rows (their stint is `module-compile-handed-the-thread-back`).
     * `classic_compile_again` counts parses of bytes some flow of this process had already parsed, identity
     * being the body and not a hash; it is a floor, and `classic_compile_own_decode` (bodies one flow decoded
     * for its own delivery) bounds it, so the true figure is in [again, again + own_decode]. Both are subsets of
     * `classic_compiles` and not of each other (asserted). Do not read `classic_compiles` against
     * `root_programs`: forks, candidates, replays and appended chunks all compile. */
    long classic_compiles;           /* classic program compiles, one per program, at flow_step's start site */
    long classic_compile_overruns;   /* compile stints that retired a slice's work; not a subset of the above */
    long classic_compile_again;      /* …of which the bytes had already been parsed by some flow: the repeat */
    /* The bytes those repeats covered, so a repeat can be weighed as a cost; int64_t for `step_us`'s reason, and
       asserted not below its own count. */
    int64_t classic_compile_again_bytes;
    long classic_compile_own_decode; /* …whose body one flow decoded for its own delivery: the floor's bound */
    /* Classic programs started from a parse another timeline had already finished (solver/dyn_body.h); they
     * raise none of the rows above. `classic_compiles + classic_parse_shared` is the classic programs whose
     * closure was obtained, which is the figure comparable with a pre-sharing revision's `classic_compiles`.
     * Asserted: a share requires a finished parse, and `dyn_body_parses_held() <= classic_compiles`.
     * `classic_compile_again` stays nonzero only for a failed parse, which holds nothing. */
    long classic_parse_shared;       /* classic programs started from a parse another flow had finished */
    /* The same for root module rows: parses finished, their bodies' source bytes, and modules evaluated from a
       record another flow's parse produced. */
    long module_compiles;
    int64_t module_compile_bytes;
    long module_parse_shared;
    /* Compile work flows paid from a body's record rather than ran (either entry), and stints that re-ran an ended
       record in a residency span for the world asking (solver/engine.c's compile_pay_record). */
    int64_t compile_paid_work;
    long compile_rederived;
    /* Compile stints that continued a parse rather than beginning one; contained in
     * arms[STEP_UNIT_COMPILE_YIELDED] (asserted), and that arm minus this is the parses begun and not ended. Near
     * zero means the seam carries every parse forward; large means parses handed back and not picked up. Raised
     * at solver/engine.c's g_classic_compile_resumed. */
    long classic_compile_resumed;    /* compile stints that continued a parse; not a subset of the programs */
    /* Why turns that did not end a unit of work did not: the refusal arms of the gate behind `_unitsDone`. With
     * the credited arm they sum to `steps` exactly, asserted in engine.c where the credited arm is written. A
     * dominant `unit_mid_program` is a forking frontier's expected shape, since an arm is born holding the frame
     * taken at its branch. */
    long unit_mid_program;      /* …the member held a live frame: inside a program, the trial still running */
    long unit_parked;           /* …the runtime held a parked continuation: suspended on an await or a reply */
    long unit_checkpoint_owed;  /* …the flow still owed its microtask checkpoint: its own reactions unrun */
    /* Arrival counts at the clock boundary, raised ahead of each rung's gate, so a zero outcome arm in `arms`
     * can be told apart from a rung never reached. They are suffix sums over one `else if` chain, asserted at
     * engine_step_unit_runs:
     *     clock_render_asks == the eleven arms of `arms` at or below the boundary (listed in solver/engine.c)
     *     clock_timer_asks  == clock_render_asks - arms[STEP_UNIT_RENDERING]
     *     clock_idle_asks   == clock_timer_asks  - arms[STEP_UNIT_TIMER]
     *     clock_render_asks <= unframed_steps
     * Lifetime and per instance, like `arms`, so the identities survive a session restart. */
    long clock_render_asks;  /* descents that reached the rendering rung: the clock boundary's arrival count */
    long clock_timer_asks;   /* …of which the rendering rung declined: the timer rung's arrival count */
    long clock_idle_asks;    /* …of which the timer rung declined too: the idle rung's arrival count */
} EngineStepUnitRuns;
void engine_step_unit_runs(EngineStepUnitRuns *out);
/* The component records written stubs' chains own at the RAM floor's last answer, by owner class, as a JSON object
   `{"Class":[records,KiB,unwrittenRecords,unwrittenKiB],...}` into `buf` (`{}` before the first floor). An
   unwritten record is one whose flow side equals its baseline. */
#define ENGINE_FLOOR_REC_JSON_MAX 8192
void engine_floor_rec_json(char *buf, size_t cap);
/* The C heap's live bytes at the RAM floor's last answer by owner, as a JSON object of KiB rows in a fixed order,
   `unnamed` the remainder no owner names, so the rows sum to `floorLiveKiB` (every row 0 before the first floor). */
#define ENGINE_FLOOR_OWNERS_JSON_MAX 1024
void engine_floor_owners_json(char *buf, size_t cap);
/* The same partition taken now, into `buf`; returns the live KiB its rows sum to. One walk of the registry, the
   chains and the runtime's objects. */
long engine_live_owners_json(char *buf, size_t cap);
/* The `js` row of the floor's last partition, and of the one engine_live_owners_json took last, by what holds it
   inside the runtime (quickjs.h's JS_HeapCensus), as KiB rows summing to that row. The live form returns the KiB
   of its object rows whose objects a flow created. */
void engine_floor_js_owners_json(char *buf, size_t cap);
long engine_live_js_owners_json(char *buf, size_t cap);
/* From that walk, the `frames` row's heap call frames by the bit length of each one's bytes, rows
   `"bits":[frames,KiB]` for the lengths any frame has. */
void engine_live_js_frame_bits_json(char *buf, size_t cap);
/* From that walk, the frame buffers several heap frames share (a fork's sibling shares its dormant frames'): the
   buffers, with the frames sharing them in `sharers` and their KiB, counted once in `frames`, in `kib`. */
long engine_live_js_frame_shared(long *sharers, long *kib);
/* From that walk, every member's snapshot bytes (a resident member's own head, a written stub's serialized bytes)
   against its recipe bytes (decisions and replies by digest since birth), each row
   `[members, snapshotKiB, recipeKiB]`: by the bit length of the snapshot bytes into `snap`, by Flow::born into
   `born` (`arrival`, `inPrograms`, `afterPrograms`), and by the bit length of the re-execution work since birth
   into `rework`, every bit length listed; `*rework_work` is that work summed. Returns the members counted, which
   each object partitions. Each buffer holds `cap` bytes. */
#define ENGINE_MEMBERS_JSON_MAX 2048
long engine_members_json(char *snap, char *born, char *rework, size_t cap, int64_t *rework_work);
/* …and the distinct program tables the members hold, with the members holding a row in `*holders`. */
long engine_row_tables(long *holders);
/* …and the distinct paid lists the members hold, with the members holding one in `*holders`. */
long engine_paid_lists(long *holders);
/* …and the values' records (concolic.h's ConcolicRecordBytes) as KiB rows `{"records":…,"shape":…,"src":…,
   "root":…,"ident":…,"other":…}`, within `jsRecords`; returns the records counted. */
long engine_concolic_records_json(char *buf, size_t cap);
/* The same split now, over every frozen chain a member stands on (a segment once); returns their KiB. */
long engine_chain_rec_json(char *buf, size_t cap);
/* The record entries freezes have frozen (cow.h's cow_rec_frozen), by owner class; returns the entries, sets `kib`
   to their blocks' KiB and `same` to the entries whose flow side equals their baseline. */
long engine_rec_frozen_json(char *buf, size_t cap, long *kib, long *same);

/* Which arm took the step of a member that had a runnable task on its own queue: the two arms above the task
 * arm that can be reached with one, and the task arm's three reasons. Read them against the `jobsReadyTask` gauge
 * and the `run-a-task` arm; `task_arm_older + task_arm_row_wait + task_arm_no_row == run-a-task` is asserted in
 * engine_ladder_task_census. Lifetime counts, released by nothing; solver/engine.c states the mechanism at the
 * counters. `task_held_deliv` changed meaning when replies gained PEND_WORK_SEQ (it now counts deliveries
 * ahead of younger tasks), so compare it only across artifacts that both carry that stamp. */
typedef struct {
    long task_held_deliv;   /* the reply-delivery arm took a step with a task runnable on the member's queue */
    long task_held_seq;     /* the program-sequence arm took it: `seq_compiles && !job_precedes`, task runnable */
    long task_arm_older;    /* the task arm ran because the queued task was strictly older than the cursor's row */
    long task_arm_row_wait; /* …because the cursor's row is an external script still waiting to start */
    long task_arm_no_row;   /* …and because there was no row at the cursor at all */
} EngineLadderTaskCensus;
void engine_ladder_task_census(EngineLadderTaskCensus *out);

/* The switches by what became of the member the thread left: it ended, it waits, or it could run on and a member that
   ranks above it took the thread, apart where it had forked since it was dispatched. `turns_repeated`: the turns that
   ended at a question the member had forked at in the same turn. Lifetime. */
typedef struct { long ended, waiting, unseated, unseated_forked, turns_repeated; } EngineSwitchCensus;
EngineSwitchCensus engine_switch_census(void);

/* The frontier's own numbers as one reading, filled in one call so no caller assembles them from two instants;
 * solver/result.c renders it onto the result document, so every host sees it, not only run_scheduler's line.
 * Rows are lifetime counts of this instance unless stated. Deliberately absent: the orphan drive count
 * (engine_orphan_census already carries it, and one number gets one spelling) and the running flow's cursor (a
 * sample of one flow; `deepest` and `completed` answer for the document). */
typedef struct {
    /* Retirement totals, each partitioned by `Flow.cand_src`, which is set at birth (solve.c's seed,
     * engine_sibling_assemble's copy, cold.c's 'c' record) and never cleared, so every member is on exactly one
     * side: an exploration flow ending is coverage gained, an @S candidate member ending is search spent on a
     * payload that did not fire. Each arm is raised beside its total and the partitions are asserted at
     * engine_frontier_census. Both candidate arms count members, not sessions: a candidate session is a tree of
     * members (engine_sibling_assemble copies the candidate fields to every sibling), so N arms of one seed
     * finish N times. `_candidates` (solve.c's `g_cands_seeded`) counts sessions; no inequality between the two
     * may be asserted, since arms outnumber seeds. The emitted key `finishedCands` is read by engine/build.mjs,
     * so renaming it must land with a build.
     *   Named residual: no row counts candidate sessions that have ended; the next diff keeps a live-member count
     * per seed in solve.c's `Cand` accounting and credits the seed at zero; its absence shows as every
     * statement about payloads discarded being a statement about members. */
    long finished;          /* flows that ran to their end: `finished_flows + finished_cands`, asserted */
    long finished_flows;    /* …the exploration flows among them: coverage this document gained */
    long finished_cands;    /* …and the @S candidate members among them: search spent on payloads that did
                               not fire. Members, not sessions; `_candidates` is the sessions */
    long sold;              /* flows this instance paged out: `sold_flows + sold_cands`, asserted; see
                               g_flows_sold */
    long sold_flows;        /* …the exploration flows among them */
    long pressure_sold;     /* …those sold by RAM pressure at rest (engine_set_ram_share), `<= sold`, asserted */
    long pressure_collects; /* whole-heap cycle collections RAM pressure owed: the one before a session's first
                               sale. A sale's own collections are @HEAP's `gcScoped` */
    long pressure_slices;   /* slices an open pressure episode took from flow work */
    long pressure_batch_asks_max;   /* …the most reclaims one batch took */
    long pressure_batch_free_max;   /* …and the most of one batch's that banked no residency work */
    long rest_compositions; /* compositions between steps (engine_compose_at_rest) */
    long rest_compose_attempts;     /* …the attempts they took, `>= rest_compositions` */
    long rest_compose_attempts_max; /* …and the most one composition took */
    long rest_refusals;     /* attempts of those an allocation refused (engine_note_rest_refusal) */
    long rest_refused_ask_kib, rest_refused_req_kib; /* …the last one's span ask and largest refused request */
    long rest_refused_mapped_kib, rest_refused_resident_kib, rest_refused_untouched_kib; /* …the sizes at it */
    long rest_refused_room_kib;    /* …the cgroup headroom then, -1 with no cgroup limit */
    long rest_refused_ceiling_kib; /* …the soft RLIMIT_AS then, 0 for none */
    long rest_refused_frag_kib;    /* …and the allocator's footprint less its live bytes then */
    long ram_limit_kib;     /* the limit that pressure is a share of, 0 when there is none */
    const char *ram_limit_source; /* where it came from, as `{"source":…}`: "wasm-heap-max", "rlimit-as",
                                     "memcg", "growth-refused", "platform-room", "rlimit-data"
                                     or "none" */
    long ram_share;         /* the share, in permille */
    long ram_nonheap_kib;   /* the part of the limit no heap block can use, subtracted before the share */
    long ram_ceiling_kib;   /* the address space past which an allocation is refused, 0 for none */
    long pressure_frag_kib; /* the allocator's footprint less its live bytes when pressure last started selling */
    long sold_cands;        /* …and the candidate members. A paged candidate comes back without its ladder
                               (solver/flow.h's `cand_surv` and `cand_rung` do not cross the tier), so paging
                               one costs the search the distance it had measured */
    long forks;             /* decide.c's fork total: how many times the decision seam split a flow */
    /* Maxima over both populations, deliberately not split: a candidate session re-runs this document's own
       programs from the baseline, so a program index it reached is one this document reached. */
    int  deepest;           /* highest program this document has started */
    int  completed;         /* highest program it has run to its end */
    /* The highest row any flow has left, started or skipped. It differs from `deepest` by design: HTML
     * §4.12.1.1 "Processing model"'s "execute the script element" step 4 ("If el's result is null, then fire an
     * event named error at el, and return") passes a row without a compile, so a page whose external scripts
     * fail reads `deepest -1 / deepestLeft 0`. solver/result.c asserts the `programCursors` identity against
     * this row, not `deepest` (solver/cold.h declares the identity; see engine.c's g_deepest_left). */
    int  deepest_left;      /* highest row of its sequence any flow has left: started or skipped */
    /* The seed length those maxima are read against: rows the root document's own `<script>` elements seeded
     * into every flow. It is not the sequence length, since lazy chunks, injected scripts and candidates are
     * appended, so `deepest` may exceed or fall short of `root_programs - 1` and no assert relates them. It
     * reads 0 outside a live session (engine_session_close gives the seed table back) and for a document with
     * no executable script. Nor is `progStarts` a script count: it counts starts across timelines.
     * The two at-seed rows partition it (asserted) and are written at one line, when the rows are seeded:
     * `replyAsked == rootProgramsAwaitedAtSeed` means the run asked for its own bundle and nothing else. */
    int  root_programs;     /* rows the root document's own <script> elements seeded into every flow of it */
    int  root_programs_held_at_seed;    /* …whose source text this instance had when the rows were seeded:
                                   inline, or external and already fetched; both are DYN_PAGE_SCRIPT rows */
    int  root_programs_awaited_at_seed; /* …and whose bytes the reply door owed then: DYN_SCRIPT_SRC rows
                                   that park their flow, the bundle's own share of `replyAsked` */
    /* Counts the two maxima cannot carry. `prog_starts` counts program starts, a fork's copy of an unstarted
     * row starting once in each timeline.
     *   The host rows count rendezvous: minted, settled once (`answered <= asked`, asserted), extra answers on an
     * already-settled request (one per extra peer timeline; each forks an arm and unblocks nothing), refused
     * after the session closed, and let go by their register (engine_host_terminate), so `asked - answered -
     * terminated` is what registers still await; a send let go of stays listed for the zone until answered. */
    long prog_starts;       /* programs started */
    long claims_met;        /* an inherited orphan drive whose body a take handed over */
    long claims_unmet;      /* …and one that finished never having been handed one: the round trip's verdict */
    long host_asked;         /* rendezvous ids this instance minted: every one the host is shown and must pay */
    long host_answered;      /* …and the one delivery that settled each: `answered <= asked` is asserted */
    long answer_standbys;    /* standbys left before a peer answer was taken (flow_answer_standby) */
    long answer_standbys_retired; /* flows retired on a peer's exhaustion (engine_host_exhausted) */
    long drive_rows_retired;      /* drive rows retired with every choice made (flow.h's `row`) */
    long cands_contradicted;      /* candidates retired because their delivery contradicted a recorded arm */
    long cands_measured;          /* candidates retired once they emitted their search's measurement */
    long cuts_shed;               /* held snapshots released (engine_shed_standby, solver/source_cut.h) */
    long perform_exhausted;  /* `remoteop.exhausted` notices this instance sent (perform_token_spent) */
    long joins_taken;        /* joined documents a timeline took (flow_join_take) */
    long joins_replayed;     /* of those, the ones a replay took again where its path had taken them */
    long host_exhausted;     /* exhaustions this instance was delivered (engine_host_exhausted) */
    long host_answers_extra; /* answers landing on an already-settled request, one per extra peer timeline;
                              * not a payment, so never added into `host_answered` */
    long host_answers_late;  /* answers refused because the session had already closed */
    long host_answers_refused; /* peer answers every holder's commitment record refused (engine_host_answer) */
    long host_answers_foreclosed; /* holders that refused one under a row a family member's take wrote */
    long host_terminated;    /* rendezvous a register let go of unanswered: an abort, a terminate, a departure */
    long paged_reqs;         /* synchronous requests a sale took with it */
    /* Whether the allocator's refusal edge reached the pager at all, which a zero `sold` cannot say:
       `paged_over + paged_unarmed + paged_floor + paged_shed + paged_sales + sold_spilled + (chain_spilled -
       park_moved_segs) + (snaps_shed - park_shed_stubs) + paged_reserve + paged_withdrawn + paged_raised + paged_park_spent ==
       paged_asks` and
       `paged_sales == sold`,
       asserted at engine_frontier_census. */
    long paged_asks;         /* times the allocator's refusal edge reached this engine (engine_reclaim_tail) */
    long paged_over;         /* …declined because the request exceeds the instance's whole limit */
    long paged_unarmed;      /* …declined because the reclaim safepoint was not armed (outside the flow step) */
    long paged_floor;        /* …answered at the frontier's floor: no member but the flow that is running */
    long paged_shed;         /* …answered by shedding a held snapshot (solver/source_cut.h) */
    long paged_sales;        /* …answered by a sale of the frontier's tail */
    long paged_reserve;      /* …answered by giving the sale's block to the asker, with nothing left to sell */
    long paged_withdrawn;    /* …answered by a sale withdrawn when the allocator refused it inside its block */
    long paged_raised;       /* …answered by an address-space ceiling a fresh read of the limit raised */
    long paged_park_spent;   /* …refused inside a park's member write with no move left (engine_park_move) */
    /* The moves a park's funding made to form its block (engine_park_fund_begin), no exit of the asks: written
       stubs' bytes and frozen segments moved to the disk tier. */
    long park_moved_stubs, park_moved_segs;
    long park_given_back;    /* members a park wrote and made stubs of (engine_park_give_back) */
    long host_owed;          /* members resting on the host (flow_host_owed_count) */
    long park_shed_stubs;     /* written stubs whose snapshot the stop's park shed before its walk, in `snaps_shed` */
    long sale_unfunded;       /* sales that found no reserve held and ran without their census */
    /* Each sale's one outcome (engine.c), summing to `sold`: written for an in-session restore, or waiting for
       the session's park because it ran unfunded, met a part with no writer, or holds a named reason. */
    long sold_restores, sold_waits_unfunded, sold_waits_gap, sold_waits_other;
    long restored;            /* written stubs a pick read back */
    long sold_spilled;        /* written stubs whose bytes the pager moved to the disk tier at the floor */
    /* What written stubs' DOM bytes took at their sales (flow.h's FlowSold `dom`), lifetime: the DOM entries and
       private segments moved, their bytes in KiB, and the stubs left standing on a DOM segment another holder
       reaches or the document shows. */
    long sold_dom_entries, sold_dom_segs, sold_dom_kib, sold_dom_kept;
    long snaps_shed;          /* written stubs on the disk tier whose snapshot the floor shed (flow_sold_shed) */
    /* Frozen heap segments only written stubs stood on, whose entries the pager moved to the disk tier at the floor
       (cow.h's cow_chain_spill), lifetime; read back by a restore, lifetime; and on the tier now, with their
       entries' bytes. */
    long chain_spilled, chain_filled, chain_out_segs, chain_out_bytes;
    /* The chain spill's asks with a disk tier installed, those a segment no pin reaches made read the pager's chain
       index (engine.c's engine_chain_spill), and the stubs those reads set aside and cow.c woke (flow.h's
       flow_sold_chain_least), lifetime, with in a dev build the reads its oracle compared; and the segments no pin
       reaches whose entries are here now. */
    long chain_pick_asks, chain_pick_reads, chain_pick_slept, chain_pick_woken, chain_pick_oracle_asks, chain_loose;
    long restored_spilled;    /* picks that read a written stub's bytes back from the disk tier */
    long sold_named;          /* objects and cells written stubs read back as themselves (JS_FlowGraphSettle) */
    long sale_over_reserve;   /* funded sales whose allocations asked for more than the block they gave back */
    long sale_refused;        /* funded sales whose census, survey or write the allocator refused in their block */
    long sale_reserve_kib;    /* the sale reserve held now, 0 when the allocator refused it or it was given */
    long sale_need_max_kib;   /* the most one sale's allocations asked for (c_alloc.h's span) */
    /* What held memory at the RAM floor's last answer (engine.c's engine_floor_census), all 0 before the first:
       the C heap's live bytes and footprint, the runtime's share, the sale reserve held, the written stubs
       standing and those on the disk tier, their writes' bytes still resident, what their records and graphs keep
       beside those bytes wherever the bytes are (JS_FlowGraphHeldBytes), the frozen heap chain's bytes a
       resident member stands on, and those written stubs alone stand on: its entries, and the component bytes
       and records they own (cow.h's CowChainBytes). */
    long floor_live_kib, floor_footprint_kib, floor_js_kib, floor_reserve_kib;
    long floor_wanted_bytes;  /* the request that answer refused, as its allocator asked */
    long floor_largest_bytes; /* the largest block the allocator answered there */
    long floor_stubs, floor_stubs_spilled, floor_sold_kib, floor_stub_held_kib;
    long floor_chain_resident_kib, floor_chain_stub_kib, floor_chain_stub_pod_kib, floor_chain_stub_rec_kib;
    /* Whether a reply ever became a program, per door. The `fetch()` reply (FLOW_PENDING_RESOLVE delivery) and
     * core/xhr/xml_http_request.c's `xhr_take_reply` both end in engine_queue_fetched_script, so without these
     * a network chunk is indistinguishable from the page's own bundle in `progStarts`. Each `…_asks` is
     * raised where the door holds a reply record, before the type gate (a network error, which has no body, is
     * in neither door's count); each `…_queued` beside the queue call. `0/0` is a door never reached, `0/N` a
     * door that queued nothing from N replies. `net_prog_queued` is raised inside engine_queue_fetched_script
     * for every caller, so `fetch_queued + xhr_queued <= net_prog_queued` (asserted) is an inequality:
     * test_forced.c's `loadScript` edge is a third caller. A door raising its queued count without the one
     * compile entry fails that assert. */
    long net_prog_queued;       /* programs queued at engine_queue_fetched_script, by every caller */
    long net_prog_fetch_asks;   /* reply records the `fetch()` reply door examined for a program */
    long net_prog_fetch_queued; /* …and how many of them it queued: `queued <= asks` is asserted */
    long net_prog_xhr_asks;     /* reply records the XMLHttpRequest reply door examined for a program */
    long net_prog_xhr_queued;   /* …and how many of them it queued: `queued <= asks` is asserted */
} EngineFrontierCensus;
void engine_frontier_census(EngineFrontierCensus *out);

/* How many program rows of the live frontier stand on an address whose bytes have not arrived: a gauge, which
 * is why it is not a field of the lifetime census above. Beside `rootProgramsAwaitedAtSeed` it separates a
 * bundle that arrived whole (this 0) from one whose bytes never came. It is summed per member, since a fork
 * copies its parent's rows, so no inequality against the at-seed row holds in either direction (forks raise
 * it, sales lower it) and none is asserted. */
long engine_rows_awaiting_bytes(void);
/* One member's share of that gauge: its rows still owed their bytes (DYN_SCRIPT_SRC). */
int engine_flow_rows_awaiting(const struct Flow *f);
/* How many of those rows no FLOW_PENDING_DOCSCRIPT entry on the member's register names by `dyn_id`.
 * engine_queue_into makes the park with the row and the delivery retires both, so a resident member's answer is
 * 0. Not asked of a stub, whose register holds only its stand-ins. */
int engine_flow_rows_unparked(const struct Flow *f);

/* Whether any program has started in this instance: one monotone bit (`g_prog_starts` crossing zero), read by
 * the @H surface to mark records minted before the page's own code ran a line. Provenance answers the firing
 * question, and engine_prov_of_running_path never answers `observed`, so markup-only addresses grade
 * `derived`; this is the second predicate over the same start fact, for reporting. A count crossing zero,
 * not `g_deepest`, which is a high-water mark. Nothing branches on it. */
int engine_any_program_started(void);

/* The four notes the two reply doors write (see EngineFrontierCensus's `net_prog_*` rows): one entry per door
 * per side, so a caller cannot state the door and forget whether the gate passed. The door is not a parameter
 * of engine_queue_fetched_script, because the transport is not a fact of that spec step; the cost is that the
 * door partition is an inequality against that entry's total. The ask is raised where the door holds a reply
 * record and before any type is read; engine_frontier_census catches a queued note without its ask. */
void engine_note_net_prog_fetch_ask(void);
void engine_note_net_prog_fetch_queued(void);
void engine_note_net_prog_xhr_ask(void);
void engine_note_net_prog_xhr_queued(void);

/* The cycle collector's slices and their thread time on the pricing clock (lifetime; engine.c's
   engine_collect_slice). */
long long engine_gc_slices(void);
long long engine_gc_us(void);
/* The most engine work one collector slice banked, host turns inside it included (lifetime). A slice ends at the
   first step boundary at or past the quantum, so this exceeds ENGINE_QUANTUM_WORK by at most one step's work. */
long long engine_gc_slice_work_max(void);
/* The batches RAM pressure sold a member in (lifetime). */
long long engine_gc_sale_batches(void);
/* What a host turn inside a step must leave as it found (solver/quantum.h's quantum_step_turn_point): the
   instance's banked work, the running flow and its standing count, the frontier generation and the residency
   work. Any difference is an entry the host made into the engine while a step waited on its stack. */
typedef struct {
    int64_t     service_work, residency_work;
    uint64_t    standing;
    unsigned    frontier_gen;
    const void *running;
} EngineTurnWitness;
void engine_turn_witness(EngineTurnWitness *out);

/* What this instance's timelines did with the routed records handed to it. `delivered` counts tasks queued
   (each is HTML §9.3.3 step 8's one global task at the receiving Window; engine_routed_task_census says how
   each ended), and `refused` counts records a timeline consumed as not its own (the other side of a sender
   branch it has taken a side at). Both are lifetime counts per (record, timeline) attachment: a routed
   record is attached to every live flow of the receiving document (engine_route), so a handler's invocation
   count is a count of timelines, never of records routed. `zero_delivery` is a gauge of routed records no
   timeline has admitted: it may fall, a record in flight looks like a lost one, and it is a loss only on a
   receiver drained to a stall. All three are read together. */
void engine_routed_census(long *delivered, long *refused, long *zero_delivery);
/* Records refused at an inbound edge because their marks word is none engine_record_head writes: routed
   deliveries, performed operations and peer answers, a lifetime count per arrival (before any timeline). */
long engine_peer_marks_refused(void);
/* Records refused at the same edges, and world-gone notices, because a world vector they state is not one
   world_serialize writes (world.h's world_vec_well_formed): a lifetime count per arrival. */
long engine_peer_vectors_refused(void);

/* The orphan surface's census, per session: `driven` counts drives seeded (a take succeeded and
 * engine_sibling_assemble put the drive on the frontier), never runs; whether a drive ran is answered by its
 * own finding. `asked` counts flows that reached the orphan rung, which flow_step asks below the three
 * clock-driven sources, so it means no program, job, delivery, checkpoint or lifecycle stage was due and no
 * rendering opportunity, timer or idle work either. Read on a fresh session (on a resumed one a take can route
 * to a waiting flow without raising `driven`):
 *     asked == 0                  no flow reached the rung: read solver/cold.h's `stepUnits` `none` row (with
 *                                 @WFQ's `unrun`) first, then `framed`, `outOfPrograms` and `blocked`, and
 *                                 the clock-arrival counters
 *     asked > 0, driven == 0      the walk found no uncalled function: a fact about the page
 *     driven > 0, finding absent  the drive did not get far enough: displacement
 * The last row cannot say whether the drive was never picked or was cut short; telling them apart needs a
 * picked marker a fork does not copy, since `orphan`, `fn` and `visits` are all inherited. */
void engine_orphan_census(long *driven, long *asked);
/* Which arm decided each ask of the orphan rungs' gate, "can outstanding work still run this flow's page code":
   `none` (no, so a drive may be seeded or resumed), `program` (a script row or a program reply is owed),
   `reaction` (a fetch() reply whose promise holds a reaction is owed) and `uninspected` (a reply whose listeners
   this engine does not inspect is owed). `asks` is their sum, asserted here. */
typedef struct { long asks, none, program, reaction, uninspected; } EngineOrphanGateCensus;
EngineOrphanGateCensus engine_orphan_gate_census(void);
/* Which exit each orphan ask took, one struct so the partition is one sample: `memo` (the generation cache
 * answered without walking), `empty` (the walk found no takeable body; the walk sees only bodies with a live
 * function object) and `took`. `asked == memo + empty + took` is asserted at engine_step_unit_runs. A high
 * `memo` puts the cost in each walk; a low one means nearly every ask enumerates `rt->gc_obj_list`. Per
 * session, like `asked`; nothing branches on them. */
typedef struct {
    long memo;    /* the generation cache answered and no walk was performed */
    long empty;   /* the walk ran and the heap held no takeable body */
    long took;    /* the walk handed a body over */
} EngineOrphanExits;
EngineOrphanExits engine_orphan_exits(void);
/* How many drives came from the walk's preferred pass (quickjs.h's JS_OrphanPreferredTakes); see the
   definition. */
long engine_orphan_preferred(void);
/* Over how many distinct scripts the drives were spread (quickjs.h's JS_OrphanScriptsDrawn), a fact independent
   of the preference count, since a drive count cannot tell a spread run from a monopolised one. */
long engine_orphan_scripts(void);

/* The ends of HTML §9.3.3 "Posting messages" step 8's task, so a handler that ran fewer times than the engine
 * delivered can be explained: the event fired; step 8.1 declined it (the target is not same origin with the
 * requested origin); the target's Document was destroyed (HTML §7.5.10 "Destroying documents" step 5); the task
 * went abrupt; or a park handed it back to the delivery queue for the resumed session. A task that never ran is a
 * dropped work item, the one defect. Counting the
 * receiver's fetches cannot answer this, because engine_pending_fetches dedups identical requests from N
 * timelines. The sum of ends is at least `delivered`, never necessarily equal: a fork gives each arm its own
 * job array over the parent's records (flow.c's flow_job_fork), so one queued task can be delivered once per
 * arm. A sum below `delivered` is a task queued and never run. */
enum {
    ROUTED_TASK_FIRED = 0,        /* §9.3.3 step 8.7: the event was fired at the target Window */
    ROUTED_TASK_TARGET_ORIGIN,    /* §9.3.3 step 8.1: the target is not same origin with the requested origin */
    ROUTED_TASK_TARGET_GONE,      /* §7.5.10 step 5: the target's Document was destroyed */
    ROUTED_TASK_THREW,            /* the task itself went abrupt before it could fire anything */
    ROUTED_TASK_RETRACTED,        /* handed back to the delivery queue before a park (flow_job_retract_external) */
    ROUTED_TASK_END_N
};
/* Report the end a routed task reached, at the line that is that end. TARGET_GONE has two such lines because
 * §7.5.10 step 5 is reachable at two moments: core/frame/window_message.c when the task runs and finds the
 * navigable destroyed, and solver/flow.c's flow_job_drop_realm when step 5's removal walk takes the queued task
 * off a destroyed document's queue. Once per task: the task records which end it reached, so a re-entered
 * machine cannot count twice. */
void engine_routed_task_end(int end);
/* The end counts, filled into `ends[ROUTED_TASK_END_N]`; read together, like engine_routed_census. */
void engine_routed_task_census(long *ends);

/* The orphan round trip's two numbers this session: waits for a parked drive's function that a take satisfied,
   and waiting drives that finished never having been handed one (the cold tier counts rebuilds, ColdResumed's
   `orphans`). `unmet` is the verdict: a cross-session function name that round-trips as text while naming
   nothing yields drives that call nothing and report nothing, so zero unmet on unchanged bytes is the
   feature's claim. `met` may exceed the records, since a waiting drive forks arms while it replays. */
void engine_orphan_claims(long *met, long *unmet);
/* The calls resumed drives built, and of those the ones built while their record still took the seed ahead of the
   cursor (engine_orphan_resume), which leave the recorded path. Lifetime. */
void engine_orphan_resumes(long *built, long *off_record);
/* Seats `f`, a freshly seeded @S candidate, on the `n` drives its search's detecting flow had called (each body's
   locator `hash[i]`, the handle `doc[i]` of the document it belongs to and `again[i]`, flow.h's `orphan_again`), in
   that order. The candidate waits for
   each body as a resumed drive does (engine_orphan_route) and builds each call where its replay runs out, so it
   stands on the detecting flow's whole path and a fire states that path's acts. Copies the arrays. */
void engine_orphan_wait_seat(struct Flow *f, const uint64_t *hash, const uint32_t *doc,
                             const unsigned char *again, int n);

/* The DOM registers the wrapper identity map's counter for the scheduler's diagnostic line, so the solver does
   not include node.h and pull in Lexbor. */
void engine_set_wrap_stats(void (*fn)(long *n, long *realms));

/* Release the solver's agent-lifetime state in one call: this half's entry in core/platform.h's release
 * column, so no host can omit a table. The emission tables are plain `malloc` with no JSValue or atom, so no
 * quickjs leak walk can ever report them; a missed free is invisible. The frontier is not released here (see
 * solver_frontier_free). */
void solver_agent_free(JSContext *ctx);

/* Release the frontier while the browser is still standing: the first step of a host's teardown, before
 * core/platform.h's release column and so before solver_agent_free. A suspended flow's heap-frame chain holds
 * the step machines of every builtin and browser algorithm it is stopped inside (a dispatch, a custom-element
 * reaction, HTML §8.1.4.6 Runtime script errors' report), and tearing one down runs its `fini`, which reads
 * that component's agent state; so the flows must go while the platform exists. For example, a flow parked
 * inside an `error` dispatch gives back the global's in-error-reporting-mode flag, kept under a private Symbol
 * the agent owns.
 *   The two calls stay separate because the browser half claims slots in this half (the timer step, the
 * rendering step, the document-load step, the wrapper census, the source registry's encode sets) and releases
 * them in its own column, between the two. Each end asserts the other ran (solver_agent_free reads a latch
 * this sets; core/platform.c asks the runtime's step-machine census), so collapsing them aborts. */
void solver_frontier_free(JSContext *ctx);

/* The sold members' cost both ways, as a JSON object (engine.c's sale census). Composed between steps, so a refused
   allocation loses `b`, an absent census, which the composition between steps answers by selling at rest and
   composing again. */
int engine_sale_census_json(JsonBuf *b);   /* written at the end of `b`; 0 when `b` was lost */

#endif
