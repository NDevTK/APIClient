/* THE FRONTIER'S OUTSTANDING REQUESTS, AS A SET THE HOST CAN LOOK ONE UP IN — the frontier-wide version of the
 * sentence solver/pending.h already makes about ONE register ("the register is a set of outstanding requests,
 * not an ordered queue"), which is exactly what the two host doors were both asking for and neither had.
 *
 * WHY IT EXISTS. `engine_pending_fetches` is asked once per SLICE and `engine_provide` once per REPLY, and both
 * answered by walking EVERY flow's register and EVERY entry in it, materialising each entry's URL and method as
 * C strings BEFORE deciding whether the entry was even a candidate. The set never shrinks in aggregate — a flow
 * keeps an ANSWERED entry until IT delivers, and an @S candidate re-fire re-runs the document and re-issues its
 * fetches — so the two walks are over the total number of requests the session has ever made, while the answer
 * both of them want is over the ones still OUTSTANDING. Measured on a live document at a stall: 147616 entries
 * across 3422 flows, of which the outstanding set was two orders of magnitude smaller; a payment round with
 * ZERO replies to pay cost 10.2 ms at one point in the run and 14.7 ms later, which is a pure walk whose price
 * is set by everything already answered. Two thirds of the process's CPU was inside those two functions.
 *
 * ONE RECORD IS ONE MEMBER HOWEVER MANY FLOWS NAME IT. A fork SHARES records (pending.h's PEND_SHARE), so the
 * outstanding SET is a set of records and not of (flow, entry) pairs — which is also why the join's O(join
 * length) rescan for a duplicate line stops being the mechanism that dedups the host's list: the sharing is
 * already the dedup, one level down.
 *
 * WHY IT IS C AND NOT A JS VALUE, WHICH IS THE FIRST QUESTION §State-isolation ASKS. That rule is about
 * PLATFORM DATA A FLOW QUEUES — a port's message queue, a pending task's payload — and its two obligations are
 * that the data fork per flow and park to the cold tier. This is neither: it is HOST-SIDE SCHEDULER STATE
 * DERIVED FROM the registers, in the same category as engine.c's `join` buffer, and the records it names are
 * themselves JS values which do fork and do park. Nothing here outlives the frontier it indexes; it is rebuilt
 * by the same pushes that rebuild the registers and reset at teardown.
 *
 * AND NO COW DELTA MAY CAPTURE IT, for the reason pending.h gives for the register itself and one step
 * stronger: the host reads this from OUTSIDE any flow's delta, so a capture would make membership depend on
 * which delta happened to be applied, and a context switch would revert the set while the records stayed
 * reachable from the registers — a reply delivered into a set that no longer names it. Every mutation here is
 * reached from solver/pending.c, inside the brackets that file already owns.
 *
 * IT IS NOT A BOUND AND IT DROPS NOTHING (§NO BOUNDS). Membership is the SAME predicate the walks computed for
 * themselves — an entry that carries an address, is not a synchronous host request, and has no value yet — and
 * a keyed record leaves only when it is answered, the trusted zone REFUSES it, or the session ends: a request
 * is handed to the zone at its park, so the registers letting go of it do not take it back. Nothing is deduped by identity, nothing is capped, nothing is forgotten;
 * this changes how the set is LOOKED UP and never what is in it.
 * THE REFUSAL EXIT IS NOT A DROP AND TAKES NO WORK AWAY (§NO BOUNDS), which is worth saying because it is the
 * one exit that removes a record no reply has answered. This set is "which requests can the host still be
 * ASKED", and a zone that has said it will not ask has answered that question — the FLOW is untouched: it
 * stays parked at the line that asked, its register still says so, and it is owed the failure arm §@S
 * requires. What leaves is a lookup key, not a piece of work.
 *
 * THE SYNCHRONOUS REQUEST KIND IS NOT IN IT AT ALL. FLOW_PENDING_HOSTREQ is keyed by a REQUEST ID and not by a
 * pair — pending.h: "two flows asking the same question in different worlds must get different answers" — so it
 * has no key here, and a pair-keyed set that held one would answer one seam's question through the other. It is
 * refused at the track rather than skipped at each read. */
#ifndef ENGINE_HOST_SOLVER_PENDING_INDEX_H
#define ENGINE_HOST_SOLVER_PENDING_INDEX_H

#include <stdbool.h>

#include "quickjs.h"

typedef struct PendIndexNode PendIndexNode;

/* ---- membership, driven entirely from solver/pending.c --------------------------------------------------- */

/* One more holder names the record: a register's slot, or a written stub's bytes. `reads` is whether that holder's
   flow can still read the fields that keep the record's heap (its resolving function, element and address values):
   true of every holder but an unwritten stub's register, whose rebuild reads the record's id, slot and due point.
   Every record of every kind is counted, answered ones included, from its push to its last holder. */
void pending_index_name(JSValueConst rec, bool reads);
/* One fewer. Answers whether the last holder that reads the record left it to unwritten stubs alone, whose caller
   then gives back what it holds. At the last naming an unkeyed record leaves the set; a keyed one stays until its
   answer, which then reaches no flow, because the zone was handed the request at its park. */
bool pending_index_unname(JSValueConst rec, bool reads);
/* A holder that read the record keeps naming it and stops reading it: its register became an unwritten stub's.
   Answers as pending_index_unname does. */
bool pending_index_rest(JSValueConst rec);
/* Whether any holder names the record. */
int  pending_index_named(JSValueConst rec);
/* A named record is outstanding from here, its push or its restore, until it is answered or refused. */
void pending_index_track(JSValueConst rec);
/* Whether the record is outstanding: false for a synchronous host request (never tracked) and for one already
   answered, refused, or dropped unkeyed by every register. */
int  pending_index_tracked(JSValueConst rec);
/* HAS IT AN ADDRESS THE HOST CAN BE SHOWN — tracked AND keyed under its PendRequestKey. */
int  pending_index_keyed(JSValueConst rec);
#if APICLIENT_DEV
/* The namings recounted by a walk of every holder: one call per naming, then the end asserts each member's counts
   and forgets them. */
void pending_index_audit_count(JSValueConst rec, bool reads);
void pending_index_audit_end(void);
#endif

/* A request's identity in the outstanding set: Fetch §2.2.5's method, mode, referrer policy, referrer, header
   list, body and URL, in the spellings the pending line carries, and its occurrence. Two requests that differ in
   any of them are two requests: Fetch §4.1 "Main fetch" answers two modes differently, two referrers are two
   `Referer` headers, and two header lists or two bodies are two messages to the server. `headers` and `body` are
   pending_request_digests' words: "-" for an empty header list or a null body, else the lowercase hex SHA-256
   of the list's lines in order, or of the body's bytes. The integrity metadata is in the headers' word, since
   Subresource Integrity §3.3.4 answers two of them differently for one response.
   `occurrence` is a decimal word (pending_index_occurrence_word_is): the lowest index no other outstanding
   request of the same seven fields on the asking flow's register holds (engine.c's pending_park_request). Each
   `fetch()` is its own request (Fetch §5.6 "Fetch methods" runs §4.1 "Fetching" per call), so two outstanding
   on one path are two members of the set; one record shared by a fork's arms is one, and two worlds' requests
   at one occurrence share a send. BORROWED. */
typedef struct PendRequestKey {
    const char *method;
    const char *mode;
    const char *referrer_policy;
    const char *referrer;
    const char *headers;
    const char *body;
    const char *occurrence;
    const char *url;
} PendRequestKey;
/* The width of a digest word: 64 hex digits and the terminator. */
#define PEND_DIGEST_WORD 65
/* The width of an occurrence word: a non-negative int32 in decimal and the terminator. */
#define PEND_OCCURRENCE_WORD 12
/* Whether `w` is an occurrence word: "0", or a decimal numeral with no leading zero below 2^31. */
int pending_index_occurrence_word_is(const char *w);
/* `occurrence` as its word, into `out` (PEND_OCCURRENCE_WORD bytes). */
void pending_index_occurrence_word(int occurrence, char out[PEND_OCCURRENCE_WORD]);
/* Whether the keyed record `rec` is a member of `n`. */
int pending_index_in_node(JSValueConst rec, const PendIndexNode *n);

/* THIS RECORD IS NOW A COMPLETE OUTSTANDING REQUEST — key it under its PendRequestKey. The strings are COPIED:
   the node outlives every record that named it (see `answered` below), so it cannot borrow a register's
   bytes. */
void pending_index_key(JSValueConst rec, const PendRequestKey *k);
/* Whether `rec` is keyed under a pair the zone has been shown since the pair last had no member, or one awaited
   from an earlier session's send (pending_index_await): its request is in flight at the zone, which keeps one
   send per pair while the pair is listed and keeps a parked instance's sends for the instance that resumes it. */
int pending_index_in_flight(JSValueConst rec);
/* `rec`, keyed, was in flight at the zone when an earlier session parked it: its pair is awaited from that
   send (engine_pending_awaits) and never listed to be sent, until the pair next has no member. */
void pending_index_await(JSValueConst rec);
/* THE REPLY LANDED — it leaves the outstanding set for good, and its pair remembers that it did. */
void pending_index_answered(JSValueConst rec);
/* THE TRUSTED ZONE REFUSED IT — it leaves the outstanding set for good, and NEITHER COUNTER MOVES.
   A REFUSAL IS AN ANSWER TO THE FLOW AND NOT A REPLY TO THE REQUEST, which is the whole reason this is its own
   entry point rather than `answered` reached by a second road. Both untrack; there the two part company:
     - `answered_total` is the numerator of the reply door's RATE, and paying it here would credit a payment
       nobody made. The surplus is then spent excusing the next reply the host GENUINELY mispaired, which is
       the one thing `answered <= asked` exists to keep visible (solver/result.c asserts it).
     - the PAIR's own `answered` is the ONE fact that separates a reply the host sent TWICE from a reply for a
       request nobody ever made, and a refusal is neither of those. Bumping it would make a later reply for
       this pair report "every parked entry has ALREADY been answered", which is false in exactly the way that
       collapses two states into one answer.
   WHAT IT DOES NOT CHANGE IS WHETHER THE FLOW IS STILL WAITING, and that distinction is the point. This moves
   the record out of the set the HOST is looked up in; it stays OUTSTANDING on every register naming it, which
   is solver/pending.c's `pend_owed` against its `pending_entry_host_owed` — the flow is parked at the line that asked,
   and a flow that reads as FINISHED has its whole timeline torn down. Two sets, and this is one of them. */
void pending_index_declined(JSValueConst rec, int rule);

/* The rule a refusal's reason names, one census row each: X(id, is_signal, token, metric). The trusted zone
   composes a reason from closed sets: `blocked-signal:<signal>=<value>` for a
   gating signal of its egress table, where the token here is the signal's own name, or a rule family's token
   followed by `:` and its word. A hop's refusal spells `-redirect` before the colon and is the same rule. The
   three `refire-` rows are a re-fire instance's refusals of a request its recipe answers no reply for, or whose
   recorded reply the zone cannot rebuild. The `awaited-unkept` row is the
   zone's refusal of a request a resumed instance awaits from a send its parked instance took, when the record of
   that send was not kept (safe-fetch.js's record-only send). The `unaddressed` row is the
   engine's own refusal of a keyed request whose address holds no bytes (engine.h's
   PENDING_DECLINED_UNADDRESSED). The `replay-unobserved` row is the zone's refusal of a solving instance's
   re-execution of an observed-world act the person's own instance ended without performing. */
#define PEND_DECLINE_RULES(X) \
    X(DESTINATION, 1, "destination", reply_declined_destination) \
    X(ACTOR, 1, "actor", reply_declined_actor) \
    X(PROVENANCE, 1, "provenance", reply_declined_provenance) \
    X(DOC_REACH, 1, "doc-reach", reply_declined_doc_reach) \
    X(COOKIES, 1, "cookies", reply_declined_cookies) \
    X(HEADER_AUTHORITY, 1, "header-authority", reply_declined_header_authority) \
    X(WITNESS, 1, "witness", reply_declined_witness) \
    X(BYTES, 1, "bytes", reply_declined_bytes) \
    X(URL_AUTHORITY, 1, "url-authority", reply_declined_url_authority) \
    X(LINEAGE, 1, "lineage", reply_declined_lineage) \
    X(REACHES, 1, "reaches", reply_declined_reaches) \
    X(METHOD_SIGNAL, 1, "method", reply_declined_method_signal) \
    X(DESTRUCTIVE, 0, "blocked-destructive", reply_declined_destructive) \
    X(STREAM_BODY, 0, "blocked-stream-body-gated", reply_declined_stream_body) \
    X(WIRE_IDLE, 0, "wire-idle", reply_declined_wire_idle) \
    X(ASKER, 0, "blocked-asker", reply_declined_asker) \
    X(TRANSPORT, 0, "blocked-transport", reply_declined_transport) \
    X(REFIRE_UNRECORDED, 0, "refire-unrecorded", reply_declined_refire_unrecorded) \
    X(REFIRE_BODY_UNKEPT, 0, "refire-body-unkept", reply_declined_refire_body_unkept) \
    X(REFIRE_REPLY_MALFORMED, 0, "refire-reply-malformed", reply_declined_refire_reply_malformed) \
    X(AWAITED_UNKEPT, 0, "awaited-unkept", reply_declined_awaited_unkept) \
    X(UNADDRESSED, 0, "unaddressed", reply_declined_unaddressed) \
    X(UNMETHODED, 0, "unmethoded", reply_declined_unmethoded) \
    X(UNREFERRED, 0, "unreferred", reply_declined_unreferred) \
    X(REPLAY_UNOBSERVED, 0, "replay-unobserved", reply_declined_replay_unobserved)
#define PEND_DECLINE_ENUM_(id, is_signal, token, metric) PEND_DECLINE_##id,
enum { PEND_DECLINE_RULES(PEND_DECLINE_ENUM_) PEND_DECLINE_RULE_N };
/* The rule `reason` names, or -1 for a reason of no rule above. Reads only the reason's bytes. */
int  pending_index_decline_rule(const char *reason);
/* How many keyed records were refused under `rule`: lifetime counts that sum to pending_index_declined_total. */
long pending_index_declined_by(int rule);

/* ---- the two host doors ---------------------------------------------------------------------------------- */

/* EVERY PAIR THE HOST IS STILL OWED A REPLY FOR, in one chain. `pending_index_node_count` is 0 for a pair whose
   every record has been answered — the node survives its members on purpose, see the next function. */
PendIndexNode *pending_index_first(void);
PendIndexNode *pending_index_next(PendIndexNode *n);
const char *pending_index_node_method(const PendIndexNode *n);
const char *pending_index_node_mode(const PendIndexNode *n);
const char *pending_index_node_referrer_policy(const PendIndexNode *n);
const char *pending_index_node_referrer(const PendIndexNode *n);
const char *pending_index_node_url(const PendIndexNode *n);
/* The node's whole identity, borrowed from the node. */
void         pending_index_node_key(const PendIndexNode *n, PendRequestKey *k);
int          pending_index_node_count(const PendIndexNode *n);
/* Member `i`, OWNED by the caller. */
JSValue      pending_index_node_member(const PendIndexNode *n, int i);

/* The lines engine_pending_fetches has listed for this request since it last had no member: the join notes each
   line it writes (`len` bytes, no newline), and engine_decline asks whether the line a refusal names is one, since
   a zone answers only a line it was shown. Emptied when the last member leaves. */
void         pending_index_node_note_line(PendIndexNode *n, const char *line, size_t len);
int          pending_index_node_listed(const PendIndexNode *n, const char *line);
/* Whether the pair is awaited from an earlier session's send (pending_index_await). */
int          pending_index_node_awaited(const PendIndexNode *n);

/* THE PAIR A REPLY ANSWERS, or NULL for one this frontier never parked on. */
PendIndexNode *pending_index_find(const PendRequestKey *k);
/* How many of this pair's records have been answered, across every park of it. A lifetime count: it cannot say
   whether the host answered one park twice, because a fresh park of an answered pair can be refused before its
   reply. engine_provide prints it beside a reply for an empty pair, as evidence and never as the test. */
long pending_index_node_answered(const PendIndexNode *n);

/* ---- the reply door's RATE ------------------------------------------------------------------------------- */

/* HOW MANY REQUESTS THIS INSTANCE HAS EVER PUT TO THE REPLY DOOR, AND HOW MANY REPLIES SETTLED ONE — the
 * counterpart of engine.h's `host_asked`/`host_answered`, which count the SYNCHRONOUS door and only it. Read
 * them for the reason that pair states: the census's `pend`, `owed` and `blocked` are LEVELS, and no single
 * reading of a level separates a host that is paying promptly from one that has never paid at all.
 *
 * THE UNIT IS THE RECORD, NOT THE ISSUED REQUEST. N arms share one record and the join dedups over the pair,
 * so one issued request may settle several records in one `engine_provide` — which is the same unit that
 * function returns and the same unit `pend` is a length of, so the three can be read together.
 *
 * `answered <= asked` HOLDS BY CONSTRUCTION: a record is keyed at most once (asserted at pending_index_key)
 * and untracked when answered, so it can contribute at most one to each and cannot be answered unkeyed.
 * result.c asserts it. Neither is reset at a session boundary; see pending_index_reset for why.
 *
 * AND A PAYMENT IS NOT YET A THING LEARNED — the value has reached the REGISTER, and the flow still has to
 * take it. Read `pending_index_answered_total` against the census's `deliver-one-reply` step-unit arm: the
 * first climbing with the second AT ZERO is a document being paid and consuming nothing.
 *
 * THAT READING IS A PREDICATE AND IT IS NOT A RATIO, AND THE DIFFERENCE IS THE UNIT. This pair counts RECORDS —
 * keyed at most once, untracked when answered — and `deliver-one-reply` counts NAMINGS: pending_fork gives the
 * sibling a new array naming the SAME record, and each arm must take its own delivery, so ONE answered record is
 * as many deliveries as there are registers naming it. The two therefore have no common denominator, and the
 * arm's total may legitimately exceed `answered` on a forking document. Dividing them produces a percentage of
 * nothing, and it has been divided: 998 deliveries against 24636 answered records was relayed as "about 4%
 * consumed". The number in the ARM's unit is the census's `pendReady` (solver/pending.h's
 * pending_deliverable_count, summed over the live frontier by cold_census) — that is the denominator, and
 * `pend` is not one either, since it sums the deliverable set together with what the host is still owed, with
 * answered synchronous rendezvous, and with declined parks.
 *
 * THAT PAIRING IS NOT HYPOTHETICAL AND IT IS WHY THIS PAIR WAS BUILT. Measured on the wasm smoke at 74eb1d62
 * (build-full.log, 13 censuses, 5857 steps, the run killed at its CPU budget): `deliver-one-reply` NEVER RAN,
 * and neither did `await-fetch-record`, `await-owed-reply` or the `scheme-fetch-answered` row that build still
 * had (it is retired — solver/step_unit.h says why). Every reply-dependent
 * probe row read 0 — `fetch then-chain clone-body body-bytes body-iso`, the surface entire. The census said
 * `blocked 0`, `owed 0`, `payment: 0/0 asks paid` and `299306 owed repl(ies)`, and every one of those four
 * numbers was TRUE and none of them was about this door: the first three are the SYNCHRONOUS door's, and the
 * fourth is `pend`, the sum of every register's LENGTH. A reader took the whole set to mean the host is never
 * asked. It is asked, and it pays: test_forced.c's provider answers every line at every slice and engine.c's
 * run_scheduler asserts UNCONDITIONALLY after each payment that `engine_pending_fetches()` is EMPTY — an
 * assert armed in that build (`-DAPICLIENT_DEV=1`) and silent for the whole run. `engine_pending_fetches`
 * skips an entry on exactly three conditions — it carries no URL, it has a value, or it was declined — and a
 * park writes its address in the same C activation that pushed it, while the smoke's provider declines
 * nothing. So the residue those 299306 register slots are made of is ANSWERED REPLIES NO FLOW HAS EVER TAKEN,
 * at 67076 KiB: 55% of the frontier's entire per-flow memory.
 * A rate over THIS door is what says that in one reading, and until it existed the census could not say it at
 * all: not one of its rows separates "never asked" from "asked, paid, and never consumed".
 *
 * AND THE HALF OF THAT RECORD THAT SAID `deliver-one-reply` NEVER RAN IS NO LONGER TRUE, WHICH MATTERS MORE
 * THAN THE NUMBERS BESIDE IT: A READER OF THIS PARAGRAPH TODAY WOULD GO AND BUILD AN ARM THAT RUNS. Measured
 * at `29d61ee7`, ONE interleaving, from a frozen snapshot
 * (`engine/frozen_snapshot.sh 29d61ee7 <lane> node engine/build.mjs`, terminal @COLD of the smoke):
 * `deliver-one-reply` ran **6779** times of 17688 steps — 38% of every step the run took — and
 * `replyAsked == replyAnswered == 15186`. So the door is asked, paid, AND consumed, and the sentence above it
 * is a fact about a build that no longer exists.
 * WHAT IS STILL TRUE IS THE OTHER HALF, AND IT IS THE PRODUCT'S OWN PROBLEM RATHER THAN THIS DOOR'S. The five
 * reply-dependent probe rows — `fetch then-chain clone-body body-bytes body-iso` — STILL read 0 at that
 * revision, and `pendKiB` was 143924 of `perFlowKiB` 162263: **88.7%** of the frontier's entire per-flow
 * memory is still reply namings nobody has taken. `pend` and `pendReady` read the SAME number (579499), so
 * every one of those entries is deliverable right now and none of them is a host debt.
 * THE ARITHMETIC THE EARLIER RECORD COULD NOT DO IS WHAT MAKES THIS ACTIONABLE: 579499 deliverable namings
 * against 6779 deliveries performed is 1.2% of the take this frontier owes, and the obligation grows with the
 * FORK COUNT rather than with the number of distinct records — a fork gives the sibling a new array naming the
 * SAME record and each arm owes its own delivery, so 2621 live members each owing about 220 takes IS the
 * 579499. That is not a defect of this door and it is not a bound to impose (§NO BOUNDS); it is the reason a
 * forking document's learning is rate-limited by DISPATCHES rather than by replies, and it is the number to
 * quote when somebody says the engine is paid in full.
 * NOT A TREND. Two runs at two revisions with one interleaving each are two readings and not a direction
 * (§ONE-RUN-IS-NOT-A-MEASUREMENT); 55% and 88.7% are each true of their own run and neither says the share
 * moved. What IS comparable across them is the ARM'S IDENTITY — absent then, present now — which does not
 * depend on how far either run got.
 *
 * WHAT MAKES THE TAKE REACHABLE IS AN ORDER, AND THE ORDER IS NAMED WHERE IT IS TAKEN. A reply is a task on
 * ONE task source — Fetch §2 Infrastructure's queue a fetch task ends "Otherwise, queue a global task on the
 * networking task source with taskDestination and algorithm" — and flow_step now runs that source's arm above
 * the flow's program sequence and its job queue rather than below both, guarded only by HTML §8.1.4.4
 * "Calling scripts"'s empty execution context stack. The derivation, including what HTML §8.1.7.3 Processing
 * model does and does not settle, is at that arm and is not restated here. What this pair is for is
 * unchanged: it is the READING that decides whether the arm is being reached, and it is the one that would
 * catch the same defect arriving through some other route. */
long pending_index_asked_total(void);
long pending_index_answered_total(void);
/* THE OTHER THREE ENDS OF ONE MEMBERSHIP, AND THE READING THE PAIR ABOVE COULD NOT MAKE. `asked - answered`
   has FOUR readings and takes opposite work in each, which pending_index.c's banner records as a measured
   defect rather than a hazard: the host still owes the reply (OUTSTANDING), the trusted zone refused to make
   the request (DECLINED — nothing is stuck and the person's own per-origin control is what would change it),
   or the flow that asked DEPARTED owing it (DROPPED — finished, or sold to the cold tier, which is a designed
   state). Published, those four are a PARTITION of `asked` and result.c asserts the sum; unpublished, the gap
   was one number standing for three findings and it was read as the wrong one.
   THE KINDS DIFFER AND ARE STATED HERE RATHER THAN IN A NAME (CLAUDE.md §A-GAUGE-AND-A-LIFETIME-COUNTER):
   `declined` and `dropped` are LIFETIME counts and may be differenced across samples; `keyed_now` is a GAUGE
   over the records standing in the set at the instant it is read, it may FALL, and differencing it reads a
   level as a rate. The identity they close is therefore an assertion about ONE INSTANT. */
long pending_index_declined_total(void);
long pending_index_dropped_total(void);
long pending_index_keyed_now(void);
/* `fn` on each record a register or a written stub's bytes name, once. */
void pending_index_records_each(void (*fn)(JSValueConst rec, void *opaque), void *opaque);

/* ---- teardown -------------------------------------------------------------------------------------------- */

/* Release the whole index. Named beside pending_free_ctx and called from it, because the atoms and this have
   the same lifetime and the same reason: a corpus host takes a runtime down and brings another up per file. */
void pending_index_reset(JSContext *ctx);

#endif
