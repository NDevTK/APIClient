/* THE FLOW'S PENDING REGISTER — what the host still owes ONE flow, held as a JS ARRAY OF PLAIN OBJECTS.
 *
 * WHY IT IS A JS VALUE. CLAUDE.md §State-isolation states the rule in as many words: "PLATFORM DATA A FLOW
 * QUEUES IS A JS VALUE, never malloc'd C … each must PARK to the IDB cold tier and RESUME, and each must fork
 * per-flow." This register was the last malloc'd list on a Flow — a `FlowPending *` grown by realloc, each
 * entry holding four strdup'd strings and a strdup'd array of header name/value pairs beside two real
 * JSValues. Three things followed from that and all three are why this file exists:
 *   - IT WAS INVISIBLE. `heapKiB` is quickjs's allocator; plain `malloc` lands in the @HEAP line's
 *     `unattributed` residual with nothing naming an owner, and the runtime's own leak walk (the gc_obj_list
 *     pass in JS_FreeRuntime, which is what the test262 gate counts leaks with) cannot see a `char *` at all.
 *   - IT COULD NOT PARK. A cold flow must serialize its snapshot and resume byte-identically; a list of raw
 *     pointers crosses neither a session nor a WASM instance. JS strings, numbers and plain objects do.
 *   - THE FORK PAID FOR EVERY BYTE. Inheriting one entry strdup'd its URL, its method, its body and every
 *     header name and value; a JS string is immutable and refcounted, so the same inheritance is now a
 *     reference each. The copy is O(entries), not O(bytes).
 * XMLHttpRequest's two header lists are the worked example this follows: JS Arrays of [name, value] for
 * exactly the same reason, in a component whose synchronous send() parks through engine_host_request.
 *
 * WHY NO DELTA MAY EVER CAPTURE IT. The register is the SCHEDULER's record ABOUT a flow, not state the page
 * can observe, and the host reads EVERY flow's register from outside any flow's delta — engine_provide fills
 * whichever flows parked on a REQUEST, engine_host_requests joins what is outstanding across all of them, and
 * the preempt hook asks whether the running flow is blocked. A COW capture would make an entry's contents depend
 * on which delta happens to be applied: an entry appended after a fork would be TRUNCATED away the moment a
 * sibling switched in, and the reply would be delivered into a slot that no longer exists. So every mutation
 * here runs inside cow_engine_write_begin/end — one place, because every mutation is in this file.
 *
 * WHAT AN ENTRY IS. A null-prototype object carrying EVERY field of PENDING_FIELDS below, always — the fork
 * copies through that one list and asserts the source's own-property count against it, so a field added to the
 * record without a line in the list CRASHES AT THE CLONE instead of arriving in the sibling as `undefined`,
 * which is a real value belonging to the parent's request. The prototype is null because these are the
 * engine's own records: a page's `Object.prototype.url` must not answer a question the scheduler asks. */
#ifndef ENGINE_HOST_SOLVER_PENDING_H
#define ENGINE_HOST_SOLVER_PENDING_H

#include <stddef.h>
#include <stdint.h>

#include "quickjs.h"
#include "solver/paged.h"

/* A list of records, each an owned reference, held in pages (solver/paged.h): the records one reply, refusal or
   body piece writes, which a wake then reads (flow_wake_owed_holding). Sized by the frontier's parks, so never one
   block. pend_recs_push takes ownership of `rec`; pend_recs_free releases every record and the pages. */
typedef struct { Paged p; int n; } PendRecs;
#define PEND_RECS_INIT { PAGED_INIT(JSValue, calloc), 0 }
void pend_recs_push(PendRecs *l, JSValue rec);
static inline JSValueConst pend_recs_at(const PendRecs *l, int i)
{
    DCHECKF(i >= 0 && i < l->n, "record %d was read of a list of %d", i, l->n);
    return *(const JSValue *)paged_at(&l->p, (size_t)i);
}
void pend_recs_free(JSContext *ctx, PendRecs *l);

/* WHAT THIS FLOW OWES ITSELF once the host supplies `url`. A fetch RESOLVES its promise with the reply; an
   injected <script src> has no promise at all — its reply is more of this flow's PROGRAM, queued as another
   script the one BFS runs. The kind is on the entry because it is the entry's business: the register, the
   dedup and the stall accounting are identical either way, and only the delivery differs. */
#define FLOW_PENDING_RESOLVE   0   /* fetch(): call `resolve` with the reply RECORD, which becomes a Response */
#define FLOW_PENDING_SCRIPT    1   /* injected <script src>: queue the reply as this flow's next program */
#define FLOW_PENDING_DOCSCRIPT 2   /* the document's OWN <script src>: the reply fills the row named `scriptRow` */
/* A SYNCHRONOUS REQUEST ONLY THE HOST CAN ANSWER, and the one kind the flow cannot proceed past. A
   cross-document read (`iframe.contentWindow.document.body`) must answer at its own call site, and across
   instances the answer is not available in this turn — so the flow SUSPENDS there exactly as it suspends at an
   await or a loop back-edge, siblings run, and it resumes with the value. The other kinds are ASYNC: a fetch
   hands the page a promise and the flow keeps running. This one blocks, which is why flow_blocked exists and
   why the rendezvous is a REQUEST ID rather than a URL — two flows asking the same question in different
   worlds must get different answers, so answers are never shared the way a fetched body is. */
#define FLOW_PENDING_HOSTREQ   3
/* An import's module fetch (static or dynamic), issued only for a module map entry the map does not hold: call
   `resolve`, the entry's processResponseConsumeBody (core/loader/module_map.h), with the reply RECORD or a
   failure's null. It makes the source text JS_ModuleLoadPending compiles, so the delivery never compiles the
   record itself. Same register, same dedup, same stall accounting as a fetch; only the delivery differs, which
   is what the kind is for. */
#define FLOW_PENDING_MODULE    4
/* A BROWSER ALGORITHM'S OWN SUBRESOURCE FETCH, WHOSE REPLY THAT ALGORITHM CONSUMES RATHER THAN RUNS: call
   its completion steps with the reply RECORD, and queue NO program. HTML §4.2.4.3 "Fetching and processing a
   resource from a link element"'s two built types and HTML §4.8.4.3.5 "Updating the image data" are its
   members, and what unites them is not that they are elements — the three PROGRAM kinds above are elements
   too — it is that a STANDARD states where the bytes go and none of those places is "run them now".
   IT IS THE MODULE KIND'S STORY ONE ALGORITHM OVER, and the reason is the same sentence: one kind answering
   two questions. These deliveries want exactly what a `fetch()` wants — the host's reply record, handed to a
   closure — so they rode FLOW_PENDING_RESOLVE, and that kind's delivery does one thing more than hand the
   record over: it QUEUES A JAVASCRIPT BODY AS A PROGRAM, which is CLAUDE.md §Solver's rule that a fetch whose
   body is JavaScript is always fetched and EXECUTED. That step is right for the surface it names — a reply a
   page holds as DATA, which nothing in the browser will ever compile — and it is wrong for every reply whose
   disposition a standard states. HTML §4.6.8.20 Link type "preload" places its result in the preload cache;
   HTML §4.6.8.12 Link type "modulepreload" "places the result into the appropriate module map for later
   evaluation", which its own example spells out as "already ready (but not evaluated) in the module map";
   HTML §4.8.4.3.5 decodes its result as an image.
   WHAT IT COST, AND IT IS NOT A CONFORMANCE DETAIL: a `modulepreload` is how every Vite/Rolldown/esbuild
   document writes its chunk graph down, so the RESOLVE arm compiled each preloaded ES module as a CLASSIC
   program and the parser answered `unsupported keyword: export` — a page-script compile failure, which is a
   DFAIL. The bytes were never the page's to run at that moment, and the graph reaches the same chunks by its
   own route: the document's `<script type=module>` imports them, and the import takes the module map entry the
   preload's fetch fills, compiling the source text as a module. The image half had nothing loud standing under it at all — CORB is asked
   of SCRIPT-LIKE destinations only, so `image` is not a class it judges, and a
   JavaScript-typed reply to an `<img>` request reached that same compile.
   SAME REGISTER, SAME DEDUP, SAME STALL ACCOUNTING; only the delivery differs, which is what the kind is for.
   AND A FAILURE IS DELIVERED RATHER THAN DIVERTED, which is the one way this kind is not a program kind: a
   null reply and a non-ok status are what HTML §4.6.8.12's step 14.1 fires `error` at the element FOR, and a
   modulepreload's delivery hands both to its module map entry (core/loader/module_map.h), which decides. */
#define FLOW_PENDING_RESOURCE  5
/* A STREAMED RESPONSE BODY'S NEXT PIECE: Fetch §5.6 "Fetch methods" resolves `fetch()` at the response's head
   and the body's bytes arrive afterwards, each enqueued into the Response's stream by a task of the networking
   task source. `source` is the reply's body source (solver/reply_body.h) and `item` the index of the piece this
   park waits for; `resolve` is the stream's delivery closure (core/fetch/fetch.h's fetch_body_delivery). The
   record is answered by the engine from the source and never listed to a host. */
#define FLOW_PENDING_BODY      6
/* The parser's Document's pending parsing-blocking script (HTML §4.12.1.1 "Processing model" step 35's last
   arm): a document's own `<script src>` the parse task waits on. It is never delivered: the parse task that
   parked it takes the reply off this register by its park slot (engine_parser_script_take) and runs HTML
   §13.2.7's "execute the pending parsing-blocking scripts" itself, so the parse resumes where it stopped. */
#define FLOW_PENDING_PARSER_SCRIPT 7

/* WHAT THIS REQUEST IS EVIDENCE OF — CLAUDE.md §A-REQUEST-CARRIES-THE-PROVENANCE's three provenances, recorded
 * on the record at the PUSH because a park is a work item and its provenance is one of the inputs it has to
 * take with it (§scheduler: "anything it reads back off the object it acts on is read at the wrong TIME"). A
 * flow that parks a request and takes a contradicted arm afterwards built that request on the path it had
 * THEN; asking the flow when the join runs would file it under a path it reached later.
 *   OBSERVED — a real load of this document makes exactly this request. It is the conjunction of two facts and
 *              neither alone is it: HTML §4.12.1.1 "Processing model"'s `parser document`, STATED BY THE
 *              PUSHER and carried on `parserIns`, AND a path that has stood on no contradicted arm. A
 *              `document.write` on a forced arm produces a parser-inserted row too, in that flow's own
 *              sequence and in no real load of anything.
 *              THE FLAG USED TO BE READ OFF THE KIND — `FLOW_PENDING_DOCSCRIPT`, "whose address came out of
 *              bytes the trusted zone itself fetched" — and that is the argument this field retired. A kind
 *              is chosen for a QUEUE POSITION and the grade asks about ORIGIN, so the two came apart at both
 *              ends: HTML §4.12.1.1 "Processing model" gives `force async` the initial value true and the
 *              async IDL setter is the one writer that clears it without adding the attribute, so
 *              `s.async = false` puts a NON-parser-inserted element in the in-order list and took this kind —
 *              graded `observed` for an address only the page's own code composed, which §@H forbids — while
 *              a parser-inserted `<script async src>` takes the ASAP set and was graded `derived`.
 *   DERIVED  — the page's own code computed it from real inputs. No session sent it; it is still a fact about
 *              the app, and it is the surface forced execution exists to find.
 *   FORCED   — the path took an arm the concrete example contradicts, so a value in this request exists only
 *              because a gate was forced. A reply to it is evidence about what a server says to a request no
 *              client makes, and §@H forbids it ever being reported as OBSERVED.
 * THE ORDER IS THE JOIN'S, and it is why these are numbered rather than named-only: engine_pending_fetches
 * dedups over (method, mode, url) and has to state the fact that survives every member of the set, which is
 * the MOST OBSERVED of them — the same rule, and the same reasoning, as the initiator's.
 * IT IS `PEND_SHARE`, for `doc`'s reason exactly: an arm forked while the load is in flight is the same
 * request, built on the prefix both arms share and before either of them had taken the branch. A sibling that
 * recomputed it from its OWN path would re-date the request to the fork. */
#define PROV_OBSERVED 0
#define PROV_DERIVED  1
#define PROV_FORCED   2
/* THE COMPOSITION, IN ONE PLACE, FROM THE TWO FACTS AND THEIR TWO OWNERS. The parser-inserted mark is the
   BROWSER's (only the party that inserted the element knows whether a parser did it — core/html/html_script.h
   states the same thing about its own parameter), and the forced mark is the FLOW's (only the solver knows
   what a path stood on); a caller states both halves it owns and this states what they mean together. It is
   not a policy — the engine decides nothing about firing here, it names what the request IS, and the trusted
   zone decides.
   `kind` COMPUTES NOTHING AND IS TAKEN FOR THE ASSERTS, exactly as `pending_pinned_compose` below takes it:
   it is the one coordinate a reader of either abort would otherwise have to reconstruct. It used to be the
   FIRST conjunct's proxy; see PROV_OBSERVED above for what that cost and why a kind cannot answer this. */
int pending_prov_compose(int kind, int path_forced, int parser_inserted);
/* …AND WHETHER THIS PARK'S REPLY BECOMES A PROGRAM, WHICH IS THE ONE QUESTION THE THREE KINDS ABOVE ALREADY
   ANSWER TOGETHER AND WHICH NOTHING COULD ASK. Their own documentation names them as a set — an injected
   `<script src>`, a document's own external script and a dynamic `import()` — and FLOW_PENDING_RESOURCE's
   entry is written AGAINST that set ("the three PROGRAM kinds above are elements too"), so the grouping is
   this register's own fact rather than a classification a consumer invents. It is a function here because a
   consumer that spelled the disjunction itself would be a second copy of a list this file owns, and the
   member it forgot would be the one added next.
   WHAT READS IT: solver/engine.c's park door, to record the address on the @H surface. Every OTHER request in
   this engine is recorded by the component that COMPOSED it — a `fetch()`, an XHR, a form submission, an
   `<img>`, a `<link>` — and a program load has no such component to record at: its three producers hand this
   register an ADDRESS and nothing else, so the door that receives them is the only place that sees all three.
   That is the same argument `pending_park_request` already makes in its own words about Fetch §4.1 "Main
   fetch" step 7, which was four hand-written copies with HTML §4.12.1.1 "Processing model"'s fetch not among
   them.
   EXHAUSTIVE BY CONSTRUCTION, AND THE DEFAULT IS A GUARD RATHER THAN A GAP: the operand is a value THIS
   register enumerates, so a kind that reaches the abort is a kind somebody defined without classifying it —
   never a capability this engine has yet to build. */
int pending_kind_is_program(int kind);
/* …and the fact the same park stamps beside it: may this request's address rest on a value the parking flow
 * determined on an arm no example confirmed (`flow_path_pinned`)? Stamped at the push rather than read off the
 * flow at the join for `pending_prov_compose`'s reason: the join runs later, over a flow that may have pinned a
 * source since, and a request built before that pin cannot carry its bytes. It is independent of the
 * provenance (solver/flow.h's `path_pinned`). `kind` is taken for the assert's message. */
int pending_pinned_compose(int kind, int path_pinned);
/* …and whether the parking flow is driven by this tool (`flow_path_driven`: a drive of uncalled code or a
 * candidate session), which makes the request this tool's act. It is not a provenance word: provenance grades what the values are worth
 * and a drive that forced no arm computes them from real inputs, so the two facts travel side by side and the
 * trusted zone's `actor` row reads only this one. `kind` is taken for the assert's message. */
int pending_driven_compose(int kind, int path_driven);

/* THE RECORD'S FIELDS, IN ONE PLACE, WITH WHAT THE FORK DOES WITH EACH.
 *   SHARE  — the sibling takes a REFERENCE. Right for an immutable value (a JS string, the request body's
 *            bytes, a number) and for the two values both arms genuinely observed: the resolve capability is
 *            shared deliberately (its already_resolved latch and the promise's settlement are per-flow state
 *            the COW delta captures, which is what lets both arms settle one capability), and an answer that
 *            arrived BEFORE the fork was computed in a world both arms were in.
 *   STRUCT — the sibling gets its OWN container, leaves shared. The request's header list is the flow's own
 *            record of what it asked for; two arms that diverge must not accumulate into one list.
 * A field added here is inherited by default. A field added to the record and NOT here is caught by the clone's
 * own-property-count DCHECK — the assert at the origin CLAUDE.md §Architecture names, rather than a comment. */
#define PEND_SHARE  0
#define PEND_STRUCT 1
/* `completion` IS THE ANSWER'S OTHER HALF — ECMA-262 6.2.4 says a completion is a TYPE and a VALUE, and a
   register with a slot for the value and none for the type delivers a peer's THROW as `undefined`. It rides
   the record beside the value it belongs to, is SHARED for the same reason the value is (an answer that
   arrived before a fork was computed in a world both arms were in), and parks with it. Its default is
   JS_UNDEFINED — "no answer yet, so no completion type" — and engine_host_answer writes the two together, so a
   record that has a value and no type crashes at the take rather than reading as a normal completion. */
/* `answerWorld` IS WHICH OF THE PEER'S TIMELINES COMPUTED THE ANSWER IN `value`, and it is written in the same
   bracket for the same reason `completion` is: an answer that does not say which timeline produced it is
   INDISTINGUISHABLE FROM A SECOND COPY OF ANOTHER ONE, and a seam that cannot tell those apart cannot assert
   about either. That is not a hypothetical — with the answers anonymous, the routing zone kept whichever
   arrived last in a one-slot map and dropped the rest, so one page's single expression
   `(typeof w.closed) + ":" + w.closed` was answered `true` at one read and `false` at the next, out of two
   CONTRADICTORY timelines of one peer document, with nothing anywhere able to name the disagreement.
   It is the name of the ANSWERING flow's world in world_serialize's own grammar (solver/world.h), so its head
   is a peer timeline's identity that this agent can compare, park beside and — next — PIN a subsequent
   operation to. JS_NULL is "no answer yet, or an answer the trusted zone computed itself", which is a positive
   statement and not a hole: a zone-computed answer has exactly one producer and no timeline, which is what
   ENGINE_ANSWER_HOST says.
   SHARE, for `value`'s reason exactly: an answer that arrived before a fork was computed in a world both arms
   were in, and the timeline that computed it is the same fact about the same answer. */
/* `extra` IS EVERY OTHER TRUE ANSWER TO THIS ONE QUESTION, and it is a field rather than a second register
   because it belongs to the REQUEST. A peer's document state IS its flows, so a cross-agent operation is
   performed by every live timeline the peer has and each completes with its own answer: `otherW.length` has N
   answers for N peer timelines and all of them are true. The FIRST fills `value`/`completion`/`answerWorld`
   above; the rest land here, as [completion, value, world, marks, at] tuples — pend_list_fork copies a tuple by
   its arity, so it already copies them — until the asking flow forks
   one arm per triple (engine.c's flow_answer_fork, which is the only reader). The world is on the triple and
   not beside it because it is that answer's, and an arm forked over answer k has to be able to say so.
   IT IS `STRUCT` AND THAT IS LOAD-BEARING: an arm DRAINS its own list, so two flows that share a record would
   drain each other's — the first to run would take an answer the other was going to fork over, and that peer
   timeline would then be explored by nobody. Each arm therefore owns its container; the ANSWERS in it are
   leaves and stay shared, because an answer is immutable once it has arrived.
   JS_NULL — not an empty Array — is "no second answer", which is every request that ever crosses this seam
   except the handful a forked peer answers, and it keeps the common case a tag test.
 *
 * `answerFixed` IS WHICH FLOW COLLECTS THEM, and without it the frontier doubles at every answer. An arm forked
 * over the peer's k-th answer holds the SAME request id — it has to, because the id lives in the step state
 * inside the frame it is a clone of — so a LATER answer would land on the arm's entry as well as on the
 * issuer's, and each would fork: three peer timelines would produce four flows, one of them a timeline that
 * answered B and then C at one call site, which no peer was ever in. The arm's answer is FIXED: it is the
 * timeline that took answer k, so a further answer is another peer timeline for the ISSUING flow to fork, never
 * for this one. It is SHARE because it belongs to the record: an arm's own later branch-siblings are fixed too
 * (they are that arm continued), and the issuer's branch-siblings are not (each of them asked and observed the
 * first answer, so each must fork over every other one). */
/* `doc` IS WHICH DOCUMENT OF THIS AGENT THE REPLY IS FOR, and it is on the record because for one kind the
 * reply is a PROGRAM: an injected <script src>'s body becomes a program of the flow that injected it, and a
 * program is compiled in the realm of the DOCUMENT it belongs to (solver/flow.h) — which for a script appended
 * into an iframe's tree is that frame's document and not the session's. It is SHARE because it belongs to the
 * record: an arm forked while the load is in flight is loading the same script into the same document. */
/* `scriptEl` IS THE `script` ELEMENT WHOSE PROGRAM THE REPLY WILL BE, for that same kind and for the same
 * reason one field down: HTML §4.12.1.1 "Processing model"'s "execute the script element" is a switch on EL,
 * and its "classic" arm sets that document's §3.1.7 `currentScript` to it for the whole of the run. A park is
 * where the element would otherwise be lost — the flow leaves html_script_prepare with the node in hand and
 * comes back to a URL and a reply — so the element rides the record to the delivery, which puts it on the row.
 * IT IS THE ELEMENT'S WRAPPER AND NOT A POINTER, which is what makes it storable at all: this record is a JS
 * value, so a raw `lxb_dom_element_t *` in it would be a pointer inside a structure the runtime walks and the
 * cold tier measures. The wrapper is the node's ONE identity object (core/dom/node.h), so naming the node
 * through it costs nothing and keeps the record made of JS values. JS_UNDEFINED for a park no element caused.
 * SHARE, because it belongs to the record for the reason `doc` does: an arm forked while the load is in flight
 * is loading the same script for the same element. */
/* `declined` IS THE TRUSTED ZONE REFUSING TO ASK, WHICH IS AN ANSWER AND IS NOT A REPLY — the one thing this
 * record could not say and the reason a whole class of flow had nowhere to go.
 *
 * A refusal a REAL BROWSER also makes (a blocked scheme, a CORS failure, a CORB-blocked body) is Fetch §5.6
 * "Fetch methods"' network error and arrives here as one: `value` is JS_NULL, `haveValue` is set, and the flow
 * resumes down its failure path having been told the truth. A refusal only THIS TOOL makes — the firing policy
 * declining to spend an act at an unwidened origin, the destructive deny list refusing to send a session-ending
 * GET, a method the chokepoint cannot issue — has no browser behind it, so there is no reply to write and
 * `haveValue` stays clear: the flow stays PARKED, which is what §@S requires of a search not yet solved.
 * IT IS A SEPARATE FIELD FROM THE ANSWER BECAUSE IT IS A DIFFERENT FACT AND THE PAIR IS ASSERTED. `haveValue`
 * says a reply exists; this says the question will not be asked. A record carrying both would be a flow told
 * the server answered AND that nobody asked it, and the two send it in opposite directions.
 * SHARE, for `value`'s reason exactly: the refusal is a fact about the REQUEST — the address, its method, its
 * provenance and this session's per-origin policy — so it is true of every arm parked on it, including arms
 * forked before the refusal arrived. It is written ONCE, by engine_decline, and the host that writes it is the
 * only party that knows the rule that fired (host/zone/src/egress_policy.rs grades its own refusal).
 * ITS REASON IS THE ZONE'S OWN WORDS AND IS THE ONLY ACCOUNT ANYBODY GETS of a request nobody made, which is
 * why it is the field's VALUE rather than a boolean beside a reason kept elsewhere: JS_NULL is "this zone has
 * refused nothing", and a string is the refusal with the sentence that explains it. */
/* `declineTaken` IS WHETHER *THIS REGISTER'S* NAMING OF THAT RECORD HAS ALREADY FORKED ITS ARMS, and
 * without it the decline is a SPIN rather than a fork.
 *
 * A declined request's outcome is unobserved and this engine must explore it: where the domain permits more
 * than one outcome, every one of them runs. One arm goes on WAITING: it holds no reply, invents no status and no
 * bytes, and it fires the day the origin is widened. One takes §5.6's network error and runs the page's
 * `.catch`, where bundles keep their fallback endpoints, retry hosts and degraded-mode configuration. For a
 * `fetch()` one takes a reply no server sent, graded forced (core/fetch/fetch.h's fetch_reply_unknown).
 * flow_decline_fork builds those arms, and having built them once for a register it must never build them
 * again: a second set would be byte-identical timelines of the same flow, duplication and not exploration.
 * IT IS PER REGISTER AND NOT PER RECORD, WHICH IS WHY THE FORK UNSHARES BOTH SIDES. pending_fork SHARES a
 * record between an arm and its parent, so N flows can be parked on ONE record — and each of them is a
 * DIFFERENT timeline that diverged after the park, so each owes its own failure arm. A mark written on the
 * shared record would give the first flow to step its arm and silently deny every other one, which is
 * §scheduler's razor exactly ("drops, starves, skips … ANY flow"). So each side of the fork takes a private
 * copy of the record and marks it, and the shared original loses those two namings.
 * WHAT THE LAST NAMING NO LONGER DECIDES IS MEMBERSHIP OF THE FRONTIER'S OUTSTANDING SET, and the sentence
 * that stood here said it did: it had the record leaving that set on its own once the last register had taken
 * its decline. It leaves at the REFUSAL now (solver/pending.c's pend_index_sync decline arm), which is a whole
 * fork-and-take earlier, because while it stayed the pair went on naming it and the next reply for that
 * address filled a record already carrying a refusal.
 * NOR WAS THAT MEMBERSHIP EVER WHAT STOPPED THE HOST BEING RE-SHOWN THE REQUEST, which the same sentence also
 * claimed. engine_pending_fetches walks the REGISTERS and skips a refused entry by reading `declined` off the
 * record; it does not consult this index at all. The two answer that question independently, and the index's
 * answer was never the one the host saw.
 * SHARE, for `answerFixed`'s reason exactly: an arm forked AFTER the decline was taken is that timeline
 * continued, and its own failure path is explored by the failure arm's own branch-siblings rather than by a
 * second arm of the same decline. */
/* `credentials` IS FETCH §2.2.5 "Requests"' CREDENTIALS MODE, AS THE ONE WIRE SPELLING core/fetch/fetch.h
 * declares — "A request has an associated credentials mode, which is `omit`, `same-origin`, or `include`."
 * It rides the record for `destination`'s reason word for word: a park cannot derive it, only the algorithm
 * that CREATED the request knows it, and the party that DECIDES from it is the trusted zone at the other end
 * of the pending line. The engine states; host/zone/src/egress_policy.rs decides, and there is no `if` about
 * this value anywhere in this engine.
 * IT IS THE §2.2.5 TOKEN AND NOT A BOOLEAN, and that is the whole of why it is worth a field. `same-origin`
 * is a CONDITIONAL answer whose condition — is this address same-origin with the page's principal — is the
 * SOP question SECURITY.md gives to the zone and to nothing else, so an engine that collapsed the three
 * values to "does this carry cookies" would have had to answer it here, in the half that holds no network
 * policy. Three values cross; the boolean is derived where the principal is.
 * ITS DEFAULT IS JS_NULL AND THAT IS A DIFFERENT FACT FROM `FETCH_CREDENTIALS_UNPLACED`, which is the
 * distinction the two ends are asserted on. `pending_park_request` writes this field UNCONDITIONALLY and
 * aborts before it on an unplaced mode, so a record still carrying JS_NULL is one that never took an
 * ADDRESS at all — a park answered by its own caller, or a synchronous host request — and the join skips
 * those on the URL before it ever reads this. A record that reached the join with JS_NULL here would be the
 * park door having stopped writing it, which is a different repair from a producer that stated no mode, and
 * conflating them is how "nobody plumbed this" becomes a credential answered by silence.
 * SHARE, for `destination`'s reason exactly: an arm forked while the load is in flight is the same request,
 * built on the prefix both arms share, and its credentials mode is a fact about that request. */
/* AND THE FOURTH COLUMN IS THE FIELD'S "NOTHING YET", WHICH IS WHY THIS TABLE IS FOUR COLUMNS AND NOT THREE.
 * Three of the four things a field obliges were already derived from this list — the id, the interned name, and
 * what the fork does with it — and the fourth, its value at the push, was a SEPARATE hand-written sequence of
 * `pend_put` calls in pending.c. A list beside a list is a list that goes out of step, and this one did: the
 * `scriptEl` field above was added to this table, to the copy and to the census, and NEVER to the push — so
 * every record ever pushed carried one field fewer than PENDING_FIELDS names, for many commits, and the assert
 * written to catch exactly that (pend_entry_copy's own-property count) said nothing because the only paths that
 * COPY a record are the two forks, and until a peer's second answer could be delivered at all neither of them
 * ran on a record of the affected kinds. A latent hole plus an unreachable check reads exactly like a healthy
 * subsystem.
 * SO THE DEFAULT IS DECLARED HERE, WITH THE FIELD, and pending_push expands this list instead of restating it.
 * The expressions are evaluated in pending_push's scope — `kind` and `path_forced` are its arguments and
 * `pend_ctx()` is the session's context — which is the one place this column is ever expanded with a value;
 * a field whose default is a fact only the CALLER holds becomes a parameter there rather than a second write
 * the push sites are each asked to remember, which is the same "no list beside a list" rule one line up; that coupling is the
 * price of there being no second list, and it is stated rather than left to be discovered. Each default is a
 * POSITIVE statement of "nothing yet" (§Architecture: a consumer never defaults a producer's field, so the
 * producer states the absence), never a hole a reader fills in. */
#define PENDING_FIELDS(X)                    \
    X(RESOLVE,    "resolve",   PEND_SHARE,  JS_UNDEFINED)                              \
    X(VALUE,      "value",     PEND_SHARE,  JS_UNDEFINED)                              \
    /* no answer yet, so no completion type and no answering timeline */               \
    X(COMPLETION, "completion",PEND_SHARE,  JS_UNDEFINED)                              \
    X(ANSWER_WORLD, "answerWorld", PEND_SHARE, JS_NULL)                                \
    /* …and that timeline's marks (engine_arrival_token), written with it */            \
    X(ANSWER_MARKS, "answerMarks", PEND_SHARE, JS_NULL)                                \
    /* …and the answering timeline's point, the clock the edge accepted it at */        \
    X(ANSWER_AT,  "answerAt",  PEND_SHARE,  JS_NULL)                                   \
    /* …and no SECOND answer, which is the common case and stays a tag test */         \
    X(EXTRA,      "extra",     PEND_STRUCT, JS_NULL)                                   \
    /* this flow ISSUED the request, so it is the one that forks an arm per answer */  \
    X(ANSWER_FIXED, "answerFixed", PEND_SHARE, JS_FALSE)                               \
    /* a peer request's later answers: the standby that waits for them (engine.c's     \
       flow_answer_standby), whether this entry has left one, and the peer's word that  \
       no timeline will answer again. What the family took is the flows' commitment     \
       records (flow.h's FLOW_COMMIT_ARM_ANSWER_TAKEN), not a field here */              \
    X(ANSWER_STANDBY, "answerStandby", PEND_SHARE, JS_FALSE)                           \
    X(STANDBY_LEFT, "standbyLeft", PEND_SHARE, JS_FALSE)                               \
    X(ANSWER_EXHAUSTED, "answerExhausted", PEND_SHARE, JS_FALSE)                       \
    X(URL,        "url",       PEND_SHARE,  JS_NULL)                                   \
    X(HAVE_VALUE, "haveValue", PEND_SHARE,  JS_FALSE)                                  \
    X(KIND,       "kind",      PEND_SHARE,  JS_NewInt32(pend_ctx(), kind))             \
    /* WHETHER A PARSER INSERTED THIS PARK'S ELEMENT (HTML §4.12.1.1's `parser document`), STATED BY \
       provenance below, kept as a field of its own because the composition CONFLATES it: a \
       parser-inserted park on a forced path is PROV_FORCED, so the word beside it can no longer \
       say who asked. The join reads this one for its `initiator` (solver/engine.h's \
       PENDING_INITIATOR_*), which used to re-derive the same flag from the KIND. */ \
    X(PARSER_INS, "parserIns", PEND_SHARE, JS_NewBool(pend_ctx(), parser_inserted))    \
    /* what this request is evidence of, composed from the pusher's markup fact and its path */ \
    X(PROV,       "prov",      PEND_SHARE,                                             \
      JS_NewInt32(pend_ctx(), pending_prov_compose(kind, path_forced, parser_inserted))) \
    /* …and whether the ADDRESS may rest on a witness this engine chose, which PROV cannot say */ \
    X(PINNED,     "pinned",    PEND_SHARE,                                             \
      JS_NewBool(pend_ctx(), pending_pinned_compose(kind, path_pinned)))              \
    /* …and whose act it is: set when this tool drives the parking flow (flow_path_driven: an orphan \
       drive or a candidate). Independent of PROV: a drive that forced no arm computes real values. */ \
    X(DRIVEN,     "driven",    PEND_SHARE,                                             \
      JS_NewBool(pend_ctx(), pending_driven_compose(kind, path_driven)))               \
    X(SCRIPT_ROW, "scriptRow", PEND_SHARE,  JS_NewInt64(pend_ctx(), 0))                \
    /* §4.12.1.1's NULL type: a park owing a PROGRAM with no type crashes at the delivery */ \
    X(SCRIPT_TYPE, "scriptType", PEND_SHARE, JS_NewInt32(pend_ctx(), SCRIPT_TYPE_NONE))  \
    X(REQ,        "req",       PEND_SHARE,  JS_NewInt64(pend_ctx(), 0))                \
    /* …AND THE SAME RENDEZVOUS AS THE HOST NAMES IT, WHICH IS A SECOND FACT AND NOT A COPY. One integer was
       answering two questions and the stricter one decided it. `req` above is the name the ASKING MACHINE
       holds: it is the return of engine_host_request, it lives in that machine's step state INSIDE THE FRAME,
       and a fork CLONES that frame — so it cannot be rewritten by anything outside the machine and must
       therefore never move. This one is the name the HOST holds: engine_host_requests emits it, and
       engine_host_answer, _terminate and _decline quote it back. It MUST move at a branch fork, because the
       answer is computed under the ASKING FLOW'S WORLD and the sibling's world is not the parent's from the
       branch onward — two arms that navigated a frame differently must not resolve to one Window.
         THE TWO SITES THAT DISAGREED ABOUT THIS ARE BOTH IN THE TREE AND BOTH WERE RIGHT ABOUT THEIR OWN HALF.
       engine_fork_finalize's re-issue says sharing the id "would deliver one answer into two call sites in two
       contradictory worlds"; engine_host_terminate's answer-fork guard says an arm "carries the issuer's id"
       because "the id lives in the step state inside the frame the arm is a clone of". Neither could be
       satisfied while one field carried both, and the looser requirement lost silently: a branch fork re-minted
       the register and the arm's frame went on naming the parent's id, so the arm's next re-entry asked about a
       rendezvous its own register no longer held. MEASURED: an abort reading `asked 1 … register 0/k2+v 2/k3`,
       sha256-identical on a document WITH a child navigable and one with none.
         AT THE FIRST ASK THE TWO ARE EQUAL, which is why `mint_req` is still called exactly once there and the
       asked/answered inequality is untouched; they diverge only where a fork re-mints this one. */             \
    X(REQ_HOST,   "reqHost",   PEND_SHARE,  JS_NewInt64(pend_ctx(), 0))                \
    /* a host rendezvous its flow is NOT blocked on: the answer is delivered to RESOLVE \
       as a task (pending_mark_async). Every rendezvous is pushed blocking. */          \
    X(ASYNC,      "async",     PEND_SHARE,  JS_FALSE)                                  \
    X(OP,         "op",        PEND_SHARE,  JS_NULL)                                   \
    X(METHOD,     "method",    PEND_SHARE,  JS_NULL)                                   \
    /* no DESTINATION STATED, which the join refuses to list rather than classifying */ \
    X(DESTINATION,"destination",PEND_SHARE, JS_NULL)                                   \
    /* NO CREDENTIALS MODE STATED — which `pending_park_request` refuses to reach, so a record  \
       carrying this default is one no park with an ADDRESS ever touched (see the paragraph above) */ \
    X(CREDENTIALS,"credentials",PEND_SHARE, JS_NULL)                                   \
    /* Fetch §2.2.5's keepalive, written by `pending_park_request` with the credentials mode */      \
    X(KEEPALIVE,  "keepalive", PEND_SHARE,  JS_FALSE)                                  \
    /* NO MODE STATED (Fetch §2.2.5's request mode), written by `pending_park_request` BEFORE the   \
       address, because the mode is the third half of the identity the outstanding set is keyed on */ \
    X(MODE,       "mode",      PEND_SHARE,  JS_NULL)                                   \
    /* NO REFERRER POLICY OR REFERRER STATED (Fetch §2.2.5), written by `pending_park_request` before the  \
       address for the mode's reason: both are part of the identity the outstanding set is keyed on */     \
    X(REFERRER_POLICY,"referrerPolicy",PEND_SHARE, JS_NULL)                            \
    X(REFERRER,   "referrer",  PEND_SHARE,  JS_NULL)                                   \
    /* NO ADDRESS CLASS STATED (core/fetch/fetch.h's FETCH_ADDRESS_UNPLACED): `pending_park_request` writes \
       it with the address, and the join lists only CONCRETE and EXAMPLE */                        \
    X(ADDRESS,    "address",   PEND_SHARE,  JS_NewInt32(pend_ctx(), 0))                \
    /* …and for an UNKNOWN address, the unknown it stands for, the request's current URL parsed from it (an    \
       unknown URL record, core/fetch/fetch.h's fetch_request_current_url_unknown) and Fetch §4.1 Main fetch  \
       step 12's same-origin test over that URL (fetch_main_same_origin_unknown), which flow_decline_fork    \
       asks. Undefined for every address that is bytes. */                                  \
    X(ADDRESS_VALUE, "addressValue", PEND_SHARE, JS_UNDEFINED)                         \
    X(ADDRESS_URL, "addressUrl", PEND_SHARE, JS_UNDEFINED)                             \
    X(SAME_ORIGIN, "sameOrigin", PEND_SHARE, JS_UNDEFINED)                             \
    X(HEADERS,    "headers",   PEND_STRUCT, JS_NULL)                                   \
    X(BODY,       "body",      PEND_SHARE,  JS_NULL)                                   \
    /* what the body's bytes are (core/fetch/fetch.h's FetchBodyClass); 0 is a null body */        \
    X(BODY_CLASS, "bodyClass", PEND_SHARE,  JS_NewInt32(pend_ctx(), 0))                \
    /* the request's occurrence among its flow's outstanding requests of one identity          \
       (pending_index.h's PendRequestKey), written by `pending_park_request` before the        \
       address; -1 is none stated */                                                           \
    X(OCCURRENCE, "occurrence", PEND_SHARE, JS_NewInt32(pend_ctx(), -1))               \
    /* what the method's bytes are (core/fetch/fetch.h's FetchMethodClass); 0 is bytes a producer computed */ \
    X(METHOD_CLASS, "methodClass", PEND_SHARE, JS_NewInt32(pend_ctx(), 0))             \
    /* the asking document, which every park writes before it is listed; 0 names none */             \
    X(DOC,        "doc",       PEND_SHARE,  JS_NewInt32(pend_ctx(), 0))                \
    X(SCRIPT_EL,  "scriptEl",  PEND_SHARE,  JS_UNDEFINED)                              \
    /* the zone has refused nothing about this request — see the two fields below */   \
    X(DECLINED,   "declined",  PEND_SHARE,  JS_NULL)                                   \
    X(DECLINE_TAKEN, "declineTaken", PEND_SHARE, JS_FALSE)                             \
    /* a reply that came back with a status that is not ok has had its success arm forked (engine.c) */    \
    X(SUCCESS_TAKEN, "successTaken", PEND_SHARE, JS_FALSE)                             \
    /* WHEN THIS REPLY WAS ASKED FOR, ON THE CLOCK THE PROGRAM SEQUENCE AND THE JOB QUEUE ARE BOTH NAMED BY —
       solver/flow.h's `g_work_seq`, which this register is the THIRD carrier to join. flow_task_precedes'
       own banner states the argument for two carriers and states it for this one without naming it: "a fixed
       arm order starves whenever the arm above it is fed by a set the page extends, which is both of these".
       A reply register is a third such set — every fetch, module load, resource load and host request a page
       makes pushes one — and the ladder's delivery arm stood above the whole arrival chain, so a flow whose
       register is never empty ran no task and started no program of its own however old either was. On a real
       application page the register is never empty, which is what made that exclusion permanent on exactly the
       population this tool exists for.
       IT IS MINTED BY THE CALLER AND IS A PARAMETER FOR THE REASON THIS HEADER ALREADY GIVES ONE: the clock
       belongs to solver/flow.c, this file may not reach it, and "a field whose default is a fact only the
       CALLER holds becomes a parameter there rather than a second write the push sites are each asked to
       remember". A SECOND clock here would be two right answers to one question, which is what the stamp
       exists to prevent: what it orders is this flow's `pending` against this flow's `dyn` and `jobs`.
       ZERO IS A NAME NO WORK ITEM ANSWERS TO — flow.c's counter starts at 1 for exactly that, so an entry
       built by a path that does not stamp it cannot silently outrank every row and every callback of its
       flow. pending_push DCHECKs it rather than defaulting it (§Architecture: a consumer never defaults a
       producer's field). */ \
    X(WORK_SEQ,   "workSeq",   PEND_SHARE,  JS_NewInt64(pend_ctx(), (int64_t)work_seq))       \
    /* the entry's ordinal among the entries its flow's path has pushed, from 1 (solver/flow.h's        \
       flow_entry_next): the name of its answer's arrival, which the event loop's deadline race asks */ \
    X(ENTRY,      "entry",     PEND_SHARE,  JS_NewInt64(pend_ctx(), (int64_t)entry))          \
    /* FLOW_PENDING_BODY's body source and the index of the piece it waits for */      \
    X(SOURCE,     "source",    PEND_SHARE,  JS_NULL)                                   \
    X(ITEM,       "item",      PEND_SHARE,  JS_NewInt32(pend_ctx(), 0))                \
    /* an address park's ordinal on its flow's path, from 1, and the reply record that answered it  \
       (solver/reply_record.h); 0 names neither */                                     \
    X(SLOT,       "slot",      PEND_SHARE,  JS_NewInt64(pend_ctx(), 0))                \
    X(REPLY_ID,   "replyId",   PEND_SHARE,  JS_NewInt64(pend_ctx(), 0))                \
    /* the page write a program park was made at (solver/solve.h's SolveWriteSite: its frame count and its   \
       64-bit path hash as two 32-bit halves, since a field's Number holds an integer exactly only to 2^53), \
       where its program's text is announced; 0 frames for a park no page frame made                       */ \
    X(WRITE_FRAMES, "writeFrames", PEND_SHARE, JS_NewInt32(pend_ctx(), 0))             \
    X(WRITE_PATH_HI, "writePathHi", PEND_SHARE, JS_NewInt64(pend_ctx(), 0))            \
    X(WRITE_PATH_LO, "writePathLo", PEND_SHARE, JS_NewInt64(pend_ctx(), 0))            \
    /* a network answer's due point on its flow's reply clock (engine.h's engine_reply_due); 0 once it has \
       landed on the path, or for an answer made inside the park                         */ \
    X(DUE,        "due",       PEND_SHARE,  JS_NewInt64(pend_ctx(), 0))                \
    /* the event loop's moment at the ask of an answer given a due point (engine_reply_owe), which its \
       arrival cannot precede; JS_UNDEFINED for every other entry                        */ \
    X(ASKED_AT,   "askedAt",   PEND_SHARE,  JS_UNDEFINED)                              \
    /* the example this path first gave the arrival of this entry's answer (pending_arrival_example); \
       JS_UNDEFINED until a deadline race asks about it                                   */ \
    X(ARRIVAL_EXAMPLE, "arrivalExample", PEND_SHARE, JS_UNDEFINED)

enum {
#define PEND_ENUM(id, name, copy, dflt) PEND_##id,
    PENDING_FIELDS(PEND_ENUM)
#undef PEND_ENUM
    PEND_FIELD_COUNT
};

/* The session's context, for the reads and writes that have no call-site one — the preempt hook asks whether
   the running flow is blocked and has only the flow. The twins are cow_set_ctx and dom_cow_set_ctx, and this is
   named beside them for the same reason: a host that did not call it crashes at the first register touch. */
void pending_set_ctx(JSContext *ctx);
/* …and the context itself, for a caller that holds a register and no ctx of its own. It is NOT the scheduler
   session's: the WPT runner drives flows without ever opening a session, so a reader that reached for
   engine.c's `g_sess_ctx` there got NULL and freed a value through it — a SIGSEGV in 302 of 347 xhr runs, from
   the one line in this conversion that asked a second place for a fact this file already holds. */
JSContext *pending_ctx(void);
/* Release the atoms this file interned and forget that context — the frontier's teardown. The corpus hosts
   take a runtime down and bring another up per file, and an atom from the previous one is a handle into a
   freed table, so this is not tidiness: it is the same rule flow_registry_free keeps for the decision chain. */
void pending_free_ctx(JSContext *ctx);

/* HOW MANY ENTRIES. 0 for a register that has never held one, which is JS_UNDEFINED and answers with a tag
   test, since most flows never park on anything.
   IT IS A LENGTH AND SAYS NOTHING ABOUT WHAT STATE THE ENTRIES ARE IN, so every question the scheduler asks
   about a register is a WALK on top of it — and the register does not turn over: an entry stays until ITS flow
   delivers, and an @S candidate re-fire re-issues the document's fetches, so the length climbs for as long as
   the session runs. THE PER-OPCODE HOOK IS THEREFORE NOT AMONG ITS CALLERS. Its question is `pending_blocked`
   below, which is answered off a count the register carries rather than off this. */
int  pending_count(JSValueConst reg);

/* How many entries of one kind. The pager counts a sold flow's synchronous requests with it (engine.c's
   g_paged_reqs): an answered HOSTREQ entry still awaits answers from other peer timelines, so answered entries
   are counted too. */
int  pending_count_kind(JSValueConst reg, int kind);

/* Entry `i`, owned by the caller. */
JSValue pending_entry(JSValueConst reg, int i);

/* A field of an entry: the value (owned), or its integer coercion for the four numeric/boolean ones. */
JSValue pending_get(JSValueConst e, int field);
int64_t pending_get_int(JSValueConst e, int field);

/* IS THIS REGISTER HOLDING AN UNANSWERED SYNCHRONOUS REQUEST — read in O(1) off a count the register itself
 * carries, because this is asked at every suspend point the interpreter offers and the register it used to
 * scan does not shrink.
 *
 * WHAT THE SCAN COST. It walked EVERY entry and paid an entry get plus two own-property gets on each, and what
 * it walked is the flow's whole history of parks: see `pending_count` above for why that length only rises.
 * Measured on a live document, `pend` per live flow reached ~165 and was still climbing, so the per-opcode hook
 * was paying a 165-entry walk to answer a question whose answer is almost always "no" — and rising. That is the
 * shape solver/pending_index.h records one level up, where two host doors walking these same registers were two
 * thirds of the process's CPU; this is the same defect on the flow side and on a hotter path.
 *
 * WHY THIS ONE QUESTION MAY BE COUNTED WHEN THE FOUR BELOW MAY NOT, WHICH IS THE WHOLE OF THE DERIVATION AND
 * IS NOT A PROPERTY OF THIS QUESTION BEING SIMPLER. A count is a second representation of what the entries
 * already say, so it is sound only where EVERY transition that changes it can reach the register it belongs
 * to. For the reply kinds it cannot: `pending_fork` SHARES a record, so the one `haveValue` write that settles
 * a request settles it in every register that forked while it was in flight, and there is no way back from the
 * record to those registers — pending_index counts NAMERS and never names them. For the SYNCHRONOUS kind there
 * is nothing to reach: an unanswered synchronous request is the ONE record a fork does not share
 * (engine_sibling_assemble unshares it and mints a fresh rendezvous id, because its answer is computed under
 * the ASKING flow's world), so exactly one register can name it — the same sentence engine_host_answer's walk
 * already stops on its first hit for. Every transition of this count therefore has exactly one register, and
 * the one transition that happens outside this file is HANDED it (`pending_answer_rendezvous` below).
 *
 * THE COUNT IS THE FACT AND THIS IS A PREDICATE OVER IT. A caller that comes to want HOW MANY reads the same
 * number through a second predicate over the one fact, never a second bit that can disagree with this one
 * (CLAUDE.md §A-PREDICATE-THAT-ANSWERS-TWO-QUESTIONS). There is one caller today (flow_blocked) and therefore
 * one predicate; the number is not exported until something asks for it. */
int  pending_blocked(JSValueConst reg);

/* The registers holding a rendezvous the host still owes, blocking or async: a set over the blocking count and its
   async sibling, counted for the reason above (an unanswered rendezvous of either class is unshared at a fork, so
   one register names it), kept where those counts move. engine_host_requests visits these and no other register.
   Members are borrowed and in no particular order; the set does not change while a caller reads it without
   writing a register. */
int          pending_owed_register_count(void);
JSValueConst pending_owed_register(int i);

/* IS ANY ENTRY DELIVERABLE — and DELIVERABLE ASKS THE KIND, exactly as pending_blocked one line above does.
   The two predicates read the same register and only one of them was asking what an entry IS, and that
   asymmetry is the defect rather than an omission: a SYNCHRONOUS request's answer is TAKEN by the machine that
   asked (engine_host_take), never delivered, so an answered HOSTREQ is not a reply anybody can deliver. Read
   without the kind it made the register "ready", flow_step called the reply delivery, and it swap-removed
   the answer and pushed it through a `resolve` capability the record does not have — the asking flow then
   parked at the call site that asked, forever, with its answer converted into somebody's fetch reply.
   AND THE PAYMENT THAT WAITED ON IT IS ON: run_scheduler pays the provider UNCONDITIONALLY after every
   engine_sched_step, which is the schedule §scheduler requires. The extension's bridge pays on it too, and
   that is READ AT THAT FILE rather than taken from engine.c's sentence about it: at its step-code arm
   ENGINE_STEP_YIELD and ENGINE_STEP_STALLED take ONE arm together and pay the whole owed list, "the payment
   does not differ, and the two codes differ in what they say about RANK".
   THIS SAID THAT BRIDGE HAD "ALWAYS" SPOKEN IT, and that absolute is retired here rather than quietly cut
   because its own file refutes it TWICE — servicing only the REQUESTS once left the fetch half of the same
   owed list unpaid, and before that the whole qjs_pending->safeFetch->qjs_provide path was unreachable behind
   a NEED_FETCH code no engine_sched_step has ever returned. What the two hosts share is the schedule TODAY,
   which is what makes this driver a fair oracle for the product; neither has always had it, and an absolute
   about another zone is the one clause a reader of this one cannot check.
   RETIRED, and stated rather than deleted because a reader who re-derives it will re-introduce it:
   this paragraph used to end "THAT IS WHY THE SMOKE HOST PAYS ONLY AT A STALL … which run_scheduler had to
   leave switched off because of this line", and that was an argument for a stall-only seam resting on the
   defect the sentences above have just described as FIXED. The reasoning was sound and its conclusion is
   spent: the shape is unreachable at a stall because the asking machine consumes its answer on the very next
   step, so a stall-only host could not meet it — and a per-slice host CAN, which is why the predicate had to
   ask the kind BEFORE the seam could move, not why the seam had to stay put. Both halves landed; solver/
   engine.h's `engine_set_provider` and solver/engine.c's payment say so from the other side, and
   host/test_forced.c pays on that schedule too.
   WHAT WOULD SHOW THIS GOING BACKWARDS, since a retired argument is worth no more than the observation that
   retires it: an answered HOSTREQ reaching flow_deliver_one_reply. Its answer is TAKEN at the call site that
   asked, so a delivery that swap-removes it leaves the asking flow parked for ever — the state the paragraph
   above is about. Nothing here may be read as licence to drop the kind test.
   WHAT IS NOT COVERED: this predicate and three others in this header — `pending_count_kind`,
   `pending_deliverable_count` and `pending_outstanding` — still WALK, over the same
   register that only grows. This one is the hottest of the four: flow_step asks it at
   the top of its arm chain on EVERY step, and again on the external-script row (once as that arm's own assert
   under -DAPICLIENT_DEV=1, once as the scheme-answered re-read). They are correct; they are not cheap, and the
   paragraph at `pending_blocked` says exactly why the cure that reached that one does not reach these.
   WHAT THE NEXT DIFF BUILDS — AND THE CLAUSE THAT STOOD HERE WAS RIGHT ABOUT ITS TWO FACTS AND WRONG ABOUT
   THE MECHANISM, WHICH IS RECORDED RATHER THAN REPLACED BECAUSE A NEXT-DIFF CLAUSE IS READ ONCE, BY SOMEBODY
   WHO HAS ALREADY DECIDED TO DO THE WORK. It said: build the record-to-registers inversion inside
   solver/pending_index.c, whose "member struct holds `namers` as an int and `pending_index_ref`/`_unref` take
   only the record, so a settled record cannot reach the registers that name it; holding the NAMING (register,
   member) rather than counting it lets the `haveValue` write decrement each naming register's own deliverable
   count, at O(namers) once per answer instead of O(entries) per consultation".
   BOTH FACTS CHECK OUT — the member does hold `int namers`, and both doors do take only the record. The
   DIRECTION is inverted (an answer makes an entry deliverable, so the naming registers count UP; it is the
   DELIVERY that counts down, and that one already has its register in hand). And the mechanism has a hole
   that loses a flow, which is worse than the cost it was written to remove.
   WHY IT DOES NOT REACH: `pend_index_sync` returns at its first line for a record the index does not TRACK,
   and the trusted zone's REFUSAL path answers exactly such a record. `pending_unshare` copies a declined
   record and deliberately does not track the copy — its own assert admits only the two kinds that are outside
   the set, "one was never tracked, the other stopped being tracked at its refusal" — and the decline arm then
   writes `PEND_HAVE_VALUE` on that copy to answer it with a Fetch §2.2.6 "Responses" NETWORK ERROR, which
   flow_deliver_one_reply DOES deliver. (That number is checked, and is not the one the decline arm itself
   cites: §5.6 is "Fetch methods" and defines no such thing, while §2.2.6 is where "A network error is a
   response whose type is 'error'" is stated. The bare §5.6 one file over is reported, not edited here.)
   That entry is `pend_deliverable` by the predicate above and would be
   invisible to a count maintained through the index: `pending_ready` would answer NO for a register holding a
   real answer, and its flow would park for ever with the answer in hand — §scheduler's razor, reached by the
   optimisation.
   THE ROOT IS THAT MEMBERSHIP AND NAMING ARE TWO LIFETIMES AND `namers` IS ASKED ONLY ONE QUESTION. It is
   read at `> 0` and `== 0` and nowhere else — "has every register dropped this" — so it is a MEMBERSHIP fact,
   and both doors already no-op silently (`if (!m) return;`) the moment membership ends. A record leaves
   membership at its answer or its refusal and goes on being NAMED by registers until they drop it, so a
   naming list hung on the member is empty at exactly the moment an answer needs it. It has to outlive
   membership the way `PendIndexNode` already outlives its members. That is
   §A-PREDICATE-THAT-ANSWERS-TWO-QUESTIONS with the two questions separated by TIME rather than by meaning.
   AND IT DOES NOT LAND IN THIS FILE'S FOUR. Every membership call site is in solver/pending.c and every one
   has its register in hand, so the signatures are ours; the write that must reach the registers is not. Of
   the five `PEND_HAVE_VALUE` writers, four are on tracked records and the refusal's is not, so that one has
   to go through a door that is HANDED the register — which is what `pending_answer_rendezvous` already is, for the
   one other kind whose count no index can reach. In landing order, and it is ONE landing because a count that
   misses a transition is worse than a walk:
     (1) the register-carrying answer door, plus the widening of `pending_set`'s existing refusal so
         `PEND_HAVE_VALUE` through the generic door CRASHES for any record the index does not track, plus the
         refusal path's call site — solver/pending.{c,h} AND solver/engine.c together. The crash is what
         names any sixth writer this enumeration missed, and it is the consumer of (1).
     (2) the naming list, moved off the member onto something that outlives membership, and the per-register
         count maintained at push, remove, release, fork and answer — solver/pending_index.{c,h} and
         solver/pending.c. Its consumer exists today and is the reason any of this is worth doing:
         `pending_ready`, asked by flow_step at the top of its arm chain on EVERY step.
   The count itself is already modelled here and needs no invention: `pend_rv_owed` is a JS own-slot on the
   register, written under cow_engine_write_begin/end, copied at the fork, and audited against
   `pend_rv_owed_walk` by a DCHECK at the release and at the fork. A deliverable count is that pattern with
   a different predicate, and that audit is the one thing that keeps an incrementally-maintained number honest.
   HOW ITS ABSENCE SHOWS: the census already prints both halves. `pend` per live flow rises without bound while
   `pendReady` — the deliverable population, which is what these predicates are actually looking for — stays
   small, so the cost of a step tracks a number that has nothing to do with the work the step does. It shows as
   steps-per-slice falling as `pend` climbs on a document whose `pendReady` is flat. */
int  pending_ready(JSValueConst reg);

/* HOW MANY OF THEM — the SAME predicate counted rather than short-circuited, and the one number the census had
 * no way to state.
 *
 * WHY THE LEVEL BESIDE IT COULD NOT ANSWER THIS. `pending_count` is the array's length whatever state its
 * entries are in, so the census's `pend` sums FOUR populations that take opposite work into one figure: entries
 * the host is still owed, entries it has ANSWERED and this flow has not yet delivered, answered SYNCHRONOUS
 * rendezvous the parked machine will take at its own call site, and parks the trusted zone has DECLINED. A
 * frontier drowning in undelivered replies and one waiting on a host that never paid read the same there, which
 * is CLAUDE.md's rule about an answer that collapses two states reporting neither.
 *
 * AND IT IS THE UNIT `deliver-one-reply` CONSUMES, WHICH IS THE HALF THE REPLY DOOR'S RATE STRUCTURALLY CANNOT
 * BE. `pending_index_asked_total`/`_answered_total` count RECORDS — a record is keyed at most once and untracked
 * when it is answered — while ONE record is named by every register that forked while it was in flight
 * (pending_fork shares the record and copies the naming), and a delivery consumes ONE NAMING. So the two are not
 * a ratio: `replyAnswered` is bounded by the number of distinct requests and the delivery debt is bounded by
 * nothing of the sort, and dividing one by the other produces a percentage of nothing. It was so divided — 998
 * deliveries against 24636 answered records read as "4% consumed" — which is the defaulted-field defect
 * performed on a report: a plausible datum where no measurement existed. This is the denominator that does
 * exist, in the arm's own unit, summed over the live frontier by cold_census as `pend_ready`. */
int  pending_deliverable_count(JSValueConst reg);

/* IS THIS FLOW STILL WAITING ON ANYTHING — and the one `pending_count(reg) > 0` cannot answer. A register
   holding one ANSWERED entry has a non-zero count while nothing is outstanding at all, so a flow stuck on such
   an entry passes a count test and is marked "waiting on the host" forever: the mark is cleared only by a host
   event, and no host event is coming. Counting outstanding entries is what makes that state a crash at the mark
   instead of a flow that silently leaves the pick and never comes back.
   THIS HEADLINE READ "IS THE HOST STILL OWED ANYTHING ON THIS REGISTER — the exact question
   `flow_set_host_owed`'s mark is a claim about", AND THAT IS THE OTHER QUESTION. `pending_entry_host_owed` below this
   file, in pending.c, says so in its own words — "'is this flow still waiting' is `pend_owed`, and 'can the
   host still be asked' is this" — so this header held both answers to one question and the two readers that
   most needed the second one took this line at its word. A refused entry is the input that tells them apart:
   it is OUTSTANDING (the flow is parked at the line that asked, and a predicate answering otherwise would let
   it read as FINISHED and tear its timeline down) and the host is owed NOTHING for it (no reply is coming and
   the joins deliberately do not list it). Ask this one for "is this flow still waiting"; ask
   `pending_host_outstanding` for "can the host still be asked".
   RETIREMENT: this note goes when no caller of either predicate can re-derive the wrong one — which is when
   the marks and the bills below are keyed on something a register cannot answer two ways. */
int  pending_outstanding(JSValueConst reg);

/* CAN THE HOST STILL BE ASKED ANYTHING ON THIS REGISTER — the question `flow_set_host_owed`'s mark and
   `engine_host_owes`' bill are each a claim about, and the one the predicate above is ONE BIT looser than.
   The difference is a DECLINED entry and nothing else: the trusted zone has answered "no", so no reply is
   coming, `engine_pending_fetches` and `engine_host_requests` both skip it precisely so it is not re-asked and
   re-refused, and a mark or a bill resting on it is resting on an event that can never happen.
   BOTH READERS ASKED THE LOOSER ONE AND BOTH SAID IN THEIR OWN COMMENTS THAT THEY MEANT THIS ONE. The mark's
   assert justified itself by "an entry on this flow's register with no value — which is in
   engine_pending_fetches or engine_host_requests by construction", which those joins are not; and
   `engine_host_owes` justified itself by "`pending_outstanding` is already the exact predicate ('is the host
   still owed anything on this register')", which the line above is not. The state they both miss is one flow:
   the WAITING arm of a decline, which leaves the pick for good while `live`, `blocked` and `owed` all go on
   reporting it as a document that is merely waiting. */
int  pending_host_outstanding(JSValueConst reg);

/* IS THIS FLOW PARKED ON SOMETHING THE TRUSTED ZONE HAS REFUSED — the THIRD answer, and the one whose absence
   made the two above read as a difference rather than as a partition. Per entry `owed` splits exactly two
   ways (`pending_entry_host_owed` is `pend_owed && !declined`), so this is the other half at register arity, and the
   identity `outstanding == host_outstanding || declined_outstanding` is asserted where all three are in one
   hand.
   IT EXISTS BECAUSE A MARK AND A BILL ARE DIFFERENT CLAIMS AND ONLY ONE OF THEM IS ABOUT THE HOST.
   `flow_set_host_owed` takes a flow OUT OF THE PICK, which is right for a refused flow — it can make no
   progress and a step of it converts nothing into work. What is NOT right is reading that mark as a debt: the
   joins skip a refused entry precisely so it is not re-asked, so `engine_host_owes` answers 0 and the bill is
   empty. The two asserts that guard the mark enumerate the reasons a mark may rest on something and were
   short by exactly this one, so the state they abort on is the state the design requires — §@S's
   search-not-yet-solved, waiting on a per-origin widening that happens in a LATER SESSION.
   ASK THIS ONE RATHER THAN COMPOSING IT. `pending_outstanding(reg) && !pending_host_outstanding(reg)` is the
   same answer for a register whose every owed entry is refused and a DIFFERENT one for a mixed register, and
   composing a question out of two others is how both register-arity readers of the host question came to ask
   the flow question instead.
   RETIREMENT: this note goes with the partition assert in pending.c — when the three walks cannot disagree,
   there is nothing here for a caller to get wrong. */
int  pending_declined_outstanding(JSValueConst reg);

/* Can anything still arrive on this register in its flow's own timeline: an entry the host can still be asked
   about (pending_entry_host_owed), a refusal whose arms this register has not forked, landed or not
   (pending_entry_decline_fork_owed), or an answered reply the timeline has not taken (a replay holds one until
   its recorded point, and the delivery arm's own race stands before one). The event loop's clock asks it (core/timing/event_loop.h's
   event_loop_may_advance). It answers 0 for the waiting arm's own copy of a refusal, which stays outstanding
   to its flow (pending_outstanding) while no reply is coming and no arm is left to build. One walk asks both
   entry predicates, so a register holding a refusal beside a request in flight answers 1. */
int  pending_arrival_outstanding(JSValueConst reg);

/* HAS THE TRUSTED ZONE REFUSED THIS ENTRY — the `declined` field read through its own vocabulary, so no caller
   ever spells the JS_NULL-versus-string test for itself, and so the field's two legal shapes are asserted in
   ONE place rather than at each reader.
   `pending_outstanding` stays TRUE for a refused entry and must: the flow is parked at the line that asked, so
   a predicate answering "not outstanding" would let it read as FINISHED and tear its timeline down. What
   changes is only what the HOST can still be asked, which is `pending_host_outstanding` above at register
   arity and this at entry arity.
   THIS PARAGRAPH SAID "IT IS ASKED OF AN ENTRY AND NOT OF A REGISTER, which is a statement about who needs it"
   AND THEN ENUMERATED THE READERS — the join, the reply debt, the fork. The enumeration was short by two, and
   both of the missing ones stand at a REGISTER: the host-owed MARK and the frontier-wide BILL. Neither could
   spell the host question at that arity, so both re-derived it from `pending_outstanding` and got the flow
   question, and a flow parked on a refusal was reported to the host as a debt for the rest of the session.
   The rule that replaces the list is the property rather than the population: the host question has a spelling
   at BOTH arities, and a caller that needs it at one of them never composes it out of the other.
   RETIREMENT: this note goes when `pend_owed` and `pending_entry_host_owed` can no longer both be reached from one
   exported predicate — that is, when no register-level caller can ask the wrong one at all. */
int  pending_entry_declined(JSValueConst e);

/* Has this register still to fork the arms of this entry's refusal: `declined` without `declineTaken`, landed at
   the entry's due point (pending_land_due), so where the fork falls on the path does not depend on when the zone
   refused. flow_decline_fork's failure and success arms each take an arrival, so until the fork the refusal is an
   event its timeline has not reached. A replay holds a refusal in this state until its recorded slot
   (decide_completion_ahead); the recording session's request was in flight over the same stretch. */
int  pending_entry_decline_fork_owed(JSValueConst e);

/* …AND "CAN THE HOST STILL BE ASKED FOR THIS ONE", WHICH IS THE ENTRY ARITY THE NOTE ABOVE DOES NOT MENTION AND
   WHICH A THIRD CALLER HAD TO COMPOSE WRONGLY FOR WANT OF IT. That note names two arities — the host-owed MARK
   and the frontier-wide BILL — and its rule is the right one: "the host question has a spelling at BOTH arities,
   and a caller that needs it at one of them never composes it out of the other." `engine_host_requests` needs it
   at neither: it walks ONE ENTRY AT A TIME, and with no spelling at that arity it asked `PEND_HAVE_VALUE` alone
   — which is `pend_owed`, the FLOW question, and is TRUE of an entry the zone has already refused.
     WHAT THAT COST IS A SPIN AND THEN AN ABORT, and the sibling join had the whole argument written out while
   this one went without it: engine_pending_fetches' own comment says "A REQUEST THE ZONE HAS ALREADY REFUSED IS
   NOT ON THIS LIST, WHICH IS WHAT KEEPS A DECLINE A FORK RATHER THAN A SPIN… a zone that declined it once would
   be shown it again on the next round and would decline it again". The rendezvous-keyed join is the same list
   for the other kind, and a second decline reaching the engine aborts at engine_host_decline's
   `!pending_entry_declined` — MEASURED on a control document, one abort deeper than the register abort that had
   been standing in front of it.
   SO THE PREDICATE IS EXPORTED RATHER THAN RE-SPELLED, which is the whole point: `pend_owed && !declined` now
   has exactly one definition and three callers at two arities, so a fourth question asked of an entry routes
   here instead of becoming a second right answer that can drift. */
int  pending_entry_host_owed(JSValueConst e);
/* …and the flow half at entry arity: the entry carries no answer yet, so its flow is still waiting on it. It is
   `pend_owed` itself, exported for a reader that asks about one entry's kind. */
int  pending_entry_owed(JSValueConst e);

/* APPEND an entry of `kind` with every field present at its default (no URL, no answer, scriptRow 0, req 0).
   Creates the register if this is the flow's first. Returns the new entry, OWNED by the caller.
   `path_forced` IS THE PUSHING FLOW'S OWN (flow_path_forced), and it is a PARAMETER rather than a lookup for
   two reasons that both matter: this file is below flow.c and must not reach up into it, and the provenance is
   a fact about the path AT THE PUSH — a parameter is what makes "read it now, not later" a thing the compiler
   enforces at every park site instead of a rule each one is asked to remember. */
/* `parser_inserted` IS WHETHER A PARSER INSERTED THIS PARK'S ELEMENT — HTML §4.12.1.1
   "Processing model"'s `parser document` being non-null — and it is a
   PARAMETER for `path_forced`'s second reason exactly: it is a fact only the caller holds. §4.12.1.1 records it
   on the element ("script elements with non-null parser documents are known as parser-inserted") and
   core/html/html_script.h reads it back — but that slot is written by `html_script_prepare`, which a LOADED
   document's markup never reaches (html_script.h's named residual), so it is UNSTATED for precisely the
   population that IS parser-inserted. The caller is the one party that can answer, exactly as
   `html_script_prepare`'s own `parser_inserted` parameter is answered by the caller and for the same reason.
   ZERO IS A POSITIVE STATEMENT — no parser inserted the element this request is for — which is the truth for
   a `fetch()`, an `import()`, a subresource and a script page code injected — and never a hole. */
/* `entry` is the caller's flow_entry_next, a path ordinal this file cannot mint for `work_seq`'s reason; 0 is
   none and is refused. */
JSValue pending_push(JSValue *reg, int kind, int path_forced, int path_pinned, int path_driven,
                     int parser_inserted, uint64_t work_seq, uint32_t entry);

/* THE ARRIVAL STAMP OF THE OLDEST ENTRY THIS REGISTER CAN ACTUALLY DELIVER, or 0 for a register that can
 * deliver none — the one question the ladder's delivery arm has to ask to be IN the arrival order rather than
 * above it. It is the oldest DELIVERABLE entry and not the oldest entry: `pending_ready` walks for a
 * deliverable one rather than reading index 0, so a minimum over the whole register would order the arm by an
 * entry the arm cannot take and would starve the queue for as long as that entry stayed owed. Written here
 * beside the other walking predicates so the two cannot drift apart about what "ready" means. */
/* WHICH ENTRY THE NEXT DELIVERY TAKES, and its STAMP — one selector and one reader of it, because `which
   reply is next` is ONE question and three callers ask it. pending.c states why the reader is not a minimum
   over the deliverable set, and keeps the retired version that was. −1 / 0 for a register that can deliver
   nothing, which is the same positive statement `pending_ready` makes as a boolean. */
int pending_next_deliverable(JSValueConst reg);
uint64_t pending_ready_next_seq(JSValueConst reg);
/* The moment the entry the next delivery takes was asked at (PEND_ASKED_AT), owned: JS_UNDEFINED for a register
   that can deliver nothing or an entry with no due point. */
JSValue pending_ready_next_asked_at(JSValueConst reg);
/* EVERY DELIVERABLE ENTRY ARRIVES NOW: each takes a private copy (pending_unshare) stamped by `next`, in index
   order, so they stay younger than a task queued just before and keep their order among themselves. The
   deadline race's deadline-first arm calls it after its timer fires. */
void pending_restamp_answered(JSValueConst reg, uint64_t (*next)(void));
/* A network answer reaches its flow at its due point on that flow's path (PEND_DUE), never when the zone wrote
   it, and a refusal the same way. `pending_land_due` lands the entries due at or before `now` in due order, up to
   the first one the host has not answered: each a private copy, its due cleared and an answer's arrival stamped by
   `next`, so it arrives after every task its flow queued before that point. `pending_answer_ahead` asks whether an
   answered entry has not landed yet; `pending_next_due` answers the earliest due point of an entry not yet landed
   that the host can still answer, has answered or has refused (0 for none); `pending_due_owed` whether a
   host-owed entry's due point is at or before `now`; `pending_next_due_owed` whether the entry pending_next_due
   reads is one the host still owes. */
void pending_land_due(JSValueConst reg, int64_t now, uint64_t (*next)(void));
int pending_answer_ahead(JSValueConst reg);
int64_t pending_next_due(JSValueConst reg);
int pending_due_owed(JSValueConst reg, int64_t now);
int pending_next_due_owed(JSValueConst reg);
/* The entry whose answer arrives next on this register's timeline, the arrival the deadline race asks about:
   the entry the next delivery takes, which has arrived; else an entry whose refusal has landed and is not yet
   forked, which has too; else the entry pending_next_due reads. Its PEND_ENTRY ordinal, 0 for none; `*due` is
   its due point, 0 for an arrival already landed. */
uint32_t pending_next_arrival(JSValueConst reg, int64_t *due);
/* The PEND_ENTRY ordinal of entry `i`, which exists. */
uint32_t pending_entry_ordinal(JSValueConst reg, int i);
/* The example of the arrival of the answer to the entry named `entry`, which the register holds: the one this
   path first gave it (PEND_ARRIVAL_EXAMPLE), else `example`, which the entry then holds. The arrival is one moment,
   so every race asked about it on the path reads one example. `example` is consumed; the result is owned. */
JSValue pending_arrival_example(JSValueConst reg, uint32_t entry, JSValue example);
/* The arrival of the answer to the entry named `entry`, which the register holds and has not landed, comes no later
   than reply clock `due` on this register's timeline (a deadline race's arrival-first arm): an entry due later is
   due at `due` until it lands. The bound is the register's, since an owed record is shared by every arm holding it.
   The arrival's example is untouched: the source is one value per path, and the arm stands against it. */
void pending_arrival_by(JSValueConst reg, uint32_t entry, int64_t due);
/* Entry `i`'s due point on this register's timeline: its record's, or the arrival bound's where sooner. */
int64_t pending_entry_due(JSValueConst reg, int i);

/* Set a field. `v` is consumed. `pending_set_int` is the same for the numeric ones.
   IT REFUSES ONE WRITE: `PEND_HAVE_VALUE` on a SYNCHRONOUS request. See `pending_answer_rendezvous` below — this
   door has the record and the transition needs the register, so the refusal is what stops the count from
   becoming a second representation that drifts. */
void pending_set(JSValueConst e, int field, JSValue v);

void pending_set_int(JSValueConst e, int field, int64_t v);
/* THE ANSWER TO A SYNCHRONOUS REQUEST, WRITTEN THROUGH THE REGISTER THAT HOLDS IT — the one transition of
 * `pending_blocked`'s count that happens outside this file, so the register is a PARAMETER rather than a thing
 * this file tries to find. It writes `haveValue` and nothing else; the value, the completion type and the
 * answering timeline are ordinary `pending_set` writes and stay where they are.
 *
 * WHY A SEPARATE DOOR RATHER THAN AN EXTRA ARGUMENT ON `pending_set`. The generic door is right for every
 * other field precisely because a record is all a field write needs; this transition needs a fact the record
 * does not carry, and CLAUDE.md's rule for that is that the fact is a VALUE stated by the site that knows and
 * ASSERTED where it is relied on — never inferred, and never left to a caller to remember. So the generic door
 * CRASHES on this write naming this one, which is what makes forgetting impossible instead of silent: a
 * synchronous answer written through `pending_set` would settle the entry while the count went on saying the
 * flow is blocked, and the pick would skip that flow for the rest of the session with nothing to say so.
 *
 * WHAT IT ASSERTS, ALL OF IT DEV-ONLY AND NONE OF IT ON A HOT PATH (this runs once per synchronous answer):
 * that the record IS a synchronous request, that it is not already answered, that this register counts at
 * least one, and that this register actually HOLDS the record — because a fact carried as a parameter is a
 * fact that has to be checked at the site relying on it, and the register is exactly the half the record
 * cannot confirm on its own. */
void pending_answer_rendezvous(JSValueConst reg, JSValueConst e);
/* The same transition for another register naming `e`, a network send a fork shared, whose answer the first
   register's pending_answer_rendezvous already wrote: lowers `reg`'s count of the rendezvous it is owed and
   writes nothing on the record. Asserts that `e` is an answered asynchronous HOSTREQ that `reg` holds. */
void pending_answer_rendezvous_named(JSValueConst reg, JSValueConst e);

/* Make the host rendezvous `e`, just pushed onto `reg`, one its flow is not blocked on: XHR §3.5.6's
   asynchronous send() fetches in parallel, so the flow runs on and the answer is delivered to `e`'s RESOLVE as
   a task (flow_deliver_one_reply). Gives back the blocked count the push raised. `e` must be an unanswered,
   not yet async HOSTREQ on `reg`. */
void pending_mark_async(JSValueConst reg, JSValueConst e);
/* A field whose value is BYTES — the request body. Held as an ArrayBuffer, which is the honest shape for
   bytes that may not be text and the one XMLHttpRequest already uses for the same data. */
void pending_set_bytes(JSValueConst e, int field, const void *p, size_t n);

/* ANOTHER TRUE ANSWER TO THE SAME REQUEST — see PEND_EXTRA above. `value` is consumed; `world` is the
   ANSWERING timeline (world_serialize's grammar) and is copied, and `at` is its point, the clock the edge accepted
   it at. Recorded rather than delivered, because the arm that will carry it cannot be forked where an answer
   ARRIVES: that runs between scheduler steps, where the running flow, the applied delta and the live DOM head all
   still belong to some other flow. */
void pending_extra_add(JSValueConst e, int completion, JSValue value, const char *world, const char *marks,
                       int64_t at);
/* How many answers beyond the first this request has been given — 0 for every request nothing forked. */
int  pending_extra_count(JSValueConst e);
/* TAKE one, with its completion TYPE as the return value, its value into `*pvalue`, the timeline that computed it
   into `*pworld` (both owned) and that timeline's point into `*pat`. It leaves the list, because the arm about to
   be forked over it is where it lives from now on — a triple read and left behind would be forked over twice,
   which is two flows exploring one peer timeline. */
int  pending_extra_pop(JSValueConst e, JSValue *pvalue, JSValue *pworld, JSValue *pmarks, int64_t *pat);

/* Turns slot `i` of `reg`, a peer request this flow's sibling inherited answered, into the sibling's standby:
   its own unanswered copy under the same rendezvous id, waiting for a later peer timeline's answer, which the
   host's request join does not list again. Raises the register's count of unanswered synchronous requests.
   Returns the copy, owned. */
JSValue pending_answer_standby(JSValueConst reg, int i);
/* HAS THIS PEER TIMELINE ALREADY ANSWERED THIS REQUEST — asked of the first answer's `answerWorld` and of every
   triple in `extra`. It is the question that separates the two things an arriving answer can be: another of the
   peer's N timelines, which is a fork the asking flow owes, and the SAME timeline's answer delivered twice,
   which is a relay that duplicated and would fork an arm into a timeline the peer was never in twice over. Only
   the deliverer can tell them apart and only with this, which is why the world rides the answer. */
int  pending_answer_world_seen(JSValueConst e, const char *world);

/* A [name, value] LIST, for a request's headers: the same shape XMLHttpRequest's two header lists have. Built
   through these so this file needs no dependency on the browser half's HeaderList — the solver reaching into
   the browser for one struct is what made an earlier component's link drag the whole DOM in with it. */
/* The key words of the park `e`'s header list and body (solver/pending_index.h's PendRequestKey): "-" for an
   empty list or a null body, else the lowercase hex SHA-256. Each buffer holds PEND_DIGEST_WORD bytes. */
void    pending_request_digests(JSValueConst e, char headers[65], char body[65]);
JSValue pending_list_new(void);
/* How many entries `list` holds; 0 for the JS_NULL of a park with no header list. */
int     pending_list_len(JSValueConst list);
/* Appends the header `[name, value, cls]`: `value` is what a host would send and `cls` the word for what those
   bytes are (core/fetch/headers.h's header_value_class_token). */
void    pending_list_add_header(JSValueConst list, const char *name, const char *value, const char *cls);

/* Remove entry `i` (swap-remove: the register is a set of outstanding requests, not an ordered queue). */
void pending_remove(JSValue *reg, int i);

/* Release the whole register. Idempotent; leaves *reg JS_UNDEFINED. */
void pending_free(JSContext *ctx, JSValue *reg);

/* THE SIBLING'S REGISTER at a fork: a new ARRAY naming the parent's RECORDS.
   The array is per-flow and must be — each arm removes an entry when IT delivers, and the host walks every
   flow's register from outside any flow's delta, so two flows sharing one array would each see the other's
   outstanding requests. The RECORDS are shared, because a record never changes after it is pushed except for
   the answer, which every arm waiting on that request genuinely observes. JS_UNDEFINED in gives JS_UNDEFINED
   out, which is the common case and costs nothing. */
JSValue pending_fork(JSValueConst reg);
/* The register a sold flow's stub keeps: one stand-in per entry of `reg` the outstanding set is keyed on, a copy
   that carries the request's identity, grade, slot and document and no resolve capability, script element or
   unknown-address value, so it retains nothing of the flow's heap. Each is tracked and keyed like a park, so its
   pair stays listed while the flow's own register is released, the reply fills and stamps it, and no cancel is
   sent. JS_UNDEFINED when no entry is keyed. Built before `reg` is released, for a written stub, whose bytes name
   the register's records and whose restore reads them back whole. */
JSValue pending_stand_ins(JSValueConst reg);
/* The same register for an unwritten stub, whose register nothing reads again (its rebuild replays), made from
   `*preg` itself so it asks the allocator for nothing: the keyed records stay in it, in order, and so does each
   answer whose reply record is above `rowed` (the stub's trail mark), which its rebuild or the park rows on its
   trail (engine.c's engine_trail_arrivals); each that no other register names is stripped of those same fields,
   an answer of its value too, and every other entry is given back as pending_remove gives one back. Takes `*preg`
   (left JS_UNDEFINED). */
JSValue pending_stand_ins_take(JSValue *preg, uint64_t rowed);
/* Each record's standing in the outstanding set, for a register a sale or a park writes: 0 untracked, 1 tracked,
   2 keyed. `*out` is malloc'd, one byte per record; returns the count. */
int     pending_track_states(JSValueConst reg, uint8_t **out);
/* A restored register takes over from its stub's stand-ins: a record tracked at the sale is named again (a
   sibling still naming it), takes its stand-in's answer, value, reply id and work sequence where the reply came
   while the member was cold, or is tracked and keyed afresh. The stand-ins are the caller's to free after. The
   register owes no rendezvous, as the restore below asserts too: neither joins the owed set. */
void    pending_restore(JSValueConst reg, JSValueConst stand_ins, const uint8_t *track, int n);
/* The same for a register the cold tier rebuilt in another session (cold.c's 'e' record), which no stand-in
   covers: each unanswered record outstanding at the park is tracked again, and keyed when it was keyed (`track`
   2, or 3 when it was in flight at the zone, which keys it awaited: pending_index_await); a record another
   restored register already tracks is named again. */
void    pending_restore_crossed(JSValueConst reg, const uint8_t *track, int n);

/* GIVE THIS REGISTER ITS OWN COPY OF ENTRY `i`, replacing the shared record in the slot. Returns the copy,
   owned. There is exactly one field that must DIFFER between two arms — the unanswered synchronous request's
   rendezvous id, because its answer is computed under the ASKING FLOW'S WORLD — and a shared record cannot
   hold two of them, so it stops being shared first. The copy goes through PENDING_FIELDS and asserts the
   source's own-property count against it.
   AND THE SECOND KIND OF RECORD THAT MUST STOP BEING SHARED IS A DECLINED ONE, for the same sentence about a
   different field. The rule this admits under is not "which kind" but WHAT THE HOST CAN STILL DO: the copy
   leaves the frontier's outstanding set while the original stays in it, so it is sound exactly when no reply
   is coming for the original — which is what a HOSTREQ record is (it is keyed by request id and was never in
   that set) and what a DECLINED record is (this zone has said it will not ask). A record of any other kind
   copied here would have the host answer the original while the arm holding the copy waited for the rest of
   the session with nothing anywhere to say so; a declined one waits for the rest of the session too, and its
   `declined` reason is the something that says so. */
JSValue pending_unshare(JSValueConst reg, int i);

/* THE CENSUS ROW (solver/cold.h): what this register would cost a pager. Now quickjs's bytes rather than the
   host allocator's, which is the point of the conversion — the strings are shared with everything else that
   names them. */
long pending_bytes(JSValueConst reg);

#endif
