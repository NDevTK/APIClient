/* THE EVENT LOOP'S OWN STATE — HTML §8.1.7, and it TIME-TRAVELS.
 *
 * WHY THIS IS A COMPONENT AND NOT TWO STATICS. An event loop has state of its own that no task source owns: in
 * this engine the VIRTUAL CLOCK (there is no wall clock to wait on, so the clock is the moment the loop has
 * advanced to), §8.1.7.1's LAST RENDER OPPORTUNITY TIME, and the INSERTION ORDER a task source breaks its own
 * ties by. Each of those lived as a `static double` — the clock in core/timing/timer.c, the render opportunity
 * in core/rendering/rendering.c — and each said in its comment that it belonged to the event loop rather than
 * to the file it was in. A fact stated in two files is answered in two files.
 *
 * IT IS PER-FLOW, and that is the whole reason it moved into the heap. A code flow is a complete timeline of
 * this event loop: it runs its own tasks, in its own order, and parks and resumes byte-identically. Virtual
 * time is DERIVED from that order — it is a function of which tasks this flow has run — so a clock shared with
 * the flow next door is a clock another timeline moved. Concretely, with one static: flow A fires a
 * `setTimeout(f, 10000)` and the agent's clock jumps to 10000; flow B, whose own tasks have reached moment 0,
 * then sets `setTimeout(g, 0)` and gets an expiry of 10000, and a flow parked before either resumes into a
 * clock it never advanced. §Time-travel-resume's razor calls that a CAP: a resume that is not byte-identical.
 *
 * SO THE RECORD IS A HEAP OBJECT, whose property writes the per-flow COW delta already captures — the same
 * mechanism §8.12 Animation frames's map of animation frame callbacks and §9.4.4 Message ports's port
 * message queue use, for the same reason CLAUDE.md gives: platform data a flow queues is a JS value, never
 * malloc'd C. It is built at agent init, which is pre-boot, so it is BASELINE and every flow's writes to it
 * are captured rather than shared.
 *
 * IT IS PER-AGENT AND NOT PER-REALM, which is the other half of the answer. §8.1.7 gives one event loop to a
 * similar-origin window agent, and a document and its same-origin iframe are ordered by that ONE loop: a
 * per-realm clock would order the parent's timers against the child's by nothing at all. §8.7 Timers's map of active
 * timers is the opposite — HTML puts one on every global — so the two live in different places on purpose.
 *
 * A MOMENT IS A VALUE, NOT A `double`, AND THAT IS THE WHOLE OF THE CONCOLIC CLOCK.
 *
 * §8.7 Timers's `run steps after a timeout` step 3 sets the map of active timers to "startTime plus
 * milliseconds", and `milliseconds` reaches this engine from a page that may have written
 * `setTimeout(f, someUnknown)`. The sum is then unknown, the entry is ordered against every other by a FORK
 * (both orders are real programs), and firing it moves this clock to a moment nothing computed. A `double`
 * cannot hold that, so every attempt to fire such a timer aborted here — which meant the sibling arm that
 * KEEPS the unknown, the one arm the whole §8.7 step-4 fork exists to produce, could never run a single
 * callback. Every `setTimeout` over attacker- or config-derived input died at that line.
 *
 * So `eventLoopNow` and §8.1.7.1's last render opportunity time are VALUES: a number, or unknown external
 * input carrying its provenance, its domain and — when the code computed one — its concrete example. Nothing
 * is picked, clamped or read off an example: §Solver-half's rule is that a moment no arm decided is not a
 * number to guess but a question, and the question is asked below.
 *
 * WHICH MAKES ORDERING THIS COMPONENT'S JOB, AND IT IS THE ONE SPELLER OF IT. Two moments are compared in
 * three places — the timer source orders one expiry against another (§8.7 `run steps after a timeout`
 * step 4.2), the in-parallel rendering loop orders the next frame against the clock (§8.1.7.3 step 2.1's
 * choice of task queue), and this file's own invariants order a move against the moment already reached. If
 * each spelled its own relation, one flow could answer the SAME question two ways: decide `A < B` true under
 * §8.7's name and false under §8.1.7's, and stand in a world neither arm is in — the path constraint is keyed
 * by the identity of the value a branch tests, and two names are two keys. They are one relation on one clock,
 * so there is one spelling of it, here.
 *
 * AND THE MONOTONICITY ASSERT IS READ FROM THAT DECISION RATHER THAN RE-EVALUATED. `when >= now` is a
 * comparison, and over an unknown a comparison is not a fact to test but an arm to take — asking it inside an
 * assertion would FORK, minting a sibling flow whose only content is a violated invariant. The proof already
 * exists: the caller reached the move by ASKING the ordering (event_loop_before), so the arm it took is in
 * this flow's own constraint, and the assert READS it (event_loop_before_decided, which never forks). It fires
 * on a DECIDED CONTRADICTION and stays silent on uncertainty, which is the one direction §Solver-half allows
 * anywhere else in this engine: a contradicted branch is pruned, an undecided one keeps both arms. */
#ifndef ENGINE_HOST_BROWSER_CORE_TIMING_EVENT_LOOP_H
#define ENGINE_HOST_BROWSER_CORE_TIMING_EVENT_LOOP_H

#include <stdint.h>

#include "quickjs.h"

/* Declared ONCE PER AGENT, before any page script runs — the record must be in the pre-boot baseline. */
void event_loop_init(JSContext *ctx);
/* Undone ONCE PER AGENT, from core/platform.c's release column — which takes the RUNTIME, because the record
   this gives back is the agent's and not any realm's. */
void event_loop_free(JSRuntime *rt);

/* THE CLOCK HAS TWO MOVERS AND FOR A LONG TIME IT HAD ONE, WHICH IS WHY EVERY DURATION THIS ENGINE MEASURED
 * WITHIN ONE TASK WAS EXACTLY ZERO.
 *
 * A TASK SOURCE BECOMING DUE moves it absolutely (event_loop_advance_to, below): the loop jumps to the moment
 * the next thing it selected is due at. Those are the only two callers this file ever had — a timer expiry and
 * a rendering frame — and BOTH of them run BETWEEN tasks. So within one task nothing moved the clock at all,
 * and for the agent's first realm, whose HIGH RESOLUTION TIME Level 3 §4 Time Origin is stamped from this
 * clock at creation, that number was 0 and stayed 0.
 *
 * HTML §8.1.7.3 Processing model SAYS OTHERWISE IN ITS OWN STEPS. Its continual list reads the unsafe shared
 * current time TWICE around one task — step 2.2 "Set taskStartTime to the unsafe shared current time", then,
 * after step 2.6 "Perform oldestTask's steps" and step 2.8's microtask checkpoint have both run, step 3 "Let
 * taskEndTime be the unsafe shared current time" — and step 4 hands both to "Report long tasks". A pair of
 * reads bracketing one task, differenced, is the standard stating that TIME PASSES WHILE THE TASK'S STEPS RUN.
 * On a clock only a task SELECTION moves, taskEndTime is taskStartTime, every long task is 0ms long, every
 * `performance.now()` delta inside a handler is 0, and a page that waits for time to pass inside one task —
 * a busy-wait spinner, a frame-budget guard, a benchmark loop — has no exit condition it can ever satisfy.
 * Nothing is capped and no bound is violated when that happens: the loop is preemptible bytecode and the flow
 * parks and resumes for ever. It simply never emits again, which is worse than a crash, because it looks like
 * exploration.
 *
 * SO THE SECOND MOVER IS THE WORK THE RUNNING FLOW PERFORMED, AND IT IS NOT A WALL CLOCK. That is a design
 * constraint of this whole project rather than a simplification, and it is the same one core/timing/hr_time.h
 * gives for declining the jitter HIGH RESOLUTION TIME Level 3 §4 Time Origin permits (its `coarsen time`
 * step 3, "In an implementation-defined manner, coarsen and POTENTIALLY JITTER timestamp such that its
 * resolution will not exceed time resolution"): §Testing's solver differential is the only oracle
 * the SOLVER's semantics have, and its entire content is that ONE build must agree with ITSELF about one
 * document across several schedules. A real clock is not a function of the flow's path — it is a function of
 * the machine, the load average and which sibling held the thread — so every timestamp under it becomes a
 * disagreement the gate reports as a scheduling bug, and a flow parked to the cold tier on Monday resumes
 * into a clock that moved without it. §Time-travel-resume's razor calls exactly that a CAP: a resume that is
 * not byte-identical. Work-derived, the clock is a pure function of the flow's own path, so a park is invisible to it.
 *
 * AND THE SECTION IS THE DEFINITION'S, NOT THE CALLER'S — A PULL THAT WILL CATCH THE NEXT READER TOO.
 * HIGH RESOLUTION TIME Level 3 §3 Tools for Specification Authors CALLS `coarsen time`, from three of its
 * four definitions, and never says "jitter"; the definition, its four steps and the resolutions they pick
 * are in HIGH RESOLUTION TIME Level 3 §4 Time Origin, where the standard's own index puts it. A definition
 * and its callers wear the same words, so a checker scoring an attribution by prominent USE confirms the
 * caller: this pair is settled by reading the section, never by counting links into it.
 *
 * HIGH RESOLUTION TIME Level 3 §2.1 Clocks IS WHAT MAKES THAT CONFORMING RATHER THAN A LIBERTY TAKEN. It
 * requires of the monotonic clock exactly two things: its unsafe current time "never decreases", and it "only
 * exists within a single execution of the user agent, so it can't be used to compare events that might happen
 * in different executions". Both hold here — advance_to's monotonicity invariant is the first, and a virtual
 * clock is the second by construction. What §2.1 says about matching real-world time is deliberately NOT a
 * requirement: "All clocks on the web platform ATTEMPT to count 1 millisecond of clock time per 1 millisecond
 * of real-world time, but they differ in how they handle cases where they can't be exactly correct." An engine
 * with no wall clock to attempt it against is such a case, and §2.2 Moments and Durations says the rest —
 * moments "represent points in time, which means they can't be directly stored as numbers", and a duration is
 * "the distance from one moment to another from the same clock". Nothing a page can read compares this clock
 * to another one.
 *
 * The unit of work is the running flow's reply clock (solver/engine.h's engine_loop_clock): its path coordinate
 * (solver/flow.h's `path_work`, a compile left out) plus its waits for replies and deadlines (`reply_skip`), which
 * every agent of the flow reads. Two nearby quantities that are not it each break the razor in a different place.
 *   — solver/engine.h's `engine_sched_events` is AGENT-GLOBAL: forks taken, flows created, jobs run, context
 *     switches. A flow's clock would move because a SIBLING forked, so the same flow on two schedules reads
 *     two clocks and a resume observes moments its own path never produced.
 *   — the count of times the interpreter's yield POLL was reached is schedule-dependent for a subtler reason:
 *     a poll happens when the request byte is raised, and a raise from the budget or a rank change landing on
 *     an already-raised byte adds no poll while one landing on a clear byte adds one. The number of polls is
 *     therefore a fact about the schedule.
 * The path coordinate is neither: it is what the flow DID, in the order its own bytecode says, and it is identical
 * on every schedule, across a park and across a rebuild's replay.
 *
 * The clock is therefore a function of the reply clock and not a fold of its batches. The record holds the base
 * a task source last moved it to and the reply clock that move stood at; a read divides the exact integer count
 * since then once (event_loop_now). Folding each batch into the moment would make it depend on how the batches
 * were split, because floating-point addition is not associative, and the split is the schedule-dependent poll
 * count above. And since the record stores no coordinate the work reached, an arm placed back below its
 * parent's coordinate reads the clock at its own.
 *
 * The base rides the per-flow COW delta, like every other field of this record and for the reason the note at
 * the top of this file gives: a sibling's jump moves only its own clock, and a discarded sibling's time never
 * happened.
 *
 * THE RATE IS A CALIBRATION AND NOT A GRANULARITY, so §NO BOUNDS' rule about naming a policy input does not
 * reach it: a granularity decides how often a flow OFFERS to rest and a bound decides that work will not
 * happen, while this decides only how fast MODELLED time runs against modelled work — no flow runs less far
 * under any value of it. It is fixed here rather than made tunable for the same reason the coarsening declines
 * the jitter HIGH RESOLUTION TIME Level 3 §4 Time Origin's `coarsen time` permits: a clock
 * that is a function of a SETTING is a clock two configurations of one build disagree about, and the
 * differential's whole content is that they must not. */
#define EVENT_LOOP_WORK_PER_MS 100000.0

/* The VIRTUAL clock, in ms since the agent started — the one clock every task source is ordered by, and the
   one an Event's `timeStamp` and a file's modification time are stamped from. A moment: a number, or unknown
   external input. It is the reply clock's function: the base where the reply clock stands where the base was set
   (the base value itself, not a sum equal to it, because §8.1.7.1's last render opportunity time is asserted
   identical to it and a derivation of an unknown moment is not identical to that moment), and otherwise the base
   plus the reply clock's units since. OWNED.
   That second term is HTML §8.1.7.3 Processing model's own: its continual list reads the unsafe shared current
   time at step 2.2 (taskStartTime) and at step 3 (taskEndTime), around step 2.6's task steps, so time passes
   while a task runs. It is not event_loop_advance_to: a timer whose expiry passes mid-task is due at the next
   selection (step 2.6 runs the task to completion first), so advance_to's rule against stepping over a due
   source does not apply to it. */
JSValue event_loop_now(JSContext *ctx);
/* Named residual. Not covered: work retired with no flow running moves no clock (solver/engine.h's
   engine_loop_clock reads 0 there), so the pre-boot baseline's tree construction (HTML §13.2.6), which this
   engine runs there, passes in no time; a move there would write the shared baseline every flow layers over,
   which is right once a flow exists and wider than needed before one does. Next diff builds: a baseline count
   for that one span, admitted only while the frontier holds no flow and asserted unreachable once one exists.
   Absence shows as: a duration whose two ends bracket tree construction is 0 whatever the document's size
   (PerformanceNavigationTiming's domInteractive and domComplete). The first realm's time origin is 0 for
   another reason: every host installs its document, and so its first realm, before the tree walk runs. */

/* MAY THE CLOCK BE MOVED TO A MOMENT IT HAS NOT REACHED — THE JUMP'S OWN PREMISE, ASKED RATHER THAN ASSUMED.
 *
 * HTML HAS NO STEP THAT MOVES A CLOCK, AND THAT IS THE WHOLE OF WHY THIS QUESTION EXISTS. Every appearance of
 * the unsafe shared current time in HTML §8.1.7.3 Processing model is a READ — step 2.2's "Set taskStartTime
 * to the unsafe shared current time", step 3's "Let taskEndTime be the unsafe shared current time", the idle
 * arm's "Set this event loop's last idle period start time to the unsafe shared current time", and the
 * in-parallel list's "Set eventLoop's last render opportunity time to the unsafe shared current time". What
 * makes a source DUE in the standard is not an advance but a WAIT, stated in those words at both of the
 * sources this engine has: §8.1.7.3's in-parallel list step 1 is "Wait until at least one navigable ... might
 * have a rendering opportunity", and §8.7 Timers's run steps after a timeout runs "in parallel" and there
 * says "wait until global's associated Document has been fully active for a further milliseconds
 * milliseconds". A real browser's timer is due when REAL TIME reaches it.
 *
 * THIS ENGINE HAS NO REAL TIME, SO IT SUBSTITUTES A JUMP FOR THE WAIT — a substitution, not a model, and it
 * carries a premise: that nothing OUTSIDE this flow's own program can put a task on one of its queues at a
 * moment the jump would step over. Where that holds the jump IS the wait, because a wait with nothing to wait
 * for returns at once. Where it does not hold, the jump does not model the wait — it DECIDES it, and always
 * the same way: a virtual deadline of any size is reached instantly and therefore beats every real event
 * deterministically, however long the deadline and however near the event.
 *
 * What falsifies it is an arrival still to come: a reply in flight or a refusal whose arms are not forked
 * (solver/pending.h's `pending_arrival_outstanding`), or a peer's record or operation due past the reply clock
 * (solver/engine.h's engine_peer_arrival_ahead), each queueing a task at a moment the jump would step over. A
 * refused record in its waiting arm is not that: no reply is coming, so timers and frames run, as HTML §8.7
 * Timers and §8.1.7.3 Processing model run them where a request never settles. Nor is a peer holding a
 * reference to this document, which is why this asks the flow's queues and not `engine_set_referenced`.
 *
 * IT IS THE RUNNING FLOW'S DEBT, because it is the running flow's CLOCK: both fields of this record ride the
 * per-flow COW delta, so an advance lands in that flow's timeline and a SIBLING's outstanding reply is
 * delivered into the sibling's own register and its own delta. Asking the frontier instead would hold one
 * flow's timer behind another flow's network, which starves work for a debt its own timeline does not carry.
 *
 * WHERE IT ANSWERS 0 THE CALLER DOES NOT MOVE THE CLOCK AND REPORTS NO SOURCE DUE — which is the honest
 * answer and not a deferral: §8.1.7.3 step 2 runs a task only when the loop "has a task queue with at least
 * one runnable task", and a task whose expiry the clock has not reached is not runnable. The flow then has
 * nothing left to run, reports itself host-owed, and the scheduler suspends it until the host pays — the
 * ordinary park, at its own weight, holding every work item it had. Nothing is dropped, capped or reordered.
 *
 * WHERE A TIMER'S DEADLINE IS THE MOMENT AHEAD, THE ORDER IS NOT DECLINED BUT ASKED: event_loop_deadline_first
 * below. Whether the replies in flight arrive before the deadline depends on network latency, which is external
 * input, so their arrival is an unknown moment and the order is a predicate over it, forked where both answers are
 * possible: one arm moves the clock and fires the timer with the replies still owed, the other waits for them.
 * HTML §8.1.7.3 Processing model step 2.1 leaves the choice between task queues to the user agent ("chosen in an
 * implementation-defined manner"), and §8.7 Timers's run steps after a timeout lets the wait run long ("Optionally,
 * wait a further implementation-defined length of time"), so both orders are browsers' orders. The rendering
 * source's frame, a deadline of the same kind, asks the same predicate (core/rendering/rendering.c). */
int event_loop_may_advance(void);

/* The event loop's clock-driven task sources, in the order the idle ladder asks them: HTML §8.1.7.3 Processing
   model's in-parallel half (the rendering task source) and HTML §8.7 Timers (the timer task source). */
typedef enum { EVENT_LOOP_DEADLINE_RENDERING, EVENT_LOOP_DEADLINE_TIMER, EVENT_LOOP_DEADLINE_N } EventLoopDeadline;

/* A deadline's name in the race against an arrival: the question it stands for, which a re-execution asks again
   whatever the moment (a timer by the task insertion order it was armed at, a frame by how many rendering
   opportunities the timeline has taken). Both counts are the path's own acts, the same on a replay of it. */
#define EVENT_LOOP_DEADLINE_NAME_MAX 160
typedef struct { char s[EVENT_LOOP_DEADLINE_NAME_MAX]; } EventLoopDeadlineName;

/* Does the deadline `when` (named `name`) of the source `which`, ahead of the clock, come before the answers still
   to arrive on this flow? 1 when none can (event_loop_may_advance); otherwise the predicate `when` < their arrival,
   asked through event_loop_before (a restartable fork, so only between a flow's tasks), and a 1 licenses the one
   forward move to `when` that follows. The arrival is the earlier of the register's next (pending_next_arrival, one unknown per
   entry, named by its PEND_ENTRY ordinal) and a peer's record or operation due past the reply clock
   (engine_peer_arrival_ahead, named by its take's key), so a race whose arrival left is asked again of the next;
   the earliest timer is always the one asked, so a later deadline never races an arrival an earlier one preceded.
   The example is the arrival's due point, or the clock for one
   landed, so the run carrying the examples takes the order the modelled latency gives and the other arm is an
   assumption. Named residual. Not covered: the order of the replies among themselves is the host's. Next diff
   builds: an arrival order asked between answered replies, held until the deadline race's measured family size
   decides it, since it is the same principle at factorial cost. Absence shows as: a page whose behaviour depends
   on which of two requests answers first explored in one order only. */
int event_loop_deadline_first(JSContext *ctx, EventLoopDeadline which, JSValueConst when, const char *name);
/* The same order where the caller has shown that both orders are one outcome (the frame and every arrival still
   to come run no page code): no predicate is asked and no arm forked. A decision the path already holds over the
   pair answers it; otherwise the examples decide it as a concrete run takes it, the deadline where either has
   none. A 1 licenses the move as above. */
int event_loop_deadline_first_commuting(JSContext *ctx, JSValueConst when, const char *name);

/* The same predicate asked before an arrival that has already been answered: the delivery arm's half of the
   race (event_loop_race_arrival below). Asked whatever is owed, since the reply about to be delivered is the
   arrival in question; a 1 licenses the move as above. The paid arrival's example is the clock, so the run
   carrying the examples delivers it first and the deadline-first arm is an assumption. */
int event_loop_deadline_before_arrival(JSContext *ctx, JSValueConst when, const char *name);
/* The same order where it commutes (event_loop_race_commutes), asked as event_loop_deadline_first_commuting is. */
int event_loop_deadline_before_arrival_commuting(JSContext *ctx, JSValueConst when, const char *name);

/* What a clock-driven source answers the loop. `pending` is a read: 1 when the source may hold a deadline for
   the running flow; it asks nothing a fork would decide. `deadline` answers 1 and the source's next deadline
   in `*when` (JS_UNDEFINED on entry, owned by the caller on return) and its name in `*name`; it may ask the
   order among the source's own entries. `run` is the source's idle step (1 when it queued or fired its task).
   `runs_page_code` is a read: 0 only when the task `run` would queue now runs and queues none of the page's code. */
typedef struct {
    int (*pending)(JSContext *ctx);
    int (*deadline)(JSContext *ctx, JSValue *when, EventLoopDeadlineName *name);
    int (*run)(JSContext *ctx);
    int (*runs_page_code)(JSContext *ctx);
} EventLoopDeadlineOps;

/* Are the two orders of source `which`'s deadline and the arrivals still to come one outcome? They are when page
   code runs on neither side: (1) no arrival's delivery runs it (engine_arrivals_run_page_code), (2) the source's
   task runs and queues none (its `runs_page_code`), and (3) no page-visible record stamps the clock at a
   delivery: a resource timing entry ends at its reply's due point, the same in both orders. A reaction attached later sees both settled either way, and the task's own
   effects are those of its moment, which the order does not move. A race that commutes places no fork.
   Clause 2 holds beside clause 1 because a delivery running no page code still settles a promise the page may
   hold, and a task's code reads its state: ECMAScript §27.5.5.4.1 PerformPromiseThen queues a reaction job at
   once for a settled promise and at the settle for a pending one. Whether the page holds it is no path fact.
   Such a race can commute lazily instead: ordered with no fork, then, at the first observation of what the
   delivery settles (a reaction added, an abort), a flow rebuilt by re-execution (seed_from_baseline,
   flow_add_on_route) on a frozen decision vector answering the race's key the other way. */
int event_loop_race_commutes(JSContext *ctx, EventLoopDeadline which);

/* The moment of this clock at reply-clock unit `r` of the running flow, as event_loop_now is the moment at its
   current one. Owned.

   Named residual. Not covered: a page that compares a resource timing entry's times with the clock, or whose
   PerformanceObserver hears of an entry, in the order a commuting race answered. Next diff builds: the lazy commute
   event_loop_race_commutes describes, observed at the entry's read. Absence shows as: `performance.now() >
   entry.responseEnd` in a timer's callback answering one way in every timeline. */
JSValue event_loop_moment_at(JSContext *ctx, int64_t r);

/* A source claims its slot at its init with a static record and gives it back with NULL at its release. */
void event_loop_deadline_source_set(EventLoopDeadline which, const EventLoopDeadlineOps *ops);

/* 1 when some source may hold a deadline for the running flow. A read, so the scheduler's ladder can ask it. */
int event_loop_deadline_pending(JSContext *ctx);

/* The delivery arm's half of the deadline race, one predicate for every source: the earliest deadline any
   source holds (a later source wins only strictly before an earlier one, the order the idle ladder asks them
   in) is asked against the arrival about to be delivered, and on the deadline-first arm that source's idle step
   runs, re-asking the same predicates and reading their answers. A deadline ahead of the clock is asked through
   event_loop_deadline_before_arrival. `stamped` is 1 when the stamps queued the timer source's task ahead of the
   arrival: its deadline, which the clock has reached, is the one asked, where the reply was asked for before it,
   and it runs first where no race is possible. Returns 0 when the arrival is first or no deadline is held, else
   1 + the EventLoopDeadline that ran, or -1 where the deadline is first and a paced instance must wait for it.
   Asked from a flow's step between tasks. A later deadline is never asked against an arrival an earlier one
   preceded, so two sources cannot answer one arrival inconsistently. */
int event_loop_race_arrival(JSContext *ctx, int stamped);

/* Whether the next deadline any clock-driven source holds is ahead of the clock by a wait the host paces
   (solver/engine.h's engine_paced_holds), asked by the idle rung before any source is: the timeline then rests. An
   arrival already at hand and due before the deadline is no wait, so the clock moves to it. A replay rests here, and in
   the race above, where its recorded path did and was handed a routed record (solver/flow.h's flow_deliver_came). */
bool event_loop_paced_wait(JSContext *ctx);

/* How often each half asked its predicate: lifetime counts of the ask, ahead of the answer. The idle half is
   asked only after a refusal, so it is at most the licence's refusals; the delivery half before a delivery. */
void event_loop_deadline_race_census(long *idle_asked, long *arrival_asked);

/* HOW OFTEN THAT LICENCE WAS WANTED AND HOW OFTEN IT WAS REFUSED — the partition of a count solver/result.c
   already publishes, and the reason it needs one. `stepReachedIdleLife` is exactly the descents the TIMER rung
   declined, which is TWO reasons at any value: no source became due, or a source WAS due and the function
   above refused to manufacture its dueness. The first is a fact about the page's own timers; the second is
   this engine declining to substitute a jump for a wait it cannot represent, which is the residual stated
   above. A reader holding `fire-due-timer: 0` could separate "nobody asked" from "asked and nothing came of
   it" once the ask rows landed, and could not separate those two — so the row that decides whether a run's
   whole reach was lost to an unpaid debt did not exist.
   BOTH OR NEITHER, and the kinds are LIFETIME counts released by nothing, matching the scope of the clock
   asks a reader reads them against. `declined <= asked` holds by construction: both are raised in one
   evaluation at the ask, ahead of the answer. */
void event_loop_advance_census(long *asked, long *declined);

/* MOVE THE CLOCK to the moment a task source becomes due. `due` is the earliest moment ANOTHER source is
   already due at, or JS_UNDEFINED when none is — the caller has it, because it is what decided this move.
   THREE invariants are asserted here rather than trusted to the caller: time may not run backwards, the
   loop may not step OVER a source that becomes due first, and a move to a moment the clock HAS NOT REACHED
   may only be made while event_loop_may_advance holds. All three are read from what the caller's own ask
   decided (see the header note); none is re-evaluated, because over an unknown that is a fork.
   IT IS AN ABSOLUTE MOVE, so it also RETIRES the work counted since the last one: `when` is a moment on this
   clock that the caller has already established is at or after the moment the loop stands at, and the work
   that got the loop there is subsumed by it rather than added to it.
   The running flow's reply clock moves with it, to the first unit at or after `when`'s example, and a known
   `when` is replaced by that unit's moment, so the clock stays the reply clock's function. */
void event_loop_advance_to(JSContext *ctx, JSValueConst when, JSValueConst due);
/* The end of HTML §8.1.7.3's wait for a source due at `when` that its caller decided strictly ahead of the clock:
   the clock moves to `when` (event_loop_advance_to, `due` as there), unless the work the deciding asks retired
   since the caller's read (a race's fork and the values it minted, charged to the running flow) has carried it to
   or past `when`. Then the source is due at the moment the loop stands at and nothing moves. The licence a race
   raised is spent either way. */
void event_loop_reach(JSContext *ctx, JSValueConst when, JSValueConst due);

/* §8.1.7.1's LAST RENDER OPPORTUNITY TIME — the moment the rendering task source last became due. OWNED. */
JSValue event_loop_last_render(JSContext *ctx);
/* HTML §8.1.7.3 Processing model's in-parallel list step 2, "Set eventLoop's last render opportunity time to the
   unsafe shared current time": the clock as the wait before it left it (event_loop_reach), which is the frame's
   moment where the wait moved the clock there and the later moment the clock stands at where the asks since the
   frame was computed had already carried it past. Counts the opportunity. */
void event_loop_set_last_render(JSContext *ctx);
/* The work on the running flow's reply clock (solver/engine.h's engine_loop_clock) since rendering last had its turn:
   since the last rendering task ended, or was queued where it has not run yet, or since the agent's origin before the
   first. A coordinate of the path, so a replay of it reads the same. The setter above states a task's queueing, and
   the task states its end with event_loop_rendering_turn. */
int64_t event_loop_since_rendering(JSContext *ctx);
void event_loop_rendering_turn(JSContext *ctx);
/* Whether a rendering task is queued that has not ended. */
bool event_loop_frame_queued(JSContext *ctx);

/* What the person did on this timeline since a rendering task last ended: nothing, acts of the kinds gathered to one a
   frame alone (a move, a wheel), or one the page is to answer with a frame (a press, a release, a key). */
typedef enum { INPUT_SINCE_FRAME_NONE, INPUT_SINCE_FRAME_GATHERED, INPUT_SINCE_FRAME_DISCRETE } InputSinceFrame;
/* An act of the person's ended, stated by the machine that performed it. */
void event_loop_input_turn(JSContext *ctx, bool discrete);
InputSinceFrame event_loop_input_since_frame(JSContext *ctx);
/* The acts that had come when the first of INPUT_SINCE_FRAME_DISCRETE ended (solver/engine.h's engine_person_acts_come):
   those go before the frame, and a later one after it. */
int64_t event_loop_input_before_frame(JSContext *ctx);
/* event_loop_since_rendering, or since the person's last act ended where that is later. */
int64_t event_loop_since_input(JSContext *ctx);
/* How many times the setter above has run on this timeline: the rendering opportunities taken, per flow. */
double event_loop_render_opportunities(JSContext *ctx);

/* IS MOMENT `a` BEFORE MOMENT `b` ON THIS CLOCK? — the one comparison of two moments this engine has, and a
 * FORK wherever either is unknown: both orders are real programs (the page's other timer runs second in one
 * of them), and picking one deletes the other.
 *
 * ASKED AS A RESTARTABLE BRANCH, which every caller of it can promise and most sites cannot. §8.1.7.3
 * "Processing model" step 2.1 chooses the next task queue "in an implementation-defined manner", so this walk
 * runs BETWEEN a flow's tasks: the flow is switched in and nothing of it is on any stack, so the sibling is
 * assembled with no frame and re-entering its scheduler step re-runs the same walk and replays the arm
 * recorded for it. A caller that cannot make that promise must not call this.
 *
 * REFLEXIVITY IS DECIDED AND NOT ASKED: a moment is not before ITSELF, whatever it is, so an ask over two
 * copies of one moment answers 0 without minting a predicate. Without that, `advance_to(now)` — which the
 * rendering loop performs whenever the clock has already moved past the frame it was about to take — would
 * ask a question with one feasible answer and park a sibling exploring a world that cannot happen. */
int event_loop_before(JSContext *ctx, JSValueConst a, JSValueConst b);

/* THE SAME QUESTION, READ RATHER THAN ASKED — 1 decided `a < b`, 0 decided otherwise, -1 not decided by this
   flow. It NEVER forks and never records, which is what makes it usable inside an invariant. -1 is the honest
   answer for a pair this flow never ordered, and an assert built on it fires only on a contradiction. */
int event_loop_before_decided(JSContext *ctx, JSValueConst a, JSValueConst b);

/* DO TWO MOMENTS COINCIDE? — the second half of the timer source's key, and a fork over an unknown for the
   same reason `before` is. §8.7 `run steps after a timeout` step 4.2 orders by `milliseconds` and the event
   loop's INSERTION ORDER is what breaks an exact tie, so the two questions are distinct and are asked
   separately: folding them into one `<=` would put "equal, and set first" into whichever arm the fold picked,
   and that is the case the tie-break exists for. */
int event_loop_coincident(JSContext *ctx, JSValueConst a, JSValueConst b);

/* A MOMENT PLUS A DURATION — ECMAScript §13.15.3's `+`, run by the ENGINE over operands either of which may be
   unknown. §8.7 step 3's "startTime plus milliseconds" and §8.1.7.3's next rendering opportunity are the same
   arithmetic on the same clock, so there is one of it. Where an operand is unknown the result carries that
   operand's provenance AND — when it has one — the real arithmetic run on its example; composing a number
   instead would be the invention §Solver forbids, and carrying a derived label instead of running the operator
   would be the recorded transform-expression §Re-execution forbids. OWNED. */
JSValue event_loop_moment_plus(JSContext *ctx, JSValueConst moment, JSValueConst delta);

/* THE INSERTION ORDER OF A TASK, allocated by the loop rather than by a source, because it is what orders two
   sources' tasks that become due at the SAME moment — and because a per-source counter cannot: §8.7 Timers's map of
   active timers is per-global, so two same-origin documents each hand out handle 1 and a tie between them
   would be decided by nothing. `_peek` answers the next number without allocating it, which is what makes it
   assertable that an entry this flow can see was queued on this flow's own timeline. */
double event_loop_task_seq(JSContext *ctx);
double event_loop_task_seq_peek(JSContext *ctx);

/* HTML §8.7 Timers's TIMER NESTING LEVEL OF THE CURRENTLY RUNNING TASK — the timer initialization steps'
 * step 3, "If the surrounding agent's event loop's currently running task is a task that was created by this
 * algorithm, then let nestingLevel be the task's timer nesting level. Otherwise, let nestingLevel be 0."
 *
 * IT IS THE EVENT LOOP'S AND NOT §8.7 Timers's MAP'S, and step 3's own sentence is why: the question names the
 * SURROUNDING AGENT's event loop, never the global whose `setTimeout` was called. An iframe's timer callback
 * calling `parent.setTimeout(f, 0)` IS nested — one invocation of this algorithm from inside another's task,
 * which step 3's note says is what the level counts ("it represents nested invocations of this algorithm, not
 * of a particular method") — and a per-realm home would answer it out of the parent's record, which is a
 * different question with a different answer. §8.1.7 Event loops states the carrier in the same words: "Each
 * event loop has a currently running task, which is either a task or null." That is one fact per agent, and
 * this record is where this engine keeps the agent's event-loop facts; §8.7 Timers's map of active timers is
 * per-global for the opposite reason and lives in core/timing/timer.c.
 *
 * 0 IS A POSITIVE STATEMENT, NOT A DEFAULT FILLING A HOLE. Step 10 ("Increment nestingLevel by one") runs
 * before step 11 hangs it on the task, so EVERY task the timer initialization steps create carries a level of
 * at least ONE — which makes 0 exactly step 3's "Otherwise" and never a value a reader has to guess the
 * provenance of. A task queued by any other algorithm publishes 0 for the same reason it reads 0: it was not
 * created by this algorithm. §8.7's own `run steps after a timeout`, reached by this engine's internal
 * callers, is one of those — it is a different algorithm and its task is not this one's.
 *
 * §8.1.7.3 Processing model DECIDES THE BRACKET, AND IT IS NARROWER THAN THE WHOLE TIME THE CALLBACK'S CODE RUNS:
 * step 2.5 is "Set the event loop's currently running task to oldestTask", 2.6 is "Perform oldestTask's
 * steps", 2.7 is "Set the event loop's currently running task back to null" and only THEN does 2.8 "Perform a
 * microtask checkpoint". So a promise reaction the handler queued runs with NO currently running task and its
 * own `setTimeout` is at level 0 — a `setTimeout(f,0)` chain routed through `await` is therefore NOT clamped,
 * which is a real difference a page can see and not a corner this engine may round off. It falls out
 * structurally here rather than being arranged for: a microtask is a separate job of the flow's queue, so it
 * is never inside the task's own bracket.
 *
 * IT TIME-TRAVELS like every other field of this record, which is what makes it answerable at all: two flows
 * are two timelines of one event loop, so "which task is running" has one answer PER FLOW and a C static
 * would hand flow B the level of a task only flow A ever ran. */
int event_loop_timer_nesting(JSContext *ctx);
/* §8.1.7.3 Processing model steps 2.5 and 2.7, performed by §8.7 Timers's own task and by nothing else — the
   task is the only thing that knows the level it was given, and the level is meaningless outside its steps. */
void event_loop_set_timer_nesting(JSContext *ctx, int level);

#endif
