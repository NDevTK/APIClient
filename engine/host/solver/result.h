/* THE RESULT DOCUMENT — one structure, built in C, read once by the host.
 *
 * The host is a BRIDGE and not a layer: it does ONE JSON.parse of one `@RESULT <json>` line and relays the
 * object. It does not stitch surfaces together, because stitching is structure, and structure here is the
 * engine's — the same reason identity and dedup are. Two lines (`@RESULT` endpoints, `@SEC` sinks) would make
 * the host assemble a document from parts, and a host that assembles is a host that can assemble wrongly:
 * an XSS-only page carries verified @S PoCs and no endpoints, and getting that case right is a property of
 * one document, not of two lines that happen to arrive together.
 *
 * Only what the ENGINE knows is emitted. The host fills its own empties (source maps, proto field maps) and
 * defaults anything absent, so a field this engine cannot yet answer is LEFT OUT rather than emitted as a
 * zero that reads like an answer.
 */
#ifndef ENGINE_HOST_SOLVER_RESULT_H
#define ENGINE_HOST_SOLVER_RESULT_H
#include "core/json_buf.h"   /* JsonBuf: the composers below write into the caller's */
#include <stddef.h>

#include "quickjs.h"

/* The messages of the uncaught errors the page's own run reported (solver/flow.h's flow_observed) and no report took back,
   one JSON array at the end of `b`: beside the person's world, one it does not have names where the solver took a path no
   browser takes. */
void result_own_errors_json(JsonBuf *b);
/* The whole document, as result_json_census composes it:
 *   { "fetchCallSites":[…], "securitySinks":[…], "_switches":N }
 * `_switches` is the scheduler's context-switch count — the host's WFQ reads it as the observable that the ONE
 * BFS actually interleaves rather than running its flows FIFO. */

/* One census sample's five composed objects (result_swap_json, result_cold_json, result_heap_json, result_wfq_json,
   solver/decide.c's decide_fork_json), each a buffer owned by whoever holds the struct. A host that prints the
   census and the document at one instant composes the census once (engine_census_emit) and hands it here. */
typedef struct ResultCensus {
    JsonBuf swap, cold, heap, wfq, fork_at;
} ResultCensus;

/* Which rows a document composes. RESULT_WHOLE is every row. RESULT_SURFACE states `_wfq`, `_cold` and `_heap` as
   null, a statement that this document did not walk them: those three walk every member and the runtime's heap,
   so they cost host time that grows with the frontier and is charged to no flow. A host merging findings on its own cadence asks for the surface; a reader of the order
   and the memory asks for the whole document when it wants one. */
typedef enum ResultRows { RESULT_WHOLE, RESULT_SURFACE } ResultRows;

/* result_json with the census objects borrowed from `c`, composed afresh when `c` is NULL. `c` must be a sample
   of the frontier as it stands: nothing may have stepped, answered or paged between its composition and this
   call, and a surface document borrows none. Written at the end of `doc`; 0 when `doc` was lost. `c` stays the
   caller's. */
int   result_json_census(JsonBuf *doc, JSContext *ctx, const ResultCensus *c, ResultRows rows);
void  result_census_free(ResultCensus *c);

/* result_json_census composed between steps (solver/engine.h's engine_compose_at_rest): the composition walks the
   frontier, so it cannot sell a flow mid-walk; an attempt the allocator refused is dropped whole, funded at rest and
   composed again, and 0 is an attempt at the floor refused too. A sale changes the frontier `c` describes, so a
   retry composes its own census. `doc` is an empty buffer the caller owns and frees. */
int   result_json_at_rest(JsonBuf *doc, JSContext *ctx, const ResultCensus *c, ResultRows rows);

/* The order's own inputs, composed once — solver/flow.h's WfqCensus rendered as one JSON object (into the
 * caller's buffer), which `result_json_census` embeds as the document's `_wfq` and which a host with a line-oriented output
 * prints verbatim. ONE composer, because the alternative is what it replaced: a struct whose rows are added by
 * hand in flow.h and serialized by a printf in a THIRD file that is also maintained by hand, which is how
 * `svc_min` came to be computed on every census and printed by nobody, and how `families` came to be printed
 * and read by nobody.
 *
 * IT WAS EMITTED ONLY FROM A HOST LOOP THE PRODUCTION ABI NEVER ENTERS, WHICH IS WHY IT MOVED HERE. The
 * scheduler's ordering is the one thing §scheduler makes a claim about at BOTH levels, and the only place it
 * was ever written was `run_scheduler` — the smoke driver's loop over `engine_sched_step`, which `qjs_step`
 * does not call and which no extension has ever run. So every ordering number this project has quoted is a
 * reading of one fixture, and the row that would have shown a rank frozen at a constant was emitted by
 * nothing a person ever runs. The result document is the surface that already crosses the ABI, is already
 * asserted field-for-field by the trusted zone, and is published during a run (main.c's qjs_emit_partial,
 * whole when a reader asks) as well as at its end — so putting the census on it is what
 * makes the ordering observable where it matters, and §Testing's "read the result DOCUMENT rather than the
 * log" is the same sentence one layer up.
 *
 * TWO STATES, AND THE SECOND IS A POSITIVE STATEMENT RATHER THAN A ROW OF ZEROES. A census is a reading of an
 * INSTANT, and the instant `qjs_result` composes at is the one where the frontier has just drained or been
 * parked — so `members` is 0 and there is no order to report. Emitting `valMin: 0, wTop: 0, …` there would
 * fabricate readings of an order that does not exist, which is §@H's own rule ("never invent") performed on
 * the engine's own diagnostics, and a reader taking the last document would then be told "no term orders this
 * frontier" about a run that drained. So an empty frontier emits `{"members":0}` and NOTHING ELSE: the
 * ABSENCE of the term rows IS the statement that there was no order, exactly as §Architecture requires a
 * legitimately-omitted value to be read. The three facts a consumer must keep apart are then distinguishable:
 * no `_wfq` at all is a BROKEN CONTRACT, `{"members":0}` is an EMPTY FRONTIER, and a full object is a
 * READING — where before, all three would have been the same zeroes. */
int result_wfq_json(JsonBuf *b);   /* written at the end of `b`; 0 when `b` was lost */

/* ---- THE THREE CENSUSES THAT RODE NOTHING -----------------------------------------------------------------
 *
 * `result_wfq_json` moved here because the ordering was written only by `run_scheduler`. THESE THREE HAVE THE
 * IDENTICAL DEFECT AND IT IS THE LARGER HALF OF IT: `@COLD`, `@HEAP` and `@SWAP` are also printed only from
 * that loop, which `engine_run` alone enters and which `qjs_step` does not, so between them SIXTY-NINE computed
 * numbers reached a host the extension never runs and NOT ONE of them has ever been readable off a production
 * run. §Testing's rule is the whole of the argument — "measure what the shipped path writes, not what a
 * harness prints" — and its consequence is not that the numbers were wrong: it is that the subsystems they
 * measure have never been measured where they actually do their work. The pager pages under RAM pressure in
 * the EXTENSION; the realm ceiling is reached on REAL pages; a delta chain accumulates over a REAL frontier.
 *
 * So they ride the document, and the document is a time series on the shipped path: `main.c`'s
 * `qjs_emit_partial` composes a fresh whole one each time a reader asks during a long analysis. A census
 * is a READING OF AN INSTANT rather than a total, and the objection that one end-of-run record cannot express
 * a per-step series is FALSE OF THIS DOCUMENT for exactly that reason.
 *
 * ONE COMPOSER, TWO EMISSION SITES, AND THE BYTES ARE THE SAME BYTES. `run_scheduler` still prints its lines —
 * a host whose output IS a stream of lines has to print a census when it is taken or it is not in the output at
 * all — but it prints what these produced. Neither side hand-serializes a struct any more, which is what
 * `result_wfq_json`'s own history says goes wrong: a struct maintained by hand in one file and serialized by a
 * printf in a third is two hand-kept lists that drift in BOTH directions at once.
 *
 * WHY THREE AND NOT ONE. Each answers a different subsystem's question and a reader compares WITHIN one, never
 * across: `_swap` is what a CONTEXT SWITCH costs and what the two COW chains are still holding; `_cold` is what
 * the FRONTIER is made of and what its parked snapshots weigh; `_heap` is what the RUNTIME and the C allocator
 * under it hold. Folding them into one object would put a switch count beside a byte count beside a realm
 * count and invite exactly the comparison none of them supports.
 *
 * AND UNLIKE `_wfq` THERE IS NO EMPTY SHAPE. The WFQ's rows are readings of a FRONTIER, which can legitimately
 * have no members — so its absence of rows is a positive statement. These three read the allocator, the
 * runtime and this instance's own totals, all of which exist at every instant a document is composed at, so
 * every row is always present and a missing one is a broken contract with no second reading. */
int result_cold_json(JsonBuf *b);   /* written at the end of `b`; 0 when `b` was lost */
int result_heap_json(JsonBuf *b, JSContext *ctx);   /* written at the end of `b`; 0 when `b` was lost */
#if APICLIENT_DEV
/* The heap walk the census does not take, for a dev build's last reading: JS_ComputeMemoryUsage's breakdown (the
   owners `allocations` alone cannot name; `unattributed` is malloc_size less the named bytes), asserted to agree
   with the running counts result_heap_json reads. O(heap). Caller frees. */
char *result_heap_walk_json(JSContext *ctx);
#endif
int result_swap_json(JsonBuf *b);   /* written at the end of `b`; 0 when `b` was lost */

/* ---- AND THE ONE FIELD THAT IS NOT A CENSUS, WHICH IS WHY IT IS COMPOSED ELSEWHERE ------------------------
 *
 * `_quantum` (solver/quantum.h's `quantum_json`) rides this document beside the four above and is a DIFFERENT
 * KIND OF FACT, so nothing here composes it and nothing treats it as a fifth census. The four are taken at
 * whatever moment a document was composed at; `_quantum` is a constant property of the HOST and the BUILD: what the cooperative slice and, more importantly, engine.c's `flow_age_running` charge are
 * DENOMINATED in, plus how long a slice is.
 *
 * THIS SENTENCE USED TO SAY "EVERY ROW OF THE FOUR IS A READING OF AN INSTANT", AND THAT WAS FALSE OF MOST
 * OF `_cold`, WHOSE OWN COMPOSER CALLS ITS ROWS LIFETIME COUNTS IN THOSE WORDS. It is retired rather than
 * softened, because a reader who takes it re-derives the arithmetic it licenses: a row that is a reading of
 * an instant may not be differenced, so a header promising that of every row of `_cold` tells a reader NOT to
 * difference `finished`, `forks`, `steps` and `replayHits`, which are the only rows there a reader may
 * difference — the error runs in both directions at once. The nesting on this document separates SUBSYSTEMS
 * and never KINDS: `_cold` mixes a gauge walk of the live frontier with this session's lifetime totals, two
 * high-water maxima and one last-event record, `_heap` is gauges but for two realm rows, `_swap` is two
 * lifetime counts, a high-water mark, a quotient and four gauges, and one top-level `_`-prefixed sibling
 * (`_worldSegmentsHeld`) is a gauge among counters. Each composer states its own grouping AT the composer,
 * where the accessor that decides it is in view, and this header states none — because a kind restated at a
 * second site is a second copy, and the copy that goes stale is the one furthest from the accessor.
 *
 * IT IS ON THIS DOCUMENT BECAUSE IT IS WHAT MAKES THE FOUR ABOVE COMPARABLE. On a host with no CPU clock both
 * are billed in wall time, and the aging charge is a comparison BETWEEN flows — so a descheduling the OS chose
 * lands on whichever flow was running, moves its rank alone, and re-picks. Two runs of ONE artifact over ONE
 * page then take different frontier orders, and every census below that order differs with nothing about the
 * tree differing. A reader handed `_wfq` and no denomination cannot tell that from a change in the engine.
 * quantum.c already said this out loud as a LINE; a line is the output of a host whose output is lines, and
 * the shipped path reads a document — the same "measure what the shipped path writes" that moved the four.
 *
 * SO IT IS NOT DEFAULTED AND NOT OPTIONAL: quantum_json reads nothing but compile-time constants, so there is
 * no instant at which a host cannot answer it and no shape in which it is legitimately absent. */

/* AN UNCAUGHT ERROR FROM ONE OF THE PAGE'S OWN SCRIPTS. A page's throw ending its script is intentional — it is
   the forcing function that names an unbuilt capability — but the name was invisible: the flow simply stopped
   and the document reported the surface it had reached, with nothing to say a script had died. Recording it
   makes the capability the page needed READABLE, which is the difference between "this page yields little" and
   "this page needs Element.matches". Deduped; the document carries them as `pageErrors`.
   A ROW IS A PAIR AND A COUNT, AND THE COUNT IS WHAT MAKES THE REPORT REVOCABLE. Keyed on (message, throw
   site) and deduped, one row stood for any number of occurrences, so there was no operation that could take
   ONE of them back: a retraction keyed the same way would have erased a report belonging to an occurrence
   nobody retracted. The row therefore carries how many occurrences STAND and how many were TAKEN BACK, and a
   retraction decrements the first and increments the second — arithmetic on one row rather than a delete of
   it, which is the whole of why `result_page_error_retract` can exist at all. */
/* `filename` IS §8.1.4.6 "Runtime script errors"'s OWN FIELD — the throw site the extract-error-information
   algorithm derives, asked of core/events/report_exception.h so one component owns the derivation. It is
   REQUIRED and never NULL: "" is the positive answer for a thrown value that carries no backtrace (every
   non-Error a page can throw), which is a DIFFERENT fact from "this reader was not told", and a consumer
   partitioning a run's errors by the script they came from has to be able to see it as one. */
void result_page_error(const char *msg, const char *filename);
/* The same, from the thrown VALUE. It runs NO page code: `toString` on an Error is the page's (and in this
   engine a step builtin the interpreter must dispatch), so this reads the own `name`/`message` slots and uses
   them only when they are already strings. A diagnostic that runs the page's code to describe the page's crash
   is a second crash. */
void result_page_error_value(JSContext *ctx, JSValueConst err);
/* HTML §8.1.4.6 step 7.3's developer console, given errorInfo (the ErrorEvent the report fired, BORROWED). An
   `error` the realm holds is described as result_page_error_value describes it; a null one (step 7.2.3's
   report at a worker's owner, which holds only errorInfo) is described from the message and the throw site. */
void result_page_error_info(JSContext *ctx, JSValueConst error_info);

/* ---- WHOSE THROW IT WAS ------------------------------------------------------------------------------------
 *
 * THE EXCEPTION NOW PENDING IS THIS ENGINE'S OWN EXPLORATION AND NOT THE PAGE'S PROGRAM, DECLARED BY THE SITE
 * THAT RAISED IT. A forced-exec flow throwing on unknown external input is the exploration surface — CLAUDE.md
 * names it in the list of things that are deliberately NOT a `@WHY` — and a browser component that forks N
 * feasible completions over an unknown reaches, on one of them, a spec step whose answer IS a throw. That
 * throw is correct, is a world this engine chose to run, and ends the page's script in that world exactly as a
 * browser would. It is still an uncaught page error and is still recorded as one: it is EVIDENCE.
 *
 * WHAT IT IS NOT IS A PAGE ERROR OF THE KIND `pageErrors` EXISTS FOR, AND THE DIFFERENCE IS CHECKABLE RATHER
 * THAN A MATTER OF TASTE. The paragraph above result_page_error says what makes an uncaught throw worth
 * recording: the script ends, so every endpoint the rest of it would have emitted is simply ABSENT and a probe
 * row over them reads 0. That sentence is FALSE of an exploration completion — the sibling arms of the same
 * fork are flows that carry on past it and emit exactly those endpoints, so nothing is absent and no row goes
 * to 0. One fact, two populations, and before this seam a consumer had exactly one number for both: the engine
 * said which arm it was standing on IN THE MESSAGE'S PROSE and nothing could ASK.
 *
 * IT IS DECLARED AT THE RAISE AND NOWHERE ELSE, because the raise is the only instant at which it is known.
 * The value travels to §8.1.4.6 "Runtime script errors" through the page's own frames, where a consumer sees a
 * TypeError with a backtrace into the page and has no way to tell it from one `null.x` produced. So the site
 * that CHOSE the completion says so, immediately, and this records the (message, throw site) pair result.c
 * already keys a page-error row on — the SAME derivation the report and the retraction use, so a row cannot be
 * marked under one key and read under another.
 *
 * IT TAKES NO MESSAGE AND NO ERROR KIND, which is what keeps it from becoming a second way to throw. The
 * caller has already raised its exception with the ordinary constructor, because the KIND is the SPEC's (Web
 * IDL §3.2.15 Interface types ends "Throw a TypeError."; Streams §4.5 "The ReadableStreamBYOBReader class"
 * says instead "return a promise rejected with a RangeError exception") and never this seam's to pick. This takes the pending exception, records it as the engine's, and re-raises it
 * UNCHANGED — the page sees byte-identically what it saw before, and only the classification is new.
 *
 * NOT A SUPPRESSION AND NOT A TEXT MATCH. The row is still reported, still stands, still retracts. And the
 * declaration is COMPUTED by the producer at the moment it produces the throw, never a list of message text a
 * consumer keeps: a hand-kept list would swallow the regression it exists to surface the first time a real
 * page raised the same string, which is the reason the staged-address partition next door refuses text too.
 *
 * Returns JS_EXCEPTION so a caller can `return result_explored_throw(ctx);`. */
JSValue result_explored_throw(JSContext *ctx);
/* …AND THE QUESTION THAT ANSWERS, asked with the same (message, throw site) pair every other reader of this
   surface is keyed by. 1 = the pair is this engine's exploration: a site declared it at the raise, or every
   occurrence of it ever reported was raised on a path only exploration reaches (engine_path_explored, read by
   result_page_error at the report). 0 = some occurrence stood on another path, which makes the pair
   the page's own; that is the population a regression lands in. The provenance half is a must-rest-on over
   every occurrence, never decremented by a retraction, because claiming forced wrongly hides a real page error.
   A stream host asks this when it prints STANDS and is told of a later reversal by RESULT_PAGE_ERROR_OWNED.
   `pageErrorsExplored` asks it per reported row. A declared pair with no row is in no array: an exploration
   throw the page caught was declared and never reported. */
int result_page_error_explored(const char *msg, const char *filename);
/* Named residual. Not covered: a throw on an arm forked without a contradiction mark. `flow_path_forced` marks
   an arm the concrete example disagrees with, and an example-less fork marks nothing, so solver/absent.c's
   fork over a missed global read (whose truthy arm makes `mod.default` undefined and the page's next
   `.default.x` throw) is still filed as the page's. Next diff builds: a per-flow mark for "this path took an
   arm whose premise no example supports", raised at the example-less forks and folded beside `path_forced`
   here. Absence shows as: a `pageErrors` row that `pageErrorsExplored` does not name and that disappears when
   the same document is re-run with the missed global written concretely. */

/* ---- TAKING ONE BACK ---------------------------------------------------------------------------------------
 *
 * A REPORT THIS ENGINE MADE ABOUT A PAGE THAT TURNED OUT TO HAVE DONE NOTHING WRONG. HTML §8.1.4.7 "Unhandled
 * promise rejections" step 4.1.3 reports a rejection to a developer console at the checkpoint that noticed it,
 * and §8.1.6.4 "HostPromiseRejectionTracker(promise, operation)" step 7.4 is the standard's own admission that
 * the report can turn out to be wrong: a bundle that attaches `.catch` in a LATER task handles a rejection this
 * console already named, and the page fires `rejectionhandled` to say so. Without a retraction that report
 * stands for the life of the run — a fabricated finding about the page under analysis, which is the one thing
 * this surface exists to prevent rather than produce.
 *
 * IT DECREMENTS AN OCCURRENCE, IT DOES NOT DELETE A ROW. See the row's own paragraph above: two promises can
 * reject with the same message from the same script and only one of them be caught, and a delete would take
 * the other's report with it.
 *
 * A RETRACTION THAT FINDS NO STANDING OCCURRENCE IS A NO-OP AND THAT IS A POSITIVE ANSWER, NOT A MISSED ONE.
 * §8.1.4.7's step 4.1 has FOUR substeps and the two that matter here are gated on DIFFERENT things: 4.1.3
 * reports only "if notCanceled is true", while 4.1.4 appends to the outstanding rejected promises weak set if
 * "p.[[PromiseIsHandled]] is false" — cancellation is not mentioned. So a page that calls preventDefault() on
 * `unhandledrejection` is never reported AND is still appended, and §8.1.6.4 step 7.4 will later fire
 * `rejectionhandled` for it. That retraction has nothing to take back, and it must not manufacture a row
 * saying it did. The same sentence covers a page that mutated the reason's `name`/`message` between the two
 * events so the description no longer matches: that is page-controlled input, where an assert is banned.
 *
 * The value form derives the pair from the reason exactly as `result_page_error_value` derives it from the
 * thrown value — the SAME derivation, or the two would key on different strings and no retraction would ever
 * find its report. It runs no page code, for the reason stated above. */
void result_page_error_retract(const char *msg, const char *filename);
void result_page_error_value_retract(JSContext *ctx, JSValueConst reason);

/* THE SAME DESCRIPTION, INTO THE CALLER'S BUFFER, because a thrown value has to be readable somewhere other
   than the findings document. An assert that names a failure and DISCARDS the exception describing it names a
   problem nobody can act on: `flow_step: a page <script> did not COMPILE` was measured on five of eleven real
   production bundles and said nothing whatever about WHICH construct the parser refused, while the SyntaxError
   carrying the construct and its position was freed one line below. Runs no page code, for the reason above. */
void result_error_text(JSContext *ctx, JSValueConst err, char *out, size_t outsz);

/* AND WHO REPORTS ONE AS IT HAPPENS, which is the HOST's question and not this file's — ASKED OF EVERY HOST,
   because the two answers are not distinguishable from the absence of either. A host whose output is a
   DOCUMENT reads `pageErrors` out of it at the end; a host whose output IS a stream of lines has to print it
   when it occurs or it is not in the output at all — the wpt runner used to catch every program's exception
   itself, at the `while (JS_FlowResume)` that ran it, and with the programs on the scheduler there is no such
   place left.
   REGISTERING NONE USED TO BE THE FIRST ANSWER SPELLED AS AN ABSENCE, AND FOR THE HOST IT MATTERED MOST IN IT
   WAS FALSE. A document is only an answer if the document is PUBLISHED, and a host that renders one at the end
   of a run publishes nothing on a run that does not reach the end. The smoke fixture is exactly that host: its
   document is rendered after the scheduler returns, and its frontier drains only once every probe row is 1 —
   so on precisely the runs where a row is 0, `pageErrors` is composed and freed unread. Measured: four smoke
   logs, not one of them carrying an `@RESULT` line, while an uncaught throw ended a <script> more than a
   thousand statements before the @S sinks that script contains. The run reported a hundred zeroes and nothing
   named the throw — which is the defect this whole surface exists to end, performed on itself.
   SO THE CHOICE IS DECLARED AND NEVER DEFAULTED. A NULL hook meaning "document" made the host that had thought
   about it and the host that had not produce the identical call, which is a producer's field a consumer
   defaults; both forms are positive statements now, and result_page_error asserts one of them was made before
   it records anything.
   THE HOOK IS CALLED ONCE PER DISTINCT (message, throw site) PAIR, AND THE PAIR IS THE UNIT ON PURPOSE. The
   set used to be keyed on the message alone, which folds two different scripts raising the same error into
   one — and that is precisely the case a reader most needs kept apart, because a document that STAGES an
   uncaught error and a regression that raises the same message elsewhere are then one line. The document's
   `pageErrors` is still one line per distinct MESSAGE (report_exception.c calls it a developer console and
   that is what a console is); the stream carries the pair, because a stream is one line per occurrence and is
   the half a per-script reader reads.
   AND THE TWO ROUTES RETRACT DIFFERENTLY, WHICH IS THE DESIGN AND NOT AN INCONVENIENCE. The document is
   COMPOSED — `pageErrors` is built from the rows that stand at the instant a document is rendered, so a
   withdrawal is simply a row that no longer contributes, and the fact that it was reported and taken back is
   carried by the sibling `pageErrorsRetracted`. A STREAM HAS ALREADY PRINTED THE LINE. A printed line has no
   withdrawal; the only operation a stream has is to APPEND, so its retraction is a CORRECTION LINE, and the
   two routes then carry the same information in the two forms their outputs have. What is NOT allowed is the
   third shape: a stream that silently cannot retract while the document can is two behaviours behind one
   name, and a host would have no way to know which one it had.
   SO THE EDGE RIDES THE ONE HOOK RATHER THAN A SECOND ONE A HOST COULD DECLINE TO REGISTER. A separate
   retraction hook makes silence the default for every host that never thought about it — the exact defect the
   declared-route paragraph above this one exists to end, re-created one level down. One hook, both edges, and
   an enum rather than a flag so a host's handling of them is exhaustive and a third edge cannot be added
   without every printer being made to answer for it.
   IT IS THE PAIR'S LATCH AND NOT EACH OCCURRENCE. STANDS fires when the pair goes from standing NOWHERE to
   standing somewhere (which for a pair that is never retracted is exactly the once-per-distinct-pair above),
   and RETRACTED fires when its last standing occurrence is taken back. A correction printed while another
   occurrence of the same pair still stands would be false, and a second STANDS after a correction is
   REQUIRED — otherwise the stream's last word on that pair is a withdrawal of a report that has since been
   made again. */
typedef enum {
    RESULT_PAGE_ERROR_STANDS = 0,      /* this (message, throw site) now stands — nothing of it stood before */
    RESULT_PAGE_ERROR_RETRACTED = 1,   /* …and its last standing occurrence has been taken back */
    /* …and the pair, which result_page_error_explored answered as this engine's exploration because every
       occurrence so far stood on a forced path, has now been raised on a path nothing forced: it is the page's
       own from here on. Fired once per pair, whether or not it stands, since a reader's classification is per
       pair and outlives a retraction. */
    RESULT_PAGE_ERROR_OWNED = 2
} ResultPageErrorEdge;
void result_set_page_error_hook(void (*fn)(const char *msg, const char *filename, ResultPageErrorEdge edge));
/* The other half of that declaration: this host PUBLISHES result_json unconditionally and reads `pageErrors`
   out of it — and `pageErrorsRetracted` beside it, which is what tells a page that raised nothing from a page
   that raised errors and handled every one of them, and `pageErrorsExplored`, which is ORTHOGONAL to that pair
   and says whose throw each message was. Three arrays, two questions: a message is in exactly one of the first
   two and may be in the third as well, so a consumer renders it ONCE under the context the third one decides.
   Say it where the host states its other edges, beside WHO answers the network and WHO evaluates a string
   handler — a page error's reader is an edge of exactly that kind. */
void result_page_errors_ride_the_document(void);

/* AND GIVEN BACK — a row of solver/engine.c's release column, not a declaration to core/agent_state.h. The
   whole of this component's agent state is the two page-error tables and the route above them: both tables
   are `strdup`'d rows that nothing freed, and the route is a LATCH whose stale `1` would tell the next agent
   in a process that a host it never asked had already answered where an uncaught page error is read. See the
   release itself for the two aborts that make the browser half's registry the wrong home for it. */
void result_free(void);

#endif
