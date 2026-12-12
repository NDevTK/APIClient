/* The FRAME-AGNOSTIC decision — the core of the rebuilt solver, and the fix for what the old fork got wrong.
 *
 * solver_decide is JSFlowControlHooks.branch: the interpreter (a bytecode OP_if) OR a native builtin loop-back calls it
 * with a condition value. If the value is CONCOLIC, it decides which arm THIS flow takes and PARKS the other
 * arm as a sibling flow (append one arm to the decision vector + flow_add). It does NOT rewind an OP_if and it
 * does NOT snapshot a bytecode frame — a fork is purely "a new decision vector to replay from the flow's fn."
 * That is why it is frame-agnostic: nothing about it assumes the caller is bytecode, so a native builtin forks
 * by the exact same call, which is precisely where the old bytecode-gate-coupled design crashed. */
#ifndef ENGINE_HOST_SOLVER_DECIDE_H
#define ENGINE_HOST_SOLVER_DECIDE_H

#include "core/json_buf.h"   /* JsonBuf: decide_fork_json writes into the caller's */
#include <stdint.h>   /* decide_seg_keys' column type is part of this interface, so it is named here */
#include "quickjs.h"
#include "solver/flow.h"

/* JSFlowControlHooks.branch (installed by the scheduler, engine_run). For a concolic cond it returns the arm
   THIS flow takes, ORed with SOLVER_FORKED_BIT when a sibling was prepared for the other arm; -1 when the value
   is not concolic (the interpreter falls through to the normal ToBool).
   THE FORKED BIT IS PART OF THE RETURN VALUE AND THIS SAID IT WAS NOT. It documented "the arm (0/1)", and the
   ONLY caller outside this component believed it: core/dom/abort.c asked `arm == 1`, which is false of every
   value a forking branch returns — so the flow took the FALSE arm while its decision vector recorded TRUE, and
   the two disagreed for the rest of the run. A protocol whose one caller got it wrong is a protocol nobody
   should be asked to remember, so the two halves are named here and read through the accessors below. Never
   compare a raw return value against an arm.
   AND THE ARM A FORK KEEPS IS NO LONGER ALWAYS TRUE, which is why that defect can no longer be described by
   ONE number. It used to be: a first-time fork returned 257 and nothing else, so `arm == 1` was wrong in a way
   a reader could memorise. A fork now keeps the arm the run OBSERVED — §Learning-from-replies' "at a branch
   the example marks the real arm PRIMARY" — so it returns 256 or 257 depending on what the value's concrete
   example was, and a caller comparing the raw value against an arm is wrong on a schedule nothing can predict
   from the source. The accessors are the whole of the contract. */
#define SOLVER_FORKED_BIT 0x100
/* The arm this flow takes, from a solver_decide/solver_outcome result known to be >= 0. */
#define SOLVER_ARM(r)     ((r) & (SOLVER_FORKED_BIT - 1))
/* Whether a sibling flow was prepared for the other arm — the interpreter's cue to snapshot-fork the frame. */
#define SOLVER_FORKED(r)  (((r) & SOLVER_FORKED_BIT) != 0)

/* `nonforking` — THE ARM THIS SITE'S ALGORITHM TAKES IN A SESSION THAT EXPLORES NOTHING, and it is a PARAMETER
 * because the answer belongs to the CALLER and to no two callers alike.
 *
 * A session declares whether it forks (solver/engine.h's engine_session_forks). The two callers that reach the
 * seam through the hook TABLE already answer this for themselves, by the table being empty: the interpreter's
 * `branch` is absent, so the arm is -1 and the ordinary ToBool decides the `if`; the step driver's `outcome` is
 * absent, so the machine takes outcome 0, which is why every step machine numbers its ordinary completion
 * there. A browser component asking BY SYMBOL has neither, and there is no answer the SEAM could pick for it:
 * "is this AbortSignal aborted" and "is this moment before that one" are two different algorithms and a single
 * choice made here would be right for at most one of them — and picking a timer order at random deletes a
 * program the page really runs. So the site says, at the ask, what its own algorithm does with one world.
 *
 * SOLVER_NO_NONFORKING_ARM IS A POSITIVE STATEMENT: "this question has NO answer with only one world in it."
 * A site returns it where its operands carry nothing to decide from — and reaching a NEW decision there in a
 * non-forking session then CRASHES naming the predicate, because the fix is that the site must not be
 * REACHABLE in such a session (the caller that put an undecidable operand in front of it), never a default the
 * seam invents. It is also what the interpreter's own hook passes, which costs nothing: that hook is installed
 * only in a session that forks, so the value is never read.
 *
 * IT IS NOT CONSULTED FOR A DECISION THIS FLOW ALREADY HAS. A refined arm (the constraint already answers this
 * predicate) and a replayed arm (the vector recorded it) are reached first and unchanged, so a candidate
 * re-fire replaying its recorded path never asks a site for this at all. */
#define SOLVER_NO_NONFORKING_ARM (-1)

/* WHO ASKED — a compile-time `file:line` captured AT THE ASK SITE, because the one thing the C-builtin fork's
 * abort could not say was which site it was about.
 *
 * That abort names a REMEDY ("declare that builtin a step machine") and, for as long as it had no site, named
 * no OBJECT: the seam holds the PREDICATE's identity, which is a fact about the VALUE and says nothing whatever
 * about who branched on it. §AN-ASSERT-THAT-NAMES-A-REMEDY-BUT-NOT-A-SITE is exactly this, and a shared helper
 * is how it happened — the whole population reaching that abort is ONE helper in core/dom/abort.c, whose two
 * exported forms are called from 24 further sites across 9 files, so the crash reported a predicate and a
 * reader had 26 candidates and no way to choose.
 *
 * IT IS CAPTURED AT THE CALLER AND NEVER DERIVED AT THE HELPER, which is why this is a MACRO and the entries
 * below are `_at` functions: a site composed inside the helper would name the forwarding function for the whole
 * tree, which is the same answer for every one of those 26 and therefore no answer at all. An INTERMEDIATE
 * (abort.c's own `signal_is_aborted`, its `abort_signal_aborted`) takes a site PARAMETER and forwards what its
 * caller handed it, so the chain carries one site end to end.
 *
 * ONE `const char *` AND NOT A PAIR: the line number is stringified at compile time, so the whole thing is a
 * string literal in rodata with no runtime cost, nothing to format at the abort, and no way for a caller to
 * pass a file that disagrees with its line. */
#define SOLVER_SITE_STR2(x) #x
#define SOLVER_SITE_STR(x)  SOLVER_SITE_STR2(x)
#define SOLVER_SITE_HERE    __FILE__ ":" SOLVER_SITE_STR(__LINE__)

int  solver_decide_at(JSContext *ctx, JSValueConst cond, int nonforking, const char *site);
#define solver_decide(ctx, cond, nonforking) \
    solver_decide_at((ctx), (cond), (nonforking), SOLVER_SITE_HERE)

/* THE SAME DECISION, ASKED BY ENGINE CODE THAT IS RE-REACHED BY RE-RUNNING THE FLOW'S SCHEDULER STEP — and the
 * difference from the call above is not the QUESTION, it is where the sibling comes back.
 *
 * A prepared fork is only half a sibling: the other half is a RESUME POINT, and every consumer of
 * SOLVER_FORKED_BIT is an activation that owns one — the interpreter's branch fork clones the frame at the
 * `if`, a step machine's JS_STEP_FORK clones the machine at its ask. Engine code running BETWEEN a flow's
 * tasks has no activation at all: HTML §8.1.7.3 Processing model step 2.1 chooses the next task queue "in an
 * implementation-defined manner", so the engine's own choice is made with the flow switched in (its delta, its
 * DOM head and its decision state are the right ones) and nothing of it on any stack. That is not a missing
 * resume point, it is a resume point made of the flow's own recorded state: the sibling is assembled with NO
 * frame, and re-entering its scheduler step re-runs the same walk and REPLAYS the arm recorded for it here.
 *
 * SO THE CALLER DECLARES THE CONTRACT, which is that its whole computation is re-reached by re-running the
 * flow's step — no page code has run under it, nothing it has already done would be done twice. The seam
 * asserts the two halves it can see (the flow holds no program frame; the runtime holds no activation) and
 * builds the sibling before returning, so this NEVER returns SOLVER_FORKED_BIT: there is nothing left for the
 * caller to snapshot. A caller that cannot make that promise asks solver_decide, and a fork there crashes at
 * this seam naming the predicate rather than stranding a blob for some later fork to trip over.
 *
 * IT IS NOT decide_fork_same_path, WHICH IS A DIFFERENT MECHANISM AND WOULD LOSE THE ARM. That one is for a
 * fork over a VALUE THAT ARRIVED, where no question was asked and there is no slot to record; this one asks a
 * real predicate, so the sibling MUST carry the other arm at the cursor. A sibling given its parent's path
 * unchanged would re-reach this walk with nothing recorded, re-fork, take the same arm as its parent, and mint
 * another sibling exactly like itself — an unbounded chain at one site whose second arm never runs. */
int  solver_decide_restartable_at(JSContext *ctx, JSValueConst cond, int nonforking, const char *site);
#define solver_decide_restartable(ctx, cond, nonforking) \
    solver_decide_restartable_at((ctx), (cond), (nonforking), SOLVER_SITE_HERE)

/* JSFlowControlHooks.outcome — the same decision, asked by a C BUILTIN that has no OP_if to ask it at. `over`
   is the unknown operand its completion depends on, `op` names the operation ("JSON.parse"), `n` is how many
   completions the machine declares feasible. Returns the COMPLETION this flow takes, ORed with 0x100 when a
   sibling was prepared to carry the rest — the same protocol solver_decide uses, because it is the same fork.
   N IS NOT TWO, AND IT COSTS NOTHING TO SAY SO. "Which of N completions" is asked as the elimination sequence
   "is it c0? is it c1? …" — N-1 two-armed questions, each keyed by the COMPLETION it is about, each recorded
   as one ordinary boolean slot, each forking ONE sibling. So an N-way outcome needs no N-way vector slot, no
   sibling queue and no second frame from the step driver's one clone; the chain is drawn lazily, one link per
   time the scheduler picks the sibling that carries the remainder. The walk is at solver_outcome and states
   why the order it asks in is forced rather than chosen.
   AND A COMPLETION IS KEYED BY ITS NUMBER, SO WIDENING A MACHINE IS SAFE AT THE END AND A MIGRATION IN THE
   MIDDLE. The numbering is fixed at the machine's own definition, which is exactly what makes a completion
   mean the same thing in every session — and the frontier is NEVER RESET, so a parked flow holds recorded
   arms keyed by the numbers that machine declared on the day that flow parked. APPENDING a completion
   appends a QUESTION: every existing boolean replays unchanged and the new one forks fresh. INSERTING one
   shifts every number above it, so a resumed flow's recorded arms answer questions they were never about —
   silently, with every arm still in range and every assert satisfied, which is an index naming a thing only
   while the set is fixed, with the set fixed by a DEFINITION a diff can move. So a new completion goes LAST,
   and one that cannot is a migration and not a widening. RETIREMENT: this record goes when a completion is
   keyed by a name its machine spells rather than by its position, because an insert is then
   indistinguishable from an append and there is nothing left to get wrong.
   AND MIGRATION-SAFE IS NOT A LICENCE TO WIDEN, WHICH IS THE READING THE PARAGRAPH ABOVE INVITES AND HAS TO
   REFUSE. Safety here is a claim about the RECORDING and says nothing whatever about whether a machine
   SHOULD gain that completion. A machine's completions are the outcomes of ONE algorithm at ONE moment, so
   an arm asked by a DIFFERENT algorithm at a different moment is one fork answering two questions — the
   defect a second predicate over one operand exists to avoid — and appending it is migration-safe while
   being wrong. A lane caught this one arm short of landing: a safe-method arm welded onto a fork whose
   three completions are the outcomes of an XHR open() step, to answer a question the fetch algorithm
   asks at a later moment in a different machine. So ask WHOSE STEP the new arm is before asking where in
   the order it goes, and if no standard takes that step the answer is not a position in this machine.
   The section numbers are deliberately absent: they belong at the sites that IMPLEMENT those steps, and
   a cross-standard number dropped into a solver header re-anchors every quotation beneath it.
   `real` IS THE ASKING MACHINE'S DECLARATION, AND IT IS THE OUTCOME SEAM'S ANSWER TO WHAT decide_real_arm
   COMPUTES FOR A BRANCH — "which completion does a session carrying real values reach". It is a PARAMETER for
   the same reason `nonforking` above is: the answer belongs to the site and to no two sites alike, and this
   seam holds the operand and the operation's NAME but never its semantics, so anything it derived would be a
   recognizer over that name. JS_OUTCOME_REAL_UNSTATED (quickjs.h) is the machine's positive "I cannot say" and
   is what every ask site passes until it states one; the seam maps it onto the same "nothing observed says"
   a branch over an example-free value produces, so both arms run and neither is marked forced.
   THE FORKED BIT IS FOR THE STEP DRIVER, WHICH IS THE ONLY THING THAT CAN CONSUME IT FOR A C BUILTIN. A plain
   C body is already inside its activation when it asks and has no machine state for the other arm to be
   snapshotted at, so a fork from one crashes at the seam naming the operation — and what that names is the
   DECLARATION to build: JS_CFUNC_STEP_DEF, with the ask moved into the machine's own step_fork_run. */
int  solver_outcome_at(JSContext *ctx, JSValueConst over, const char *op, int n, int real,
                       const char *site);
#define solver_outcome(ctx, over, op, n, real) \
    solver_outcome_at((ctx), (over), (op), (n), (real), SOLVER_SITE_HERE)
/* The completion of `op` over `over` that the running flow's constraint has already settled (an earlier
   solver_outcome over the same operand and operation, by any asker), or -1 when none is settled, there is no
   running flow, or the operand has no identity. A read: it forks nothing, consumes no slot and records
   nothing, so a caller with no resume point may ask it. */
int  solver_outcome_settled(JSValueConst over, const char *op, int n);

/* Take the decision vector out of a fork blob (ownership transfers; blob struct freed). For the replay fork. */

/* The scheduler brackets each flow run: enter loads the flow's decision vector as the replay source (cursor 0);
   leave clears the running-flow state. */
void decide_enter(JSContext *ctx, Flow *f);
void decide_leave(JSContext *ctx);

/* WHAT THIS FLOW HAS ALREADY DECIDED ABOUT THIS PREDICATE — 1 true, 0 false, -1 not decided.
 *
 * ASKED BY VALUE, and that is the whole point of the seam. The path constraint is keyed by a string this file
 * builds from the value (decide_key: the IDENTITY of the value the branch tests — and a comparison result's
 * identity already carries its operator and both its operands, so there is no second rule for comparisons).
 * A component that wanted the same answer could rebuild that string — and then the key FORMAT would live in
 * two places, which is the second copy that is always subtly wrong the first time one of them changes. It
 * hands over the VALUE instead and this file keys it, so there is exactly one speller of the key.
 * -1 also answers for a value whose identity this engine cannot spell, which is the sound answer: nothing is
 * decided from it and every branch over it keeps both arms.
 *
 * WHY A BROWSER COMPONENT NEEDS IT AT ALL: a C read cannot fork. HTML §8.1.7.3 step 3 asks whether a document
 * is hidden while the page's `if (document.hidden)` over the SAME source is a fork — so the engine's read must
 * CONCRETIZE ON THE PIN (CLAUDE.md), taking the arm this flow already committed to rather than answering with
 * a modelled default the forked arm contradicts. -1 means the flow has committed to neither, and the caller
 * falls back to the concolic's own example, which is the modelled UA answer. */
int  decide_value_arm(JSValueConst cond);

/* Decisions taken on THIS run so far (the replay/extend cursor) — the scheduler reads it to know how far a
   re-run got before forking. */
int  decide_cursor(void);

/* WHAT IS GROWING THE FRONTIER — the most-forked key, its hits, the total number of forks and how many
   distinct sites have produced one. A frontier that grows without stopping is growing at ONE place, and every
   counter in the progress stream says only that it is growing: `flows` climbing while `live` stays flat says
   the shape is a CHAIN and still not where the chain is. This is where.
   IT IS EVERY FORK AND NOT EVERY PREDICATE, which is a correction rather than a widening: a sibling minted
   over a VALUE THAT ARRIVED (decide_fork_same_path) is a member of the frontier and asked no question, so it
   was in neither the total nor the rows while the total was the number a reader subtracts to account for where
   the frontier's members came from. Each such mechanism has its OWN row, named for what it is — a peer's
   answer, a message from one arm of a sender's branch, a drive of a function the page never called are three
   different things and one row for all three describes none of them — and never a fabricated predicate key,
   which would merge with a real one the moment a predicate spelled the same way.
   THE THREE ARE COUNTED IN SEPARATE TABLES AND RENDERED IN ONE OBJECT, because only one of them is not a
   page's to enlarge: a mechanism row is prose written at a call site in this tree, so that population is
   enumerable where it is authored and is counted EXACTLY, while a constraint key is the document's and is what
   a fixed census must choose among. Sharing one table would spend its scarce slots on rows that were never at
   risk and would let the heaviest mechanism — one that fires on every orphan drive outweighs every individual
   branch beneath it — evict the predicates the census exists to name. A consumer that wants "which PREDICATE"
   rather than "which fork site" partitions the object by the same rule fork_key_count asserts: a constraint
   key opens on concolic_ident_compose's decimal length prefix, a mechanism row on `(`, an UNNAMED FORK SITE on
   the `~` this file writes in front of it, and the census's own bound members on `_`. THE OVERFLOW ROWS ARE
   MATCHED BY NAME BEFORE THAT TEST AND NEVER BY IT — they are prose, so they open on `(` exactly as a
   mechanism does, and they are the opposite kind of thing: a mechanism row NAMES a site this tree wrote, an
   overflow row is the mass of the sites its table CANNOT name. Splitting on the byte first and subtracting
   after files the largest thing in the object under the population that is exact by construction, which is the
   argmax reading inverted rather than approximated.

   AND THE THIRD POPULATION IS EVERY FORK THAT ASKED NOTHING THIS ENGINE COULD SPELL, WHICH USED TO BE ONE ROW.
   BOTH key spellers answer NULL for a value whose identity concolic.c cannot spell — decide_key at a bytecode
   branch and outcome_key at a native operation's completion — and every route to that NULL bottoms out in one
   classification: an Object or a Symbol operand THAT NO REGISTRY NAMES, whose only name would be its ADDRESS —
   which does not survive the park a resumed flow replays through — after which concolic_ident_compose makes
   everything derived from it unspellable too. An INTRINSIC is not in that population: it is a singleton of its
   realm, so JS_IntrinsicName names it by the slot it occupies and a branch over it composes a real key. What
   is left here is the PAGE-CREATED object, which needs its creation site AND the creating flow's count of
   prior creations there. Such a branch, and such an outcome walk, keeps BOTH arms and records no constraint;
   its replay slot is keyed by its code site (decide.c's dec_site_hash). One hand-written row for all of it
   would name an action with no object, in the one table whose whole job is to say WHERE, and it can be the
   largest thing in the object.
   ITS KEY IS THE VALUE'S OWN DISPLAY SHAPE AND IT ANSWERS "WHERE", NEVER "WHAT". A shape is always present
   (the mint copies `{}` for a value handed none), it is composed from PROGRAM FACTS and carries no address —
   so it names the same thing on the flow that minted it, on the flow that resumes it from the cold tier and in
   the next session, which is the property an ordinal over a mutable set and a raw pc both lack — and it
   renders `?` at exactly the operand whose identity went absent, so a row merges precisely what this engine
   cannot tell apart. It is NEVER a constraint key: filing a shape there would let one flow's `a[x]` decide
   another flow's `b[x]`, and concolic.c prices that in one line beside the field itself: "Absence costs
   forks; a wrong identity costs the arm." The replay slot is keyed by the branch's code site and this shape
   together, which claims no predicate: it records which arm the schedule took at a code location.
   READING IT: these rows are floors on their own admitted table, with their own overflow row and their own
   bound, because Space-Saving's guarantee is about the table that did the evicting and one number over two
   tables would answer each table's question with the other's fact. A large site row is a statement about which
   EXPRESSION FORM the frontier is growing at — a dynamic key read on an ordinary object, a derivation over
   one, a comparison between two — and never about which branch: two textually different branches over the
   same expression form are ONE row here, by construction and on purpose.
   READ THE COUNTS AS ARRIVALS, NOT AS PRODUCTION. Each row is how many flows REACHED that site, and every
   fork upstream doubles what reaches everything below it, so a program with k independent gates in sequence
   produces rows in a geometric series and the LAST site in program order is always the largest. A biggest row
   is therefore read as the BOTTOM OF A CASCADE and not as one hot predicate — anything done to that site
   leaves the series that feeds it untouched. (A percentage measured on some past run used to stand here as the
   worked example. It was status: it named a fixture and a revision it did not carry, so it stayed quotable
   long after it stopped being true of any tree, and the shape above is the whole of what it was teaching.)

   AND THAT SENTENCE IS WHY ADMISSION CANNOT BE BY ARRIVAL, which is a property of the table and not of any
   run. The largest row is the LAST site in program order; latest and largest are therefore the same end of the
   program, so a fixed table that claims its rows FIRST-COME is structurally likeliest to exclude exactly the
   row it exists to name — and it excludes it into a bucket rendered in the same object under the same shape as
   a real key, so a consumer taking the argmax hands back a NON-SITE as its answer to "which predicate is
   growing the frontier". Which keys a fixed census RETAINS is the question, and it is a known one outside this
   file: the table is Space-Saving, the argument against Misra-Gries is at the rows' declaration, and growing
   the table until some fixture stops overflowing is not a candidate at all because it fixes one document and
   no other.
   A ROW PUBLISHES A FLOOR, SO THE CENSUS UNDERSTATES AND NEVER INVENTS. A predicate row's count is the hits it
   can prove are its own; the mass it inherited from whatever it displaced is published once, summed, as a row
   of its own. Those still partition the counters, so the rows still sum to the total, and each of the three
   readings a consumer can take off them is exact rather than approximate: that row ABSENT means no eviction
   ever happened and no site was excluded; that row LEADING means more mass is unattributable than the
   best-proven site can claim, so the table has not answered and the argmax is not worth quoting; and below
   that, it is the bound on how far any one named row understates.
   WHAT THE CENSUS CANNOT SAY IS WHICH KEYS ARE MISSING, SO IT SAYS HOW BIG A MISSING ONE CAN BE. An evicted
   site and a site the document never reached are both ABSENT from this object and no arrangement of these rows
   tells them apart. A count of ZERO is not a third state and cannot occur: a row is claimed BY an arrival and
   only grows, so absence is this table's only way of saying "not seen". What separates the two absences is the
   LIGHTEST resident count — Space-Saving's guarantee is that a key the table is NOT holding has taken at most
   that many, so a key below it may have been evicted while a key above it cannot have been — and it is emitted
   beside the rows as a MEMBER of the object rather than a row of it, under a name opening on `_` that neither
   namespace can spell, because it is a bound on hits and not a count of them and must never join the total.
   IT RIDES EVERY OBJECT THAT HAS ROWS, AND ITS VALUE CARRIES THE STATE RATHER THAN ITS PRESENCE. Nothing is
   excluded until an eviction happens and an eviction leaves an error no later eviction can clear, so a spill
   of zero IS "every key ever seen is resident" and the bound is then exactly ZERO — a reading, not a sentinel,
   and the tight answer rather than the algorithm's loose one. A member that came and went could not be told
   from one a producer PREDATING IT never wrote, and a stale census would be partitioned happily with its old
   overflow bucket — prose, opening on `(` — filed among the mechanism rows as the largest site this tree
   names. Above zero it answers the question the summed spill structurally cannot: whether the excluded mass is ONE hot predicate
   that fell out of the table or a long tail, which decide_fork_json's own note calls two readings with
   opposite fixes. When the bound is below the largest named predicate's published floor, no excluded site can
   outrank that row and the argmax is safe to quote WHATEVER the spill is — which is a stronger statement than
   "the named rows are a floor", and it is not derivable from the rows.
   WHAT IS STILL NOT EMITTED is each row's own inherited error, which would bound one row's understatement
   tightly instead of by the whole spill. It has no reader and would need a shape change (`key -> [floor,
   err]`) that a reader's finite-number assert and a generic rendering both refuse, so it lands with a reader of
   it or not at all; a field written for nobody is the same broken contract as a
   field read from nobody.
   It is keyed by the CONSTRAINT key rather than a file:line because that is what a predicate IS here — two
   forks at one source and operation are one predicate however many call sites spell it, and a chain (a source
   whose operation string carries a position) shows as `distinct` climbing with `total`, which distinguishes
   the two shapes on its own. A SITE row is keyed by the shape for the same reason and not a weaker one: a
   file:line would name a place in THIS TREE, and every fork in that population passes through the same two
   lines of this file, so it would answer the question with a constant.
   THE TABLE RENDERS ITSELF, as one JSON object of key→hits plus the two `_`-named bound members above, one per
   admitted table (written at the end of `b`; 0 when `b` was lost) — see the composer for why the
   escaping belongs here and for why it rides solver/result.c's document as `_forkAt` rather than a host's
   printf. The indexed accessor this replaces had exactly ONE caller, in `run_scheduler`, which the production
   ABI never enters. */
/* A predicate fork taken in a driven orphan's flow (flow.h's `orphan`, which a fork inherits) is filed under its
   constraint key with this one length-prefixed field appended, so a row says which population forked it and a
   reader can tell the page's own arms from orphan drives over the same predicate. */
#define DECIDE_FORK_ORPHAN_FIELD "13:driven orphan"
int decide_fork_json(JsonBuf *b);
long  decide_fork_total(void);

/* THE REPLAY LEDGER — WHAT A REPLAY DID WITH THE PATH IT WAS HANDED. §Time-travel-resume's claim is that a
 * parked flow resumes as "the same execution continued, byte-identical", and its razor is that a resume which
 * "drops, starves, skips, reorders, or forgets ANY flow" is a CAP. This engine ASSERTS that at the branch —
 * decide.c's dec_replay consumes a recorded arm only when the branch's constraint key equals the key recorded
 * beside it — and until these three rows it could state NOTHING about the OUTCOME. dec_leave_path had one call
 * site and no counter, so a session that rebuilt N flows and abandoned its recorded path at the first branch of
 * every one of them published `resumed`/`resumedSegs`/`resumedFlows`/`resumedCands` IDENTICAL to a session that
 * replayed every arm. Those four say what the DOCUMENT HELD; these three say what the REPLAY DID WITH IT.
 *
 * SCOPE: every slot a replay consumes carries a question a later run can re-ask — a predicate's hash, or for
 * a branch with no spellable question its code site and subject shape (decide.c's dec_site_hash), and
 * dec_append refuses a slot with neither. The one population a hit can miscount is decide.c's site-slot
 * residual: one code site with one subject shape met in swapped order across occurrences agrees with itself.
 * That is the one property of this ledger that cannot be checked off the emitted numbers.
 * KIND: all three are LIFETIME COUNTS over the SESSION, released with it (decide_free), monotone within one,
 * and therefore differenceable between two samples of ONE session — unlike the `stepUnits` GAUGE beside them
 * in the same census, which states who is standing in an arm at the instant it is taken.
 * UNIT: `hits` and `left_arms` are ARMS (decision-vector slots). `left` is EVENTS — one per divergence,
 * whatever it abandoned. THE MIDDLE ONE IS THE TRAP and it is the `svcMax` shape: a name built from a verb
 * reads as a count of arms, and the accessor increments once per CALL of dec_leave_path. Read the accessor.
 * ACCESSOR: plain reads of three statics; no division, no derivation, nothing behind the names.
 * IDENTITY, checkable off the emitted numbers and asserted where all three are in one hand
 * (solver/result.c's composer): `left_arms >= left` AND `(left == 0) == (left_arms == 0)`. Both come from
 * dec_leave_path's own precondition `g_c < dec_total()`, which makes every divergence abandon at least one arm;
 * they are two clauses and not one because `left_arms >= left` alone permits `left == 0` beside a non-zero sum.
 *
 * NAMED RESIDUAL — THE POPULATION IS EVERY REPLAY THIS SESSION PERFORMED, AND THESE ROWS DO NOT SAY WHICH.
 * WHAT IS NOT COVERED: three mechanisms replay recorded arms and all three land in one number here — a
 * COLD-RESUMED flow replaying its whole path from cursor 0 (decide_blob_new); a BRANCH-FORK sibling replaying
 * the single arm dec_seg_arm appended above its cursor (decide_fork_blob asserts `cursor == dec_total()`, so
 * there is exactly one arm above it); and a VALUE-FORK sibling of a MID-REPLAY parent, which
 * decide_fork_same_path hands the parent's whole remaining tail and which this header's own contract says may
 * legitimately diverge when a peer answers differently today. The first and the third can abandon tails of the
 * SAME MAGNITUDE, so reading the numbers harder does not separate them and this residual is not closable by a
 * consumer. What the rows CAN say on their own is one thing and it is exact: `resumed: 0` beside `left > 0`
 * is siblings, because that row states this session was handed no residue at all.
 * WHAT THE NEXT DIFF BUILDS: an ORIGIN field on decide.c's DecideBlob, written at the one site that mints a
 * cold rebuild (decide_blob_new), carried across decide_suspend so a flow that parks mid-replay does not
 * launder it, and inherited by decide_fork_same_path (whose sibling really is replaying the cold flow's tail)
 * but NOT by decide_fork_blob (whose sibling stands at the end of the vector) — with these three rows split
 * per origin. It is plumbing across four blob sites, which is why it is named here rather than guessed at.
 * HOW ITS ABSENCE WOULD SHOW: a session reporting `resumed: 1` with a large `replayLeftArms` that is in fact a
 * peer's answer having moved — a correct and expected divergence — read as the cold tier having lost a path,
 * or the same numbers read the other way and a real loss excused as a moved peer. */
void decide_replay_stats(long *hits, long *left, long *left_arms);
/* The delivery half of the replay ledger, lifetime counts: `consumed` is ARMS a candidate consumed without asking
   because each slot was over a source it delivers, `contradicted` is EVENTS where the next recorded question still
   disagreed after such a consumption, each pruning its candidate (engine.h's `cands_contradicted` counts the
   retirements that follow). Neither moves `left`: a consumption is not a divergence and a prune leaves nothing
   exploring. */
void decide_delivery_stats(long *consumed, long *contradicted);

/* FORKS TAKEN OVER A SUBJECT THIS FLOW HAD ALREADY DETERMINED, beside the total they are a part of — an
 * OBSERVATION landed before the refusal it is the precondition for, because §Testing requires a prediction to
 * state its own reachability witness and a guard whose population is empty is the stub §NO-STUBS forbids.
 * WHAT IT IS ABOUT, AND WHY IT IS NOT ALREADY ZERO BY CONSTRUCTION. §Solver-half's CONCRETIZE-ON-PIN says a
 * source this flow's own equality proved reads back as the REAL value, so a later branch on it "is decided by
 * RUNNING the real predicate on a real string and does not fork at all". That is true of the two MINT arms,
 * which hand back a bare primitive: such a condition never reaches a branch hook. It is NOT true of a source
 * the page MATERIALISED BEFORE its gate — `concolic_example` asks the same chain and leaves the record intact,
 * so `var role = q("role"); if (role === "admin") …` still holds a concolic afterwards, and a SECOND predicate
 * over it arrives at the hook with a subject whose value this flow has PROVED. Its domain is a singleton, so
 * one of the two arms is a world the run itself contradicted, and §Solver-half's feasible refinement says a
 * contradicted branch is PRUNED rather than explored.
 * KIND: a LIFETIME COUNT over the SESSION, released with it, monotone within one, differenceable between two
 * samples of ONE session. UNIT: EVENTS — forks taken, not opportunities, because the raise is gated on
 * decide_arm's own `forked` answer.
 * IDENTITY, checkable off the emitted numbers: `over_pinned <= total`. BOTH IN ONE CALL for
 * decide_replay_stats' reason exactly — that containment is an assertion about ONE MOMENT, and a caller
 * joining this with `decide_fork_total()` by hand could read the numerator after a fork and the denominator
 * before it and publish a fraction above 1 that no instant of this session held. The total here is the SAME
 * answer that getter gives and never a second one.
 * WHAT IT CANNOT SAY, STATED SO IT IS NOT INFERRED: it is a count of forks whose subject was pinned and NOT a
 * count of worlds the run contradicted. A fork's two arms are over the PREDICATE, and a pinned subject makes
 * at most one of them feasible — but which, and whether the engine then eliminated the other some other way,
 * is not in this number. It is a POPULATION SIZE for the refusal, which is what it was landed to be. */
void decide_fork_pinned_stats(long *total, long *over_pinned);

/* WHICH ARMS A FORK MINTED THAT THIS SESSION'S OWN OBSERVATION DID NOT PICK. Lifetime counts over the session,
 * in forks: `observed` branch forks had one arm the session's observation took (the other is marked forced),
 * `unobserved` branch forks had none (both arms chosen, neither marked), and `mechanism` forks are the
 * predicate-free ones (a peer's answer, a declined request, an orphan drive, a close request), whose arm each
 * mechanism marks itself. `observed + unobserved + mechanism == total`, asserted here, in one call so the
 * identity holds of one moment. */
void decide_fork_observation_stats(long *total, long *observed, long *unobserved, long *mechanism);

/* WHAT A NAME BOUGHT — the ASK and the OUTCOME of decide_arm's FIRST arm, which is the one of its three that
 * had no row at all.
 *
 * WHAT THEY ARE FOR. Every decision this file reaches over a question it can SPELL is answered exactly one of
 * three ways: REFINED out of this flow's own constraint (a decided key or a type facet; no slot is consumed,
 * no member is minted, nothing is explored twice), REPLAYED from a recorded slot (`replayHits`), or NEW (a fork,
 * counted per predicate by the `_forkAt` census, or dec_answer_here's declared answer). The last two were
 * published and the FIRST was counted nowhere, so the question every naming diff in this engine exists to move
 * — how much did giving this operand an identity collapse — had no reading on any document. fork_site_name's
 * banner states the converse falsifier it can offer without these rows and states why it is not enough: a named
 * repeat is REFINED and not REPLAYED, so `replayHits` moves by ONE per collapsed fork whatever the repeat count
 * is, while the re-asks the name actually paid for are this pair's numerator.
 *
 * `asked` IS A REACHABILITY WITNESS AND NOT A SECOND OUTCOME, on the idiom flow.h's FlowKeyChecks states for its
 * `armed` row. `refined` at 0 has two readings and they take OPPOSITE work: no branch was
 * ever re-asked inside one flow's constraint, or NO SPELLABLE QUESTION WAS REACHED AT ALL. The second is not
 * the exotic case — it is the state fork_site_name's residual is entirely about, and the population it measures
 * was 26.9-37.2% of all forks on the one real document anybody has pooled — so a bare `refined` would read as a
 * finding about refinement on exactly the runs where it is a finding about SPELLING.
 *
 * KIND: both are LIFETIME COUNTS over the SESSION, released with it (decide_free), monotone within one, and
 * therefore differenceable between two samples of ONE session.
 * UNIT: both are DECISIONS — one per call of decide_arm that reached the constraint lookup with a key. Neither
 * is arms and neither is members: a refinement consumes no slot and mints no flow, which is the whole point of
 * it, so this pair may not be read against `replayHits` as if the two were the same unit of anything except
 * DECISIONS, which they are.
 * ACCESSOR: plain reads of two statics; no division, no derivation, nothing behind the names.
 * IDENTITY, checkable off the emitted numbers and asserted where both are in one hand (solver/result.c's
 * composer): `refined <= asked`. It comes from the increments being one line apart on the same `key` test, so a
 * break is a second writer of either counter rather than a sampling artifact.
 * SCOPE: counted at decide_arm and NOWHERE ELSE, which is a statement about concolic_branch_decided's OTHER
 * callers and is handed over as a derivation rather than as a figure, because the figure moves:
 * `git grep -nE 'concolic_branch_decided[[:space:]]*\(' -- '*.c' '*.h'` names every one. At the revision this
 * landed there were THREE, of which exactly one is a DECISION — decide_value_arm and outcome_settle READ the
 * constraint, and a read is not a decision and must not consume a slot, so a counter inside that function would
 * count a population most of which decided nothing. That is the one property of this pair a reader cannot check
 * off the emitted numbers.
 *
 * NAMED RESIDUAL — WHAT IS NOT COVERED: WHICH predicate was refined. `asked` and `refined` are session totals,
 * so a document whose `branchRefined` is large says that naming paid and not WHERE, while the `_forkAt` census
 * beside them says exactly where a fork happened, per predicate and per unnamed site. A run in which one named
 * operand collapses a thousand repeats and a second re-forks at every reach reads identically to one in which
 * both half-collapse. WHAT THE NEXT DIFF BUILDS: a refinement count per constraint key, filed through
 * fork_key_count's own Space-Saving table under a THIRD namespace byte (the two it already partitions are
 * asserted at that function), so the row that grew and the row that stopped growing are the same key read in
 * two columns. HOW ITS ABSENCE SHOWS: a `branchRefined` that rises while one `_forkAt` predicate row rises with
 * it, which is a name working for most of its reaches and unrefined at one call site, read as a name working.
 */
void decide_refine_stats(long *asked, long *refined);

/* THE SIBLING'S DECISION STATE AT A FORK THAT TOOK NO ARM — and the arm-taking fork above is the special case,
 * not this one. A flow forks over a VALUE as well as over a predicate: a peer document's state IS its flows, so
 * one cross-instance read has N true answers and the asking flow explores one arm per DISTINCT ANSWER
 * (engine.c's flow_answer_fork). Nothing about that is a branch — the asking program asked no question it could
 * have answered two ways, so there is no slot to record and the sibling's path is its parent's, unchanged.
 * It freezes the running head exactly as the branch fork does, so both flows stand on ONE shared immutable
 * prefix and neither pays for the other's, and it hands back a blob at the parent's CURRENT cursor rather than
 * at the end of the vector: a flow may fork here mid-replay (a cold-resumed flow re-reaching the read), and a
 * sibling given the end would skip every arm its parent still had to consume.
 * The answer is not in the vector, since the arms are what the flow decided; the flow's commitment rows carry
 * it. A flow that takes a peer's answer pushes a received row for the answering world (engine.c's
 * answer_commit_taken), flow_answer_fork's parent forecloses the world its arm took, and a delivery-time fork's
 * arm pushes its own row. The rows park as 'r' records, cold_resume re-installs them, and a replay's re-ask is
 * admitted through deliver_admits over them, so a resumed arm re-takes its own timeline and refuses its
 * siblings'. The gap is a peer whose session ended too, whose new timelines are independent of every carried
 * row: flow_answer_fork's residual. An outcome's completions are another kind: numbered by the machine at its
 * definition, they are N-1 ordinary boolean arms, and a completion this engine numbers itself is asked through
 * decide_completion; a peer's answers are a set only the peer knows, with no index a slot could hold.
 *
 * `why` names the mechanism (the answer fork, its standby, the delivery-time fork, the source cut): the census row
 * is the frontier's provenance (decide_fork_at), and it is prose rather than a predicate key, since there is no
 * question here for a replay to re-ask. Borrowed: the row copies it. A fork over a value this flow can name and
 * whose sibling parks (an orphan seed) is recorded instead, through decide_fork_arrival. */
void *decide_fork_same_path(const char *why);

/* A fork over a completion this engine numbers itself: a two-armed choice whose arms are fixed by the caller's
 * algorithm (a declined request's waiting arm, a reply's success arm), recorded as one ordinary slot keyed by
 * `why`, the mechanism's name. Returns the arm this flow takes. On a replay that recorded the slot it is the
 * recorded arm and `*sib_blob` is NULL: the flow takes that arm itself and mints nothing. Otherwise this flow
 * takes 0 and `*sib_blob` is the sibling's decision state, standing past the slot with arm 1, for the caller to
 * assemble that arm with. A completion with three arms is asked as two of these, in a fixed order. The sibling
 * and this flow then park on different recipes, which decide_fork_same_path cannot give them. */
int decide_completion(const char *why, void **sib_blob);
/* decide_completion for a host arrival (a refusal) the caller holds while decide_completion_ahead answers 1: a
   replaying flow takes such an arrival only where its record took it, so the record is never left here. */
int decide_completion_held(const char *why, void **sib_blob);
/* An arrival that forks nothing (a reply taken by the timeline) lands: one arrival slot keyed by `why` and
   `what`, consumed where the record holds it and appended past the record. The caller holds the arrival while
   decide_arrival_ahead answers 1, so the record is never left here, which is asserted. */
void decide_arrival_landed(const char *why, uint64_t what);
/* A fork over a value that arrived and that this flow can name (`what`, e.g. an orphan body's locator), recorded as
   decide_completion records a completion: one arrival slot keyed by `why` and `what`, this flow on arm 0 and the
   sibling standing past it on arm 1. A replay that recorded it returns the recorded arm with `*sib_blob` NULL and
   mints nothing, so a resumed parent does not re-mint the sibling its record already holds. */
int decide_fork_arrival(const char *why, uint64_t what, void **sib_blob);
/* The arm the running flow's recorded path holds for that arrival among the unlanded arrivals owed behind its cursor
   or standing at it, or -1 when it holds none there. A read: the slot is consumed by decide_fork_arrival or decide_arrival_taken. */
int decide_arrival_recorded(const char *why, uint64_t what);
/* Whether the running flow's recorded path still holds a slot for that arrival, owed behind its cursor or anywhere
   from the cursor to its end, whichever arm. A read. */
int decide_arrival_held(const char *why, uint64_t what);
/* The running flow is that fork's sibling here (a drive building the call its seed minted it for): consumes the
   recorded arm 1, or past its record writes arm 1 as its own slot. */
void decide_arrival_taken(const char *why, uint64_t what);
/* The running flow cannot follow its recorded path from the cursor on (its record holds an arrival arm this flow
   cannot take): it leaves the path there, counted as any divergence is. Requires a recorded slot at the cursor. */
void decide_leave_path(void);

/* THE SAME FREEZE WITH NO FRONTIER MEMBER BEHIND IT — for a caller that wants the running flow's PATH and is
 * not minting a flow to stand on it.
 * IT IS NOT A VARIANT OF THE CALL ABOVE, IT IS THE OTHER HALF OF WHAT THAT CALL DOES. decide_fork_same_path
 * freezes the head AND counts a fork, because §census defines the frontier's provenance as
 * `created = 1 + forks + candidates + joined documents + cold resumes` and every sibling it mints is a member
 * of that sum. A caller that takes the blob and creates NO flow makes that identity false by one — and the
 * comment on the count says exactly what a wrong term costs a reader: "a sum labelled with one of its terms is
 * a number that means whichever term the reader had in mind". The @S re-injection point is that caller: it
 * holds a path so that candidates SEEDED LATER can replay it, and those candidates are already counted as
 * candidates. Counting them again as forks would double them in the one identity that says where the frontier
 * came from.
 * Refcounting is identical — the returned blob carries the caller's reference on the frozen segment, released
 * with decide_blob_free — and so is the cursor. */
void *decide_freeze_path(void);

/* Swap the running decision state when the scheduler interleaves flows: suspend snapshots the evolving vector
   + cursor of the paused flow; resume restores them + re-binds the flow's fn. */
/* A NAME FOR WHAT THE RUNNING TIMELINE CREATES THAT A REPLAY OF ITS HISTORY RE-MINTS (solver/world.c's
   world_mint_doc). `identity` is a hash of the program's own decisions this flow has consumed so far (arrival
   slots excluded), the recipe prefix a cold resume replays; `ordinal` counts this flow's mints at that history,
   from 1. Two timelines that diverged at a branch name their creations apart; two that share those decisions (a
   replay, or the arms of a fork over a value that arrived, recorded or not) name the same creation alike.
   Requires a running flow. */
void  decide_history_name(uint64_t *identity, int *ordinal);
/* Whether the point at which the running flow's record took the completion `why` (decide_completion's key) is
   ahead of its cursor: the record takes it at a slot past the cursor, or holds no slot for it and has not been
   replayed to its end, its slots and then its parked coordinate (its recording parked before the arrival, so the
   arrival belongs past the record). One owed behind the cursor (passed over for a later question) is due, not
   ahead, and so is one with only slots over a source the running candidate delivers between the cursor and that
   point, which no question reaches.
   `lead` is the predicate the arrival's own step asks before its completion (JS_UNDEFINED for none): its slot,
   recorded first at the cursor, belongs to the arrival and does not stand before it. */
int   decide_completion_ahead(const char *why, JSValueConst lead);
/* The same question of an arrival this flow can name (`why` and `what`, decide_arrival_landed's key). */
int   decide_arrival_ahead(const char *why, uint64_t what);
/* The same question of that arrival's sibling arm alone (arm 1), the slot decide_arrival_taken consumes: a slot of
   the key on arm 0 is a take where this path stayed the forking parent, and stands before it. */
int   decide_arrival_taken_ahead(const char *why, uint64_t what);
void *decide_suspend(void);
void  decide_resume(void *blob, JSValueConst fn);
void  decide_blob_free(void *blob);

/* THE DECISION CHAIN IS THE ONE PART OF A SNAPSHOT WITH A CROSS-TIER IDENTITY, and these six entries are how
 * the cold tier reads and rebuilds it. Everything else a parked flow holds names its target by a LIVE HEAP
 * POINTER — the COW delta's slots, the suspended frame chain's bytecode and closed cells, the constraint's
 * segments — so none of it can cross a park, a session or an instance. The vector can, because it is not a
 * pointer at anything: it is the sequence of ARMS this flow took, and flow.h defines a flow as exactly that
 * ("its state is replay(baseline, decision vector)"). Everything else is REGENERATED by replaying it, which is
 * also what §Time-travel-resume asks for — a resumed flow re-derives its example values from CURRENT sources
 * while its own path comes from the snapshot.
 *
 * THAT CHOICE DISSOLVES THE HAZARD `qjs_begin` USED TO NAME. A serialized snapshot would have to write down
 * where a flow suspended INSIDE a step machine, and a stage index means whatever this build's stage constants
 * say — so a recipe carrying one silently resumes at a different step of the same algorithm the first time
 * those constants move. A replayed flow names no rest point at all: it re-enters the machine by running the
 * same code again, so there is no index to go stale.
 *
 * THE SEGMENTS ARE WHAT CROSSES, NOT THE FLATTENED VECTOR. A fork shares its parent's whole prefix (see the
 * chain's own comment above), so writing each flow's path out in full would multiply that sharing back out —
 * 16046 flows standing on an 8000-deep chain is 128 MB of text for 658 KiB of actual chain, the same quadratic
 * this file deleted from RAM, re-created on the way to disk and allocated at the exact moment RAM pressure
 * asked for relief. The cold tier therefore writes each SEGMENT once, names it by a park-local ordinal, and
 * gives each flow the ordinal it stands on; the rebuild is the mirror. */
const void *decide_blob_seg(const void *blob);          /* the segment a parked flow's decision state stands on */
const void *decide_seg_base(const void *seg);           /* …and the one below it (NULL at the bottom) */
int         decide_seg_arms(const void *seg, const signed char **arms);   /* its own arms; returns how many */
/* …AND WHICH QUESTION EACH OF THOSE ARMS ANSWERS — the same count, in the same order. IT CROSSES THE PARK, and
   that is the whole point rather than a completeness detail: the divergence this column exists to catch is the
   CROSS-SESSION one. A resumed flow replays at cursor 0 against today's code and today's replies (decide_blob_new
   below), so its question sequence is the one most likely to differ from the recorded run's, and a key that
   died at the park boundary could see everything except that. RAM-only, it would check a hot sibling's single
   replayed slot and nothing else — and nothing else would check the case the column is for. See decide.c's
   DecSeg for the width and for what a hash can and cannot promise. */
const uint32_t *decide_seg_keys(const void *seg);
/* …and whose value each question was over (concolic_root_sig), the same count in the same order. It crosses the
   park so a cold candidate consumes a slot over its own delivery as a hot one does. */
const uint32_t *decide_seg_roots(const void *seg);
/* Rebuild one frozen segment over `base`, holding ONE reference on it exactly as a freeze does. The returned
   segment carries the REBUILDER's reference; release it with decide_seg_release once every flow that stands on
   the park's chain has taken its own, so a segment nothing references is freed rather than leaked.
   `keys` IS REQUIRED AND IS NOT DEFAULTABLE: a segment rebuilt without one would hand every flow standing on it
   arms whose questions are unknown, and the replay check would have nothing to compare against — the exact
   §Offensive-programming shape where a consumer's default turns "the producer does not produce this" into a
   plausible datum. A document that cannot supply it is residue from a writer that predates the column. */
void       *decide_seg_new(void *base, const signed char *arms, const uint32_t *keys, const uint32_t *roots, int n);
void        decide_seg_release(void *seg);
/* THE SEGMENT'S NAME IN THE PARK DOCUMENT BEING WRITTEN — -1 until the pager assigns one, and the ordinal
   thereafter. It lives on the SEGMENT rather than in a table the pager keys by address because a park now runs
   more than once per session (a PARTIAL self-park writes a low-value tail and releases it, then writes another
   later), so between two of those runs a segment can be freed and its address handed to a segment on a
   different path — and a table would answer that one with the dead segment's ordinal, resuming a flow onto a
   path nothing ever took. The name dies with the segment instead. Set once per segment per document; the
   setter asserts both halves. */
long        decide_seg_park_id(const void *seg);
void        decide_seg_set_park_id(const void *seg, long id);
/* A resumed flow's decision state: the rebuilt chain, at CURSOR 0. It is a resume rather than an enter because
   the flow's arms are already recorded — it replays them from the top as it re-runs the document, and forks
   normally the moment the cursor reaches the end of what the recipe knew. */
void       *decide_blob_new(void *seg);
/* A from-baseline member's decision state answering a recipe's forced arms (solver/recipe.h's `Q` entries), the
   one `dec_blob` a flow that never ran may carry: decide_enter takes its answers, and a question the constraint,
   the facets and the vector leave open is answered from the `n` (key, arm) pairs before it forks, recorded as a
   slot as any decision is. Copies its arguments. */
void       *decide_blob_answering(const char *const *keys, const int *arms, int n);
/* Whether `blob` is decide_blob_answering's: answers on no chain, at cursor 0. */
int         decide_blob_answers_only(const void *blob);
/* How many of the running flow's recipe answers its run has not met: never asked, or asked and decided on the
   other arm (recipe.h's divergence rule). 0 for a flow with none. */
int         decide_answers_unmet(void);
/* How many recipe answers the parked decision state `blob` carries. */
int         decide_blob_answers(const void *blob);
/* The running flow's vector as a set of the questions its slots answer, each with the root signature
   (concolic_root_sig) of its lowest slot's subject: built in one pass over the vector, so a caller asking about
   every truth of the path pays for the path once. Owned by the caller (decide_asked_free); it reads nothing
   live, so it may outlive a switch. */
typedef struct DecideAsked DecideAsked;
DecideAsked *decide_running_asked_index(void);
/* Whether `ix` holds a slot answering the question `key`, and that slot's root signature through `roots`. */
int         decide_asked_in(const DecideAsked *ix, const char *key, uint32_t *roots);
void        decide_asked_free(DecideAsked *ix);
/* A parked flow's decision state beyond its chain: its cursor, the mint history it stands at (decide_history_name)
   and the arrival slots it owes, borrowed (cold.c's 'x' record writes them). decide_blob_at is the same-build
   rebuild of that state over `seg`, the owed slots copied; it asserts the cursor within the chain and each owed
   slot below it, ascending. */
void decide_blob_state(const void *blob, int *cursor, uint64_t *mint_h, int *mints, const int **owed, int *owed_n);
void *decide_blob_at(void *seg, int cursor, uint64_t mint_h, int mints, const int *owed, int owed_n);
/* A digest of a parked flow's whole decision state: every slot of its chain from the bottom (arm, question, root)
   and the state beyond it (cursor, mint history, owed arrivals). Equal for a member at its park and the member a
   same-build resume rebuilt from its records, since those carry each of these exactly. */
uint64_t decide_blob_digest(const void *blob);
/* …and of the running flow's live decision state, the digest decide_suspend's blob would have. */
uint64_t decide_running_digest(void);
/* The loaded flow's decision state moved onto `path` (a frozen path's blob, decide_freeze_path) at the loaded flow's
   cursor: an arm of a snapshot standing on the path a descendant of that snapshot's instant froze, replaying the
   descendant's arms from where the snapshot stood. The path's slots below the cursor are the loaded flow's own
   history (asserted). Counts no fork: the caller mints a candidate, counted as one. */
void       *decide_blob_on_path(const void *path);

/* HOW BIG ONE FLOW'S DECISION STATE IS — the slots in it and the bytes it holds. `blob` is a parked flow's; the
   running flow's state is live in decide.c and decide_live_stats answers for that one, so neither takes NULL.
   IT IS A SIZE AND NEVER A DISTANCE, and that is the whole of what a caller has to carry. `entries` is the
   length of the CHAIN — the whole recorded path, shared by pointer with every ancestor — so it is fixed from
   the instant a blob is built and is the DENOMINATOR of any question about progress. The blob's other number,
   its CURSOR, is where the flow standing on that chain has actually got to, and the two are furthest apart in
   exactly the case a reader most wants to ask about: decide_blob_new installs a whole recorded path under a
   cursor of 0, so a flow that has executed nothing reports the same `entries` as one that has replayed the
   path to its end. A row built out of this number and named for a distance therefore reads the same at every
   sample of a replay and cannot separate a flow the ordering is serving from one it has stopped reaching.
   THE PAIR IS THE POINT WHEREVER IT IS A SIZE THAT IS WANTED: `entries` is a property of the chain and `bytes`
   is what this flow itself owns, which is the blob and nothing else, so the two together are what says the
   sharing is real. The sentence that used to stand here — that a fork COPIES the parent's prefix, costing
   O(n) per flow and O(n^2) over the frontier — describes the flat per-flow vector this file's shared chain
   replaced, and it is deleted rather than corrected because the cost it names is the one the chain removed. */
void decide_blob_stats(const void *blob, long *entries, long *bytes);
/* The bytes one recorded decision takes in a recipe: a slot's question, arm and kind as the chain stores them. */
long decide_slot_bytes(void);

/* HOW FAR ALONG ITS OWN RECORDED PATH A PARKED FLOW HAS REPLAYED — the blob's CURSOR, which is the number the
 * accessor above deliberately is not and which nothing could reach until now.
 * WHY IT IS A SEPARATE ENTRY AND NOT A THIRD OUT-PARAMETER ON THAT ONE. The two answer questions of different
 * KIND over one structure, and a call site that took both from one accessor would be free to read either into
 * a variable named for the other — which is exactly what happened for the whole life of solver/flow.h's
 * `cand_dec_max`, a row fed from the LENGTH while its own contract called it "how far the best of them has
 * GOT". The length is a DENOMINATOR fixed from the instant the blob is built; this is a POSITION that moves as
 * the flow replays. Separate entries make the mistake a different call rather than a different argument.
 * IT IS THE PARKED HALF OF ONE QUANTITY AND decide_cursor IS THE LIVE HALF, which a caller ranking MEMBERS has
 * to know: `Flow.dec_blob` is NULL exactly while a flow is RUNNING (engine.c frees it at the switch-in), so a
 * term sourced from this alone reads a real position for every rival and ZERO for the incumbent. That failure
 * is not merely wrong, it is wrong in the direction that LOOKS LIKE A FIX WORKING — a comparator that
 * systematically under-reads whoever holds the thread makes the waiting tail appear to overtake it, which is
 * the outcome anyone building a distance term is hoping to see. A per-member reading therefore takes this for
 * a parked flow and decide_cursor for the running one, or it is a comparator over two different questions. */
int decide_blob_cursor(const void *blob);
void decide_live_stats(long *entries, long *bytes);

/* WHAT THE FROZEN DECISION CHAIN IS HOLDING — the fourth of the four chains built on cow.c's refcounted
   immutable segment, reported beside the other three because a per-flow allocation nobody released looks the
   same from any one of them and only the one that CLIMBS names which. A flow's own decision state is a POINTER
   at a segment now, so what used to be the frontier's largest per-flow row is here, counted once. */
void decide_chain_stats(long *segs, long *entries, long *bytes);

/* The frontier's decision state going down with the frontier — called by flow_registry_free, which is the one
   teardown every host already runs. Releases the running flow's chain reference and the single reusable head
   buffer, and asserts that no frozen segment outlived the flows that referenced it. */
void decide_free(void);

#endif
