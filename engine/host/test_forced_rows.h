/* The probe rows' shared half: the Probe record a document's rows fill, the readers those rows compute their
   answers with, the host state they read, and the registration that enters a document's rows into
   test_forced.c's table. A document's rows live in fixture/<doc>.c beside its page, fixture/<doc>.h. */
#ifndef ENGINE_HOST_TEST_FORCED_ROWS_H
#define ENGINE_HOST_TEST_FORCED_ROWS_H

/* Only the row API is declared here, and only what its declarations need is included: a document's rows file
   includes the engine headers it reads itself, so an engine header change recompiles the files that use it. */
#include "check.h"
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <math.h>
#include <limits.h>
#include <stdarg.h>
#include <stdio.h>
#include <string.h>
#include <stdlib.h>
#include <errno.h>
#include <fcntl.h>
#include <sys/mman.h>
#include <sys/stat.h>
#include <sys/resource.h>
#include <signal.h>
#include <sys/wait.h>
#include <unistd.h>


/* The witness marker this host states (solver/solve.h's class): every decimal digit, the first not zero. The
   witness is spelled here so a row's needle is one literal run (engine/probegate.mjs reads it). */
#define TF_WITNESS_MARKER "102345678976543"

#define TF_WITNESS "void(top.opener||top).postMessage(" TF_WITNESS_MARKER ",String.fromCharCode(42))"

/* …and the marker a fresh instance re-fires an earlier invocation's recipe under (SESS_REFIRE). */
#define TF_REFIRE_FRESH "400000000000004"

/* The (address, witness mark, provenance, drive mark) the zone was shown, deduplicated: the egress signals a request
   carries are on its pending line and not in the result document, so a row about them reads this. */
typedef struct { char *url, *pinned, *prov, *driven, *address; } TfSeenLine;

extern TfSeenLine *g_tf_seen;
extern int g_tf_seen_n, g_tf_seen_cap;
int tf_seen_line(const char *prefix, const char *pinned, const char *prov);
/* Whether a line for `prefix` carried the drive mark `driven` (PENDING_DRIVEN_YES or _NO): undriven and unpinned
   with an observed or derived provenance is the page's own act on its unforced run, which the egress default
   sends. */
int tf_seen_driven(const char *prefix, const char *driven);
int tf_seen_unforced(const char *prefix);
extern char **g_tf_content;
extern int g_tf_content_n, g_tf_content_cap;
int tf_seen_content(const char *address, const char *entry);

/* THIS FIXTURE'S OUTPUT IS A STREAM OF LINES, SO AN UNCAUGHT PAGE ERROR IS PRINTED WHERE IT HAPPENS.
 * solver/result.h states the rule; what makes this host the STREAM answer and not the DOCUMENT one is the same
 * sentence that already put `@S` on this stream: `@RESULT` runs after run_scheduler RETURNS, the exploring
 * session returns only once fixture_have_answers finds every row 1, and a row is 0 for as long as the
 * capability behind it is missing — so on exactly the runs where the document would explain something, it is
 * composed at every sample and printed never.
 *
 * WHAT THAT COST IS MEASURED AND IS THE REASON THIS FUNCTION EXISTS. A page's throw ends its <script>; HTML
 * §8.1.4.6 Runtime script errors' report-an-exception reports it and the parser goes on to the NEXT script,
 * which is spec-correct and is also the quietest possible way for this fixture to stop asserting. Every
 * endpoint the rest of that script would have emitted is simply absent, every probe row over them reads 0,
 * and a 0 row is indistinguishable from the capability behind it being unbuilt. That is three states behind
 * one answer — unbuilt, never reached, and reached-and-wrong — and keeping those apart is what this fixture's
 * whole design is for. It happened to the biggest script in this document: a throw a few statements in left
 * the four @S sinks it holds unreached, and the entire @S half of the report read 0 with nothing saying why.
 *
 * IT IS A PRINT AND NOT AN ASSERT, DELIBERATELY. §CLAUDE's offensive-programming rule names the one class of
 * error that is NOT a should-never-happen: a forced-exec flow THROWING on opaque or attacker input is the
 * exploration surface, and this document is run under forced multi-path execution where arms a browser would
 * never take are taken on purpose. This document also STAGES uncaught errors on purpose — a chunk whose top
 * level throws §4.13.4 "The CustomElementRegistry interface" step 2's SyntaxError for a name §4.13.3 "Core
 * concepts" refuses, and a `Promise.reject` nobody handles — and a DCHECK here would abort on the fixture's
 * own claims. What was wrong was never that the error happened; it was that nothing said so. */
/* AND IT NAMES *WHICH PROGRAM*, which is the half that made this line carry no information in the state it
 * spends every run in. This document STAGES uncaught errors on purpose, so the count is never zero — and a
 * reader with a message and a count alone cannot separate `staged only`, `staged plus a real one` and `a real
 * one only`. Three states behind one answer, in the very line written to end three states behind one answer.
 * THE KEY IS §8.1.4.6 "Runtime script errors"'s `filename` AND NEVER THE MESSAGE TEXT. A message is the
 * engine's own prose: `x-panel` breaking would raise the identical "not a valid custom element name" string
 * from the DOCUMENT's script, so any text-based classifier swallows exactly the regression it exists to
 * surface. An address is this fixture's own token — TF_CHUNKS mints it, no other program of this document can
 * produce it, and it is correct only because a queued script now carries the address its bytes came from.
 * `-` IS §8.1.4.6'S OWN ANSWER AND NOT A MISSING FIELD: every non-Error a page can throw carries no backtrace,
 * so there is no throw site to report. It is printed as a value rather than omitted, because a reader that
 * cannot see the difference between "thrown from nowhere nameable" and "this printer said nothing" is back to
 * the defect above one column over.
 *
 * IT IS A PRINT AND NOT AN ASSERT, DELIBERATELY. §CLAUDE's offensive-programming rule names the one class of
 * error that is NOT a should-never-happen: a forced-exec flow THROWING on opaque or attacker input is the
 * exploration surface, and this document is run under forced multi-path execution where arms a browser would
 * never take are taken on purpose. The staged errors are the other reason — a DCHECK here would abort on the
 * fixture's own claims — and they are ASSERTED elsewhere, by NODE_ALGOS rows over the result document, so the
 * declaration below suppresses nothing: it says which addresses are expected to appear, never that an absent
 * one is acceptable. */
/* AND WHAT A RETRACTION IS ON A STREAM — see solver/result.h. This host's output IS the lines it has already
 * printed, so there is no `@PAGEERR` to withdraw: the only operation an appended stream has is to APPEND, and
 * the correction is a second line naming the same pair. It is a DISTINCT TOKEN and not a field on the first
 * one, because a reader that has already consumed the report has to be able to match the correction to it by
 * the pair rather than to re-read a line it has passed. */
/* AND WHAT THE STREAM SAID, AS THIS FIXTURE'S OWN RECORD OF THE ROUTE IT DECLARED — because the DOCUMENT
 * cannot tell the four retraction states apart and the stream is where they differ. `pageErrors` and
 * `pageErrorsRetracted` are per MESSAGE and carry no count (solver/result.c says so at the composer: the
 * document is a console, and a console is a list of what went wrong), so `reported and never taken back`,
 * `reported twice and taken back once` and `reported, taken back, reported again` are ONE line in it. The two
 * EDGES are the per-pair half, and this host's output IS those lines — so counting them here is reading the
 * shipped path's own writes rather than instrumenting a second one.
 * IT COUNTS ONLY THE PAIRS THIS DOCUMENT STAGES, declared as a table, so a row that reads 0 means the stream
 * never announced that message at that edge — a measurement — and never that nobody asked. The token is the
 * fixture's own marker inside a message whose remainder is engine prose plus §8.1.4.6 "Runtime script errors"'
 * backtrace, so it is matched as a SUBSTRING; the match is on the MESSAGE and not the address because the
 * address is shared by every rejection this one chunk stages.
 * THE COUNTS ARE AGGREGATED OVER EVERY FLOW THAT RAN THE STATEMENT, which is what makes a row assert a RATIO
 * of the two edges rather than a literal 2. Forced multi-path execution runs the chunk in as many flows as
 * reach it, and how many that is is the scheduler's answer and never the fixture's — so `stands == 2` would be
 * a row about the frontier's shape, and `stands > retracted` is a row about the latch. */
/* …AND WHERE THE STANDING ONES WERE REPORTED FROM, which is the half a token cannot answer and the ONLY half
 * that can be asserted for a throw this document raises itself. `stands` says the stream announced the pair;
 * `stands_here` says how many of those announcements carried THIS DOCUMENT'S OWN ADDRESS as the throw site.
 * The two together are what let a row assert a document-raised error WITHOUT the address ever becoming a
 * staged token: a staged declaration over `https://x.test/p` would cover every statement of a
 * two-thousand-statement program, which the printer's own paragraph below refuses and rightly.
 * IT IS A COUNT AND NOT A FLAG, so the row can say `stands_here == stands` — every announcement came from
 * here — rather than `at least one did`, which is true the moment one flow gets it right and says nothing
 * about the rest. It is meaningful for every token: for a chunk-staged one it reads 0, correctly, because a
 * chunk's throw site is the chunk's address. */
/* `first` is the ordinal, among every standing announcement of any staged token, of this token's first one (0:
   never announced), so a row can read which of two throws the stream reached first. */
typedef struct { const char *tok; int stands; int retracted; int stands_here; int first; } TfErrEdges;

extern TfErrEdges g_tf_err_edges[];
const TfErrEdges *tf_err_edges(const char *tok);

/* ─── THE PROBE TABLE, AND THE RUN'S COMPLETION MOMENT ────────────────────────────────────────────────────
 * THE VERDICT AND THE MOMENT ARE ONE FUNCTION OF ONE STRING, which is why the table lives here rather than at
 * the end of main. The fixture's job is to DEMONSTRATE its document, so it is finished when every statement
 * that document makes has been answered in the result document — a statement about EMITTED OUTPUT, which is the
 * only kind §NO BOUNDS permits. It is not a step, time, flow or no-progress count, and it does not claim the
 * frontier was finite: this document's opaque-length walk makes every length a world, so the residue that
 * remains when the moment arrives is real and unbounded, and the run reports over what it has.
 * WITHOUT IT NO NATIVE RUN OF THIS FIXTURE HAD EVER FINISHED. Both documents' frontiers are unbounded, the
 * harness's completion condition was that they DRAIN, and so `node engine/build.mjs native min` — described in
 * build.mjs as the fast per-change memory gate — was killed by its own backstop at fifteen minutes with the
 * probe table never printed once. Every row below had therefore never been observed by anybody.
 *
 * WHICH DOCUMENT CARRIES A PROBE IS READ OFF THE DOCUMENT, never declared beside it, which is where it went
 * wrong. The field was a hand-written `docs` value (FULL / BOTH / MIN) and the table's own rule was that "a
 * probe whose statement is NOT in that document must be 0 here, or the gate asserts a fact about a program that
 * never ran". SIX ROWS BROKE IT: `s-evalc` (`state.note`), `json-fork`, `xdoc-read`, `xdoc-job`, `timer-order`
 * and `iframe-nav` were declared as both documents' while their statements are in the full one alone — so the
 * minimal gate was UNSATISFIABLE by construction, which no amount of running it could have revealed while it
 * could not finish. A hand-kept copy of a fact the document already states is the defect; the fix is to stop
 * keeping the copy.
 * SO A ROW CARRIES THE `key` OF ITS OWN STATEMENT — a substring of the document TEXT that the statement the
 * probe is about is what puts there — and membership is `strstr(doc, key)`. The SESSION is the other half and is
 * not derivable from the document: --cold-park and --cold-resume run the same one and make different statements
 * about it (what a park WROTE / what a resume REBUILT). */
/* AND A FOLDED ROW CARRIES THE NAME OF THE STATEMENT THAT IS 0 IN IT, which is the same rule one layer down.
   `node-algo` is ONE row computed from a hundred independent assertions, so its 0 says "one of a hundred" and
   that is not a localisation — it is the count-with-no-name-in-it CLAUDE.md §C-stack forbids, wearing a
   measurement's clothes instead of an engine's. It cost a real prediction this session: a report predicted a
   probe called `ce-async` green, and there is no such row — the assertion it named (`/api/ceasync` carrying
   `ceAWAIT`, the custom-element reaction that parks at a loop and at an await) is one row of the NODE_ALGOS
   table, has no name of its own, and was therefore never asked as itself. The count that stood here was 98
   and the table is longer than that now, which is the point rather than a typo: a number in a comment is a
   census, it is falsifiable by one command, and it belongs where that command can be re-run. A row that cannot be named cannot be
   predicted against, cannot be cited when it goes red, and cannot be reported verbatim.
   NULL for every row that is its own statement (the omitted trailing initialiser), because those already name
   themselves — `iframe-nav` is `/api/iframenav` carrying `ifnav` and nothing else, so its 0 is already a
   localisation. */
/* AND WHETHER THIS HOST COULD PUT THE ROW'S QUESTION AT ALL, WHICH IS THE THIRD STATE A CONJUNCTION HAS NO
   ROOM FOR. `ok` answers ANSWERED / NOT ANSWERED and probes_report folds every row into one `&&`, so a
   statement this host CANNOT ASK is summed with the statements it asked and got wrong — and the run's exit
   code then says DEFECT about a residual the engine handles correctly. That is CLAUDE.md's
   §AN-INVARIANT-OVER-A-GATED-OPERATION arriving at the one line a reader stops on: an instrument that reads
   the OUTCOME of an operation whose gate legitimately declines fires on every correct refusal, and "a gate
   states its FINDINGS and its BLIND SPOTS as separate verdicts, because an instrument that cannot see
   something has not found anything".
   MEASURED, AND IT IS WHY THIS FIELD EXISTS: `park-remoteop` read 0 in three builds at three revisions,
   byte-identically — 16/17, the table composed at 85 units of engine work — and every one of those builds
   reported `1 DEFECT` over a row whose own `why` calls itself a NAMED RESIDUAL. Nothing in any of the three
   revisions was wrong, and a chronic red is furniture, so nobody read the body for long enough that the
   figures repeating exactly was itself the discovery.
   IT IS THE NEGATIVE SO THE OMITTED TRAILING INITIALISER IS THE COMMON CASE, exactly as `why` is NULL for
   every row that names itself. Every other row in the table is askable, so a POSITIVE field would have to be
   written on all of them and the one a lane forgot would silently leave the conjunction — a row excused by a
   default rather than by an argument, which is the defect this field is for.
   AND IT IS AN EXPRESSION AND NEVER A CONSTANT, which is the whole of what keeps this from being a row marked
   "expected to fail". A hand-kept bit is a second copy of a fact the engine already states and it goes stale
   in the one direction nobody checks: the day the capability lands, the bit still excuses the row and the
   gate never re-arms. So the field is computed from the ENGINE'S OWN LIFETIME COUNTERS at every sample — the
   row is unaskable exactly while the thing that would make it a statement has never happened, and the day it
   happens the row is a findings row again with no diff anywhere. A row whose `unaskable` is a literal is the
   shape to refuse in review. */
/* AND WHICH OTHER ROW'S 0 THIS ROW'S 0 IS ENTAILED BY, WHICH IS THE ONE THING A READER COUNTING ZEROS NEEDS
   AND THE ONE THING NO LINE OF THIS STREAM SAID. `ok` answers ANSWERED / NOT ANSWERED and `unaskable` answers
   whether this HOST could put the question at all; neither says whether two 0s are two FACTS. Rows behind one
   shut latch read 0 for ONE reason, so a reader who counts them counts that reason once per row — which is
   not weak evidence, it is one observation under N names.
   THE TELL THAT FINDS A DERIVED ROW DOES NOT FIND A GATED ONE, which is why this is a field and not a reading
   convention. A row that is a FUNCTION of its neighbours prints as a bare digit with nothing to explain, so an
   ABSENCE OF PROSE finds it. A row that is merely DOWNSTREAM of a latch has its own definition, its own
   meaning and its own `why`, and reads 0 for the same reason as every other row behind that latch — so every
   one of them SURVIVES that check, and the inflation is worse in the gated case for exactly that reason.
   MEASURED: eleven rows of this table were relayed as eleven readings that a cold-tier park was broken, and
   ten of them reduce to one fact.
   IT NAMES A ROW AND NEVER A CONDITION, so there is nothing here to keep in step with anything: the gate is a
   row of this same table, its value is read where this row's is, and the implication is ASSERTED over the
   selection rather than described. A condition restated here would be a second copy of what the gate row
   already computes, which is the shape that drifts.
   AND IT IS NOT A TERM OF THE VERDICT. A gated row still enters the conjunction — its 0 is a real 0 and the
   run is not right while it stands. What a gate changes is what a reader may COUNT, which is EVIDENCE and
   never an answer; `unaskable` is the field that removes a term, and the two are different statements about
   different things. A row may carry both.
   RETIREMENT: this field goes when a row's entailment is derivable from the expressions that compute the rows
   — when the table holds the PREDICATE rather than the boolean it evaluated to — because there is then
   nothing for a declaration to be wrong about and nothing to assert. */
/* AND WHETHER THIS ROW'S ANSWER IS A STATEMENT AT ALL, WHICH IS THE FOURTH STATE AND THE ONLY ONE WHOSE
   DEFAULT READING IS A PASS. `ok` answers ANSWERED / NOT ANSWERED, `unaskable` answers whether this HOST
   could put the question, `gate` answers which other row's 0 entails this one's — and none of the three
   reaches a row whose claim is a NEGATIVE. A negative row is satisfied by its statement NOT RUNNING, so it
   reads 1 on a table composed before anything happened and that 1 enters the conjunction as a statement the
   run never tested. The other three states are all read by somebody: a 0 is a finding, an unaskable row is
   printed as a hole, a gated 0 is grouped. A free 1 is read by nobody, which is why it is the one that
   survives.
   IT NAMES A ROW AND NOT A TOKEN, which is what keeps it from being a second copy of a fact the table
   already states. The first form of this field was a reach TOKEN matched against the document, and a token
   is a hand-kept spelling of what some other row's `ok` already computes — the shape CLAUDE.md
   §AN-AUDITOR-DERIVES-THE-RULE refuses, and the shape this table has already paid for once in the `docs`
   field whose hand-written value made the minimal gate unsatisfiable. A row name resolves through
   `probe_gate_at`, so the premise is whatever that row computes and cannot drift from it.
   IT IS NOT `gate`, AND THE DIFFERENCE IS THE POLARITY OF WHAT A SHUT PREMISE IMPLIES. For a POSITIVE row an
   unreached statement means `ok` is 0, which is exactly the entailment `gate` declares and groups. For a
   NEGATIVE row it means `ok` is 1, which `gate`'s own two-sided assert reads as a CONTRADICTION — a row at 1
   beside a gate at 0 is precisely what that DCHECKF aborts on. So one row carrying both fields with the same
   target asserts `ok == 0` and `ok == 1` at once, and the declaration check below refuses it.
   IT IS NOT `key` EITHER: `key` is matched against `g_doc` at the selection, which is the fixture's own
   SOURCE, so it is a document selector and says nothing about whether any statement ran.
   AND IT IS DECLARED ON A NEGATIVE ROW ONLY, which is not a convention but the thing the value-side assert
   PROVES: a banded row must read 1, and a positive row banded by this field would read 0 and abort. */
typedef struct { const char *name; int ok; const char *key; unsigned char sess; const char *why;
                 int unaskable; const char *gate; const char *reach; } Probe;

/* SESS_WHOLE runs HTML_COLD as SESS_PARK does up to the park moment and then on to its end with no park, the
   uninterrupted run a park and resume of that document is compared against. SESS_REFIRE runs a document in a
   fresh instance whose only member is a recipe an earlier invocation's finding stated (`--refire-recipe`).
   SESS_REPARK resumes a residue as a resume does and parks its frontier at its first consultation
   (`--cold-repark`), while every member it resumed still stands as a stub, for a third session to resume.
   A resume is one of two sessions by the build it reads its residue as: SESS_RESUME_SAME resumes a residue this
   binary parked, so members restore without replay, and SESS_RESUME_OTHER resumes one another binary parked, or
   one this binary parked read as another's (`--cold-resume-other-build`), so every member replays.
   SESS_RESUME_EITHER is a row's session only: it states that the row asserts what both resumes owe, and is
   selected in each. */
enum { SESS_EXPLORE = 0, SESS_PARK = 1, SESS_RESUME_SAME = 2, SESS_WHOLE = 3, SESS_REFIRE = 4, SESS_REPARK = 5,
       SESS_RESUME_OTHER = 6, SESS_RESUME_EITHER = 7 };

/* The sessions a row declared for `sess` is selected in, one bit per session a process runs. */
static inline unsigned tf_sess_runs(unsigned sess) {
    return sess == SESS_RESUME_EITHER ? (1u << SESS_RESUME_SAME) | (1u << SESS_RESUME_OTHER) : 1u << sess;
}

void fold_row(int *row, const char **why, int ok, const char *what);

/* THE CALLER'S ROOM FOR THE SELECTED ROWS — never a limit on how many statements a document may make. NOT a
   number derived from the table's current length: the full document selects nearly all of the rows, so a cap
   sized to fit today is a cap the next lane to add a row spends without meaning to — which is what the old 128
   was, and what 192 had quietly become by the time the derived searches' middle rungs were added (the table
   stood at 191 rows against it, one clear).
   THIS COMMENT USED TO CALL `probes_eval`'s `n < cap` the thing that says so — in its own words,
   `the abort behind it is what says so the day that stops being true` — AND THAT ABORT CANNOT SAY IT: it bounds
   the SELECTION, and the thing a lane grows is the TABLE.
   The sentence is rewritten rather than dropped because a reader who re-derives it from the DCHECK's message
   will re-add it. `n` counts the rows of ONE SESSION whose key is in ONE document, so the largest selection any
   run can make is strictly smaller than the declaration — and the gap is not a rounding error. What the commit
   that landed the assertion below MEASURED, stated as the incident rather than as the state, because both halves
   move the next time a lane adds a row: the table declared 311 rows and the biggest per-session selection was
   284, so the table could have grown THIRTY-SIX rows past the 320 this constant then held with every dev run
   green, every gate passing, and a release build's `out[n++]` in bounds only because `n` never reached it. It is
   also DEV-ONLY, so on the day a selection did exceed the cap the release build would not abort — it would write
   past the end of `probes_report`'s stack array, which is worse than the truncation a reader of
   `a buffer size with an abort behind it` would expect.
   THE DERIVATION AND NOT THE FIGURES, so the next reader gets today's answer: the table's length is probes_eval's
   `np` once every document's function has appended its entries, and the per-session maxima are the three `SESS_`
   counts of the row openers, which must sum to that length or the partition is about something else.
   SO THE RELATIONSHIP IS ASSERTED WHERE BOTH FACTS ARE IN HAND, in probes_append on every call, and the abort is
   no longer load-bearing.
   THE CAPACITY IS NOT DERIVED FROM THE TABLE, AND THE REASON IS STRUCTURAL RATHER THAN A PREFERENCE: each
   document's entries are a LOCAL of its probe function and name that function's OWN locals, so they cannot move
   to file scope, and `probes_report`, which must size a stack array at compile time, cannot see their length. A
   constant is therefore necessary and the assertion is what makes the two unable to disagree.
   THE NUMBER IS RAISED BECAUSE THE INTENT IS REAL: the room is meant to sit far enough above the table that
   adding a statement is an edit to the table alone, and the NINE rows the 320 had left was not that. It costs a
   frame rather than an argument, which is why the raise is generous rather than the next round number up:
   `sizeof(Probe)` was 56 at that revision, so `Probe rows[PROBE_MAX]` went 17920 bytes to 28672 and the two
   `char[PROBE_UNANSWERED_MAX]` buffers in each caller went 20480 to 32768 — about 23 KB more against the link's
   `-sSTACK_SIZE=8388608`, which is three thousandths of the stack.
   RETIREMENT: this record goes when the caller's room is derived from the table rather than declared beside it,
   because the two are then unable to disagree and there is no relationship left for a reader to re-argue. */
#define PROBE_MAX 4096

const char *param_value_next(const char *v, const char **pb, size_t *pn);

/* ─── EVERY RECORD OF ONE STATEMENT — BECAUSE AN ADDRESS IS NOT A RECORD ─────────────────────────────────
 *
 * Every reader below is a question asked INSIDE the bounds these locate, which is the rule `s_record` states
 * for an @S entry: a `strstr` over the whole document reaches a field from ANY endpoint, so a two-clause row
 * can be answered by a token its own statement never emitted.
 * AN ADDRESS NAMES A STATEMENT AND A STATEMENT EMITS ONE RECORD PER PROVENANCE GRADE ITS ARMS STOOD ON, which
 * is the fact the single-match locators these replaced did not have. solver/endpoint.c's `same_identity` puts
 * the grade INSIDE a record's identity on purpose — CLAUDE.md §A-REQUEST-CARRIES-THE-PROVENANCE's "never
 * merged into the observed pool" is a property of that struct rather than a rule somebody has to keep — so a
 * `fetch` standing after a branch whose concrete example DECIDES it emits TWO records at one address: the
 * primary arm's `derived`, and the contradicted sibling's `forced` (solver/flow.h's flow_mark_forced_arm,
 * read at the request by solver/engine.c's engine_prov_of_running_path). Both are the same call in the same
 * source line, so a first-hit `strstr` was a coin flip between two arms of ONE statement, decided by whichever
 * arm the scheduler happened to emit first — and this file's own headline claim is that a fork's arms both
 * reach the sink, so the reader that could see only one of them could not state it.
 * SO THE SCOPE IS THE STATEMENT AND NOT THE RECORD, AND THAT IS THE SAME RULE THIS FILE ALREADY HAD rather
 * than a widening of it. The objection has always been CROSS-STATEMENT: a token must come from the endpoint
 * the row NAMES and not from any endpoint in the document. A row about `/api/addnum/` is about what THAT
 * `fetch` emitted, on whichever of its own arms emitted it, and no row in this file states a grade — a claim
 * that could be satisfied only by one of them is not a claim any of these rows make.
 * WHAT A ROW MAY NEVER BE ANSWERED BY IS A DIFFERENT STATEMENT, and that is what the two asserts here refuse:
 * the grades of one address must be DISTINCT (a repeat means those records differ by METHOD or by PARAM SET,
 * so they are two requests and not two arms of one), and an address PREFIX must name ONE address.
 * NAMED FOR THE DOCUMENT THEY READ, NOT FOR THE THING THE DOCUMENT DESCRIBES. `endpoint_record` is already
 * taken, by solver/endpoint.h, for the engine entry that WRITES one — and this translation unit includes that
 * header, so the obvious name is not merely confusing here, it does not compile. These are READERS over the
 * emitted result document, which is the only subject any probe in this file has, so `emitted_` says which side
 * of the engine a reader is standing on and leaves the producer's name to the producer. */
typedef struct {
    const char *at;   /* this record's own `"url":"` — what the method reader walks back from */
    /* THE FIRST BYTE PAST THE MATCHED PATTERN, AND WHERE IT LANDS IS THE CALLER'S QUESTION. For a whole
       address it is the record's first stated field, because AN ADDRESS IS NOT AN OBSERVATION: a row asking
       (endpoint, token) whose token is a substring of the endpoint's own address is a ONE-clause row wearing
       two — reaching the statement at all satisfies both — which is the `touch` defect this file already
       carries an annotation for, and it is what `{ "/api/baseuri", "base" }` was. For a PREFIX it is the rest
       of the address, which is the whole point of a prefix row: the last segment is the thing under test. */
    const char *b;
    size_t      n;    /* to this record's OWN closing brace — see emitted_rec_end, which is where that is
                         decided and where the containment every reader below rests on is asserted */
} EmittedRec;

/* solver/pending.h defines exactly three provenance grades and solver/endpoint.c's `same_identity` makes the
   grade and the drive mark part of a record's identity, so ONE address stands for at most six records. A
   seventh is the same defect the distinctness check below names, caught one step earlier and with the caller's
   array at stake — which is why it is a CHECK and not a DCHECK: writing past that array must not proceed in a
   release build either. */
#define EMITTED_REC_MAX 6

const char *emitted_rec_end(const char *in, const char *surface, const char *after_array);
int emitted_records_by(const char *js, const char *pat, size_t k, EmittedRec *out, int cap);
const char *emitted_rec_grade(const EmittedRec *r, size_t *n);
int emitted_rec_driven(const EmittedRec *r);
void emitted_recs_one_statement(const EmittedRec *r, int n, const char *what);
int emitted_records(const char *js, const char *url, EmittedRec *out, int cap);
int emitted_records_prefixed(const char *js, const char *prefix, EmittedRec *out, int cap);
int emitted_record_has(const char *js, const char *url, const char *needle);
int emitted_record_graded_has(const char *js, const char *url, const char *grade, const char *needle);
int emitted_record_has_both(const char *js, const char *url, const char *a, const char *b);
const char *emitted_record_method_at(const char *js, const char *u, size_t *len);
int emitted_record_method(const char *js, const char *url, const char *method);
const char *param_values_in(const EmittedRec *r, const char *pname);
/* `r` of document `js` with each set number written as the facts on its chain (solver/endpoint.h's
   endpoint_sets_json), nearest first: a witness's `"set":7` as `"assumed":[{"decision":...},...]` and `assumes` as
   its sets' lists. malloc'd, `*n` its length. */
char *rec_stated(const char *js, const EmittedRec *r, size_t *n);
/* Whether a record of `url` states a body with a member or field `name` whose value is the known text `text`. */
int body_field_is(const char *js, const char *url, const char *name, const char *text);
int param_value_count(const char *js, const char *url, const char *pname);
/* How many times `pat` stands in [`b`, `end`). */
int rows_count(const char *b, const char *end, const char *pat);
/* Over the records of `url` at `grade`, or at every grade where it is NULL: how many times the runs asked for it, and how many sightings they keep. */
typedef struct { long asked; int kept; } Sightings;
Sightings emitted_sightings(const char *js, const char *url, const char *grade);
/* Whether a world that assumes no environment fact sent `val` in param `pname` of `url`. 0, stated on an `@REFUSED` line,
   where only worlds that assume one did: the equal arm of a page's comparison sends the agreeing value whatever the engine
   computed. That no world sent a value is `param_value_count_of(...) == 0`. */
int param_value_is(const char *js, const char *url, const char *pname, const char *val);
/* How many of the values the records of `url` hold in `pname` are `val`, whatever their worlds assume. */
int param_value_count_of(const char *js, const char *url, const char *pname, const char *val);
/* Whether the page's unforced run sent `val` in param `pname` of `url`: the answer to compare with a browser's. A
   comparison over a value the environment decides runs both arms, and its equal arm sends the agreeing value whatever
   the engine computed. It reads the statement's record that is not forced and assumes nothing, and the query of the
   unforced request, where a value holding an environment fact carries its example. */
int param_unforced_is(const char *js, const char *url, const char *pname, const char *val);
/* Whether any world sent `val`: for a row about an arm the page takes in another environment. */
int param_env_arm_is(const char *js, const char *url, const char *pname, const char *val);
/* Whether the page's own comparison, reported at `url` as `<name>OK` or `<name>BAD`, is OK in its unforced run. A
   comparison over a value the environment decides runs both arms, so a forced world's report is no verdict. */
int page_verdict(const char *js, const char *url, const char *name);
int tf_err_listed(const char *js, const char *field, const char *tok);
extern unsigned long g_probe_frontier_gen;
int probe_frontier_state(long *never, long *members, long long *vis_max);
void fork_row_impl(const char *js, int *row, const char **why,
    const char *url, const char *pname, const char *subject,
    const char *const *worlds, int nworlds, char *buf, size_t bufsz);

#define FORK_ROW(js_, row_, why_, url_, pname_, subject_, ...)                                          \
    do {                                                                                                \
        static const char *const fr_worlds_[] = { __VA_ARGS__ };                                        \
        static char fr_why_[800];                                                                       \
        fork_row_impl((js_), (row_), (why_), (url_), (pname_), (subject_), fr_worlds_,                  \
                      (int)(sizeof fr_worlds_ / sizeof fr_worlds_[0]), fr_why_, sizeof fr_why_);        \
    } while (0)

int param_value_only_all(const char *js, const char *url, const char *pname, const char *val);
void fold_value_only(int *row, const char **why, const char *js, const char *url, const char *pname,
    const char *val, const char *missing);
int param_values_other(const char *js, const char *url, const char *pname, const char *val,
    char *buf, size_t cap);

/* How many of one param's values are `val` (every value for NULL) over the records of requests the page's own
   control flow made (`"driven":false`), the reader for a row about WHEN the event loop ran a handler. A driven
   record is the handler called by orphan driving with no event behind it, so its value states what the
   handler computes, never the order. */
#define FORCED_PROV "\"provenance\":\"forced\""

int param_undriven_count_of(const char *js, const char *url, const char *pname, const char *val,
    bool skip_forced);
int param_undriven_count(const char *js, const char *url, const char *pname, const char *val);
int param_undriven_values(const char *js, const char *url, const char *pname, char *buf, size_t cap);
int param_value_only_observed(const char *js, const char *url, const char *pname, const char *val);
int param_value_only_undriven(const char *js, const char *url, const char *pname, const char *val);
const char *s_entry(const char *js, const char *from, const char *sink, const char *src, int exact,
    const char **key);
const char *s_record(const char *js, const char *sink, const char *src, size_t *span);
int s_num(const char *js, const char *sink, const char *src, const char *key);

/* THE LADDER, AND `RAN` NOW MEANS WHAT ITS NAME SAYS. It read `tried`, which solve_seed_candidates raises at the
 * moment a candidate FLOW IS CREATED — so `-ran` was 1 for a search whose flows the scheduler had never once
 * given the thread to, and the row that exists to separate a scheduling question from a distance question
 * answered the scheduling one wrong in the only direction that matters. That is not a hypothetical misreading:
 * the @S half was diagnosed from this exact pair twice, once concluding "the candidate is reaching the sink with
 * the wrong bytes" for candidates that had never executed an opcode, and the falsifier both times was `turns` —
 * a number the producer has emitted all along and which nothing in this file read.
 * SO THE RUNGS ARE THE FACTS, each read from the field that IS it: SEEN is an entry at all, SEEDED is `tried`,
 * RAN is `turns` (solve_flow_begin counts a switch-in of one of this search's candidate flows), ARRIVED is
 * `reached` (a BREAKOUT's own bytes in the string the sink was handed), FIRED is a `poc`. Five facts, five
 * fields, no field standing in for a neighbour.
 *
 * AND `ARRIVED` IS NOT THE LAST RUNG BEFORE THE FIRE — `escaped` IS, AND IT WAS READ BY NOTHING. `reached` is
 * raised for any candidate of this search whose bytes turn up in the string the sink was handed, and the ONE
 * thing that cannot be recovered from it is WHICH candidate, because solve.h says it counts arrivals and not
 * spellings. That distinction is the whole of this sink class's remaining question, and it is measurable rather
 * than arguable: run the three escapes an attribute-value hole in `<img alt='{}'>` produces through the real
 * Lexbor parse, delivered as the fragment percent-encode set delivers them, and
 *   `'/src='x'/onerror='W'/x9pad='`   ->  <img alt="" src="x" onerror="W" x9pad="">   HANDLER
 *   `'><svg onload=W>`                ->  <img alt="" %3e%3csvg%20onload="W%3E'">     none
 *   `' src=x onerror=W x9pad='`       ->  <img alt="" %20src="x%20onerror=W%20x9pad=''">  none
 * The last two are what the derivation constructs BEFORE the delivery probe has measured anything, and both
 * carry the witness W into an attribute VALUE — so both raise `reached` and neither can ever fire. `reached:1` on this
 * search is therefore satisfied by a candidate that is known-doomed, and `escaped` is the field that says
 * otherwise: solve.c's html_escape_rung sets it only where the marker is inside an event handler content
 * attribute of the real parse, which is HTML §8.1.1 Introduction's "event handler content attributes" and is the
 * definition of an executable position for this class. So the two states a `reached:N, poc absent` record has been saying at once are
 *   escaped:0  only the doomed spellings have arrived — the measured-table escape has not run yet, and
 *   escaped:N  the marker IS in a handler and W did not post — §@S's "only firing proves it", unproved,
 * and they take opposite work. */
enum { S_UNSEEN = 0, S_SEEN, S_SEEDED, S_RAN, S_ARRIVED, S_ESCAPED, S_FIRED };

int s_stage(const char *js, const char *sink, const char *src);
int s_field(const char *js, const char *sink, const char *src, const char *needle);
int s_poc(const char *js, const char *sink, const char *src, const char *poc);
int s_forced(const char *js, const char *sink, const char *src, const char *poc, const char *missing);
int s_stage_prefix(const char *js, const char *sink, const char *prefix, char *src, size_t cap);
int s_nwit(const char *js, const char *sink, const char *src);
int s_witnessed(const char *js, const char *sink, const char *src, int stage);
int s_derived(const char *js, const char *sink, const char *src, int stage);
int s_substituted(const char *js, const char *sink, const char *src, int stage);
int s_sinkstrings(const char *js, const char *sink, const char *src, int stage);
int s_runway(const char *js, const char *sink, const char *src, int stage);
int s_delivery_probed(const char *js, const char *sink, const char *src);
int s_kept_undeliverable(const char *js, const char *sink, const char *src);

/* THE ATTRIBUTE-VALUE SEARCH'S SOURCE, SPELLED ONCE. `location.hash.slice(1)` composes this identity byte for
 * byte (concolic.h states the derivation), and four rows plus a stage read it — four copies of one string, each
 * free to drift from concolic.c's composition on its own.
 * THE ARGUMENT IS IN IT, and that is the composition and not a decoration on it: concolic_call_hook renders every
 * argument it composes into the call's IDENTITY, because a shape must separate every pair of operands its
 * identity separates — `h.slice(1)` and `h.slice(2)` are two derivations and were one shape, which made them
 * one property atom (keyname_record, solver/concolic.c). This define is the one place in the tree that names a
 * with-arguments call shape as a literal, so it is the one place that moves with that rule. */
#define ATTR_SRC "{" LOCATION_HASH_SRC "}.slice(1)"

/* AND THE LADDER IS MONOTONE, ASSERTED AT EACH SEARCH RATHER THAN ONCE FOR ALL OF THEM. Every implication below
 * is an invariant the ENGINE already asserts at the site that establishes it, read back off the emitted
 * document — breakout_arrived DCHECKs `npl > nprobe` at the arrival, derive_from_witness runs only on a stored
 * witness, filter_survived raises `sinkStrings` on the same string learn_witness is about and one call before
 * it, and escape_reached DCHECKs `reached > 0` — so a pair can only disagree if a number is being written
 * about a different quantity than the field it lands in.
 * IT IS A MACRO AND NOT A FUNCTION, WHICH IS THE POINT. A DCHECK stamps the line it is WRITTEN at, so five
 * searches sharing one helper would share one reported line and the remedy ("open this search's record") would
 * name an action with no object — the defect CLAUDE.md §AN-ASSERT-THAT-NAMES-A-REMEDY describes, which is why
 * that section says an invariant over a transition is a macro expanded at each site. The (sink, source) pair is
 * carried in the message besides, because it is the key the record is found by and therefore the whole of the
 * address a reader needs.
 * ONE DIRECTION ONLY on the first two, because only one direction is an implication: a witnessed search that has
 * built nothing is the CORRECT and final answer for a source whose percent-encode set holds every byte the
 * state's exit needs, which is exactly what the raw-fragment markup search must report.
 * AND ITS BOTTOM LINK NOW LANDS ON THE RUNG BELOW IT INSTEAD OF THREE RUNGS DOWN. It read `!wit || stage >=
 * S_RAN`, which was TRUE and skipped `sinkStrings` and `substituted` because neither was measured here — so
 * when it fired, three different links could be the broken one and the crash named none of them. The chain is
 * now one link per rung: this macro holds the DERIVING half (witness, build, arrival, escape) and
 * S_RUNWAY_MONOTONE below holds the half every class has, and `!wit || strings` is the joint between them.
 * `!wit || stage >= S_RAN` is not lost — it follows from the two, and the LOWEST failing link is the one that
 * names what to open. */
#define S_LADDER_MONOTONE(js, sink, src, stage, strings, wit, built)                                            \
    do {                                                                                                        \
        DCHECKF((stage) < S_ARRIVED || (built),                                                                  \
                "the @S search %s <- %s reports a BREAKOUT arriving at its sink while its own record says it "   \
                "has constructed none — solve.c asserts `npl > nprobe` at the arrival itself, so these two "     \
                "numbers are about different searches or `probes`/`survivedBy` no longer mean what solve.h "     \
                "declares", (sink), (src));                                                                      \
        DCHECKF(!(built) || (wit),                                                                               \
                "the @S search %s <- %s constructed a breakout with no context witness behind it — a derived "   \
                "class reads its lexical state off the string a real run handed the sink and has no other "      \
                "observation to read one off, so an escape with no witness was built from a static shape of "    \
                "the expression", (sink), (src));                                                                \
        DCHECKF(!(wit) || (strings),                                                                             \
                "the @S search %s <- %s witnessed a context while its own record says no string has ever "       \
                "reached a code-execution sink while its substitution was live — learn_witness runs DOWNSTREAM " \
                "of filter_survived on the SAME string at every sink class, and filter_survived raises "         \
                "`sinkStrings` before it looks at a byte, so a witness standing over `sinkStrings:0` is a "      \
                "second route into the witness that the observation counter does not see",                       \
                (sink), (src));                                                                                  \
        DCHECKF((stage) != S_ESCAPED || s_num((js), (sink), (src), "reached") > 0,                                \
                "the @S search %s <- %s reports its marker at an EXECUTABLE position while no breakout of it "   \
                "has been recorded as ARRIVING — escape_reached asserts the arrival at the escape site itself, " \
                "so these are two counts about two different strings", (sink), (src));                           \
    } while (0)

/* AND THE HALF OF THE LADDER EVERY CLASS HAS, WHICH IS WHY IT IS ITS OWN MACRO AND NOT THREE MORE LINES ABOVE.
 * `witnessed` and `survivedBy` are emitted only where the class DERIVES, so the macro above is expanded at six
 * of this fixture's seven searches and the single-context URL search is deliberately absent from it. Both rungs
 * here are emitted UNCONDITIONALLY for every parked entry, so all seven get these — and splitting along the
 * line the PRODUCER splits its own fields on is what keeps the URL search from either losing the invariants or
 * being handed a claim about a mechanism it has not got.
 * EVERY LINK IS AN INVARIANT THE ENGINE ALREADY ASSERTS AT THE SITE THAT ESTABLISHES IT, read back off the
 * emitted document: solve_observe_substitution DCHECKs `turns > 0` before it increments, filter_survived
 * DCHECKs `substituted > 0` at the line that raises `sinkStrings`, and breakout_arrived DCHECKs `substituted >
 * 0` at the arrival. So a pair can only disagree if a number is being written about a different quantity than
 * the field it lands in — which is the same thing the macro above says and the reason both are read-backs
 * rather than second copies of the producer's rule.
 * A MACRO AND NOT A FUNCTION, for the reason the macro above gives: seven searches sharing one helper would
 * share one reported line and the remedy would name an action with no object. */
#define S_RUNWAY_MONOTONE(sink, src, stage, subst, strings)                                                     \
    do {                                                                                                        \
        DCHECKF(!(subst) || (stage) >= S_RAN,                                                                    \
                "the @S search %s <- %s performed a substitution while the scheduler reports it has never "     \
                "been given a turn — solve_observe_substitution DCHECKs `turns > 0` before it increments, and " \
                "a flow reaches its own source read only while it holds the thread, so `turns` is counting "    \
                "something other than the flows that do this search's work and `turns:0` would be read as WFQ " \
                "starvation for a search that ran", (sink), (src));                                             \
        DCHECKF(!(strings) || (subst),                                                                           \
                "the @S search %s <- %s reports a string reaching a code-execution sink while its substitution " \
                "was live and no substitution recorded — filter_survived DCHECKs `substituted > 0` on the very " \
                "line that raises `sinkStrings`, so this is a second door into the substitution that does not "  \
                "report one and the parked card would state these runs never reached their own source read",    \
                (sink), (src));                                                                                  \
        DCHECKF((stage) < S_ARRIVED || (subst),                                                                  \
                "the @S search %s <- %s reports a BREAKOUT arriving at its sink over a record that has never "  \
                "recorded a substitution — the bytes got there, so they entered the program, and "              \
                "breakout_arrived asserts `substituted > 0` at the arrival itself", (sink), (src));             \
    } while (0)

/* AND THE DELIVERY PROBE'S OWN TWO LINKS, HELD ONLY WHERE THE SEARCH RUNS ONE. `sourceDelivers` is emitted only
 * when a token of the probe was OBSERVED arriving (cand_delivers gates on `deliv_seen`), and observe_delivery
 * counts the ARRIVAL before it looks for a token — so a measured delivery set standing over `deliveryProbed:0`,
 * or over an ABSENT `deliveryProbed`, is a byte learned without a run behind it. The producer asserts the first
 * of those at the emitter; this reads it back, and adds the one the producer cannot ask: that the two fields
 * are about the same entry of the same record. */
#define S_DELIVERY_MONOTONE(sink, src, probed, measured)                                                        \
    do {                                                                                                        \
        DCHECKF(!(measured) || (probed) > 0,                                                                     \
                "the @S search %s <- %s carries a MEASURED delivery set while its delivery probe has never "    \
                "reached a sink (or it holds no such probe at all) — observe_delivery counts the arrival "      \
                "before it looks for a single token, so a set narrowed with no arrival behind it is a "         \
                "constraint no run of this search measured, and every derived escape is constructed under it",  \
                (sink), (src));                                                                                  \
    } while (0)

/* The `boot-fork` row's census reading (test_forced_rows.c): folds into `row` and `why`, and answers whether
   this run decided `state.admin`'s branch rather than forking it. */
int tf_boot_fork(int *row, const char **why);
void probes_append(Probe *tab, int *n, const Probe *rows, int k);
int tf_cpt_value(const EmittedRec *r, const char *pname, char *out, size_t cap);
/* The result document as a tree (RFC 8259): a member's name is `key` (NULL outside an object), a string's decoded
   bytes and a number's text are `str`, a number's value and a boolean's are `num`. */
typedef enum { TF_JSON_NULL, TF_JSON_BOOL, TF_JSON_NUMBER, TF_JSON_STRING, TF_JSON_ARRAY, TF_JSON_OBJECT } TfJsonType;
typedef struct TfJson {
    TfJsonType type;
    const char *key, *str;
    double num;
    struct TfJson **kids;
    size_t n;
} TfJson;
/* The tree of the result document `js`, owned by the reader cache and valid until a different text is parsed. */
const TfJson *tf_result(const char *js);
/* The first member named `key` inside `at`, in document order, or NULL. */
const TfJson *tf_json_find(const TfJson *at, const char *key);
/* The number in the document's first member named `key`, or -1 when no member has that name. */
long tf_result_long(const char *js, const char *key);
/* Whether some string value of the document is exactly `s`. */
int tf_result_has_string(const char *js, const char *s);
long tf_fork_walk(const char *js, const char *a, const char *b, int at_end);
long tf_step_unit_runs(const char *js, const char *unit);
int s_rooted_source(const char *js, const char *sink, const char *root, char *out, size_t cap);
int s_names_in_order(const char *js, const char *sink, const char *src, const char *first,
    const char *second);
int s_fired_stating(const char *js, const char *sink, const char *const *needles, int nn, const char *first,
    const char *second);
int64_t ms_body_bytes(const char *html);
void rq_marks(const char *js, const char *prefix, int *seen, int *marked, int *plain);
int rq_mark_has(const char *js, const char *prefix, const char *piece);
int rq_victim_act(const char *js, const char *prefix, int want);
int sq_witness_has(const char *js, const char *prefix, const char *with, const char *also);
int rr_has(const char *js, const char *prefix, const char *const *needles);
const char *rr_why(const char *js, const char *prefix, const char *why, char *buf, size_t cap);
int cl_witness_without(const char *js, const char *url, const char *with, const char *without);
long sr_census(const char *js, const char *key);
int rf_record_has(const char *js, const char *marker, int in_attack, const char *needle);
int param_values_repeating(const char *js, const char *url, const char *pname, int *nvals);
int param_values_outside(const char *js, const char *url, const char *pname, const char *const *allowed,
    int n, int *nvals);
void cowkeyorder_rows(const char *js, Probe *tab, int *n, const char *url, const char *name);
void domundo_rows(const char *js, Probe *tab, int *n, const char *url, const char *const names[3]);
long tf_census_row(const char *js, const char *census, const char *key);
int s_fired_with(const char *js, const char *sink, const char *const *needles, int n);
/* One statement of a source-reach document (fixture/srcreach.h): its row's name, the record its value arm sends, the
   source its markup @S record is keyed by (`exact`) or holds, and the page text that names it. */
typedef struct { const char *row, *arm, *token; int exact; const char *key; } SrcReach;
/* Appends one row per statement, answered where the value arm ran and the markup @S record exists. */
void src_reach_rows(const char *js, const SrcReach *t, int count, Probe *tab, int *n);
/* Whether the markup @S record whose source is `token` (holds it, unless `exact`) is fire-verified: 1 when it carries a
   PoC, 0 when it is parked, -1 when there is none. */
int src_fired(const char *js, const char *token, int exact);
/* The rows of a request that sends a value the page stored from an attacker source (fixture/storedreq.h). */
typedef struct {
    int reached_tt, marked_tt, open_tt, verified_tt;
    const char *reached_why, *marked_why, *open_why, *verified_why;
} StoredSend;
/* Those rows for the request at `prefix`; `again` where a later load reads the value, so that the chain needs the attacker
   to open the address a second time. */
StoredSend stored_send(const char *js, const char *prefix, int again);


/* The entry point row (solver/entry_point.h) whose line holds every one of the `n` `needles`, or NULL for none,
   from the rows as the zone's record store keeps them: each identity's latest line. Each call first drains
   entry_point_take, whose one reader this host, having no zone, is; one document runs per invocation, so the rows
   are its. Asserts no two rows hold the needles. Borrowed until the next call. */
const char *tf_entry_row(const char *const *needles, int n);

/* A document's rows: appends the Probe records its statements answer, computed from the result record `js`. */
typedef void (*TfRowsFn)(const char *js, Probe *tab, int *n);
/* Enters `fn` into the table probes_eval walks, ordered by `file` so every link of the program walks it in one
   order. Called before main, by the constructor TF_ROWS defines. */
void tf_rows_register(TfRowsFn fn, const char *file);
size_t tf_rows_count(void);
TfRowsFn tf_rows_at(size_t i);
/* Registers a document's rows function from the file that defines it, so a compiled fixture/<doc>.c is in the
   table without an edit anywhere else. */
#define TF_ROWS(fn)                                                                                     \
    __attribute__((constructor)) static void tf_rows_register_##fn(void) { tf_rows_register(fn, __FILE__); }


/* THERE IS NO `fetch` STUB HERE ANY MORE. This file had one, and it was a SECOND implementation of the Fetch
   API: it read `init.method` with JS_GetPropertyStr from C — the exact drive-to-completion core/fetch/fetch.c
   was converted away from — and it knew nothing of `init.headers`, so the fixture could never have shown the
   endpoint's transport requirement no matter what the component did. The component is installed instead, which
   is what the shipped build runs. A request it issues parks on the host's reply, and `fixture_provide` above
   ANSWERS that park: `engine_set_provider` installs it unconditionally on this host, `run_scheduler` pays it
   once per slice rather than only at a stall, and DCHECKs after every payment that BOTH registers are empty —
   so a request this fixture is shown is a request it has already filled.
   THIS SAID THE FIXTURE PROVIDED NONE AND THAT A FETCHING FLOW STALLED HERE, which was true before
   `fixture_provide` and went on reading as the standing description of this host. It is the costly kind of
   stale sentence, because it announces an ABSENCE: every other kind sends a reader to look, and this one tells
   them not to, so the provider defined above it stays invisible however loudly it runs. It was read exactly
   that way — the probe rows that AWAIT a reply standing at 0 were carried into a brief as a fetch whose reply
   never arrived, and the rows named below were read afterwards and said the opposite.
   WHERE A READER ASKS INSTEAD, named as INSTRUMENTS and not as numbers, because a number here would rot:
   @COLD's `replyAsked`/`replyAnswered` are the reply door's LIFETIME pair (solver/pending_index.c keys each
   record once and credits it once, and result.c asserts answered <= asked), and they say whether what was
   ASKED was ANSWERED. The same line's `stepUnitRuns` carries `deliver-one-reply`, which says whether any flow
   TOOK one — a different question, and the one these rows are actually about — with `canDeliver`, `stackEmpty`
   and `pendReady` beside it as that arm's own guard and its denominator. pending_index.c states the reading in
   as many words and engine/build.mjs prints it: `replyAnswered` climbing with that arm at zero is a document
   being paid and consuming nothing, and build.mjs's job-backlog paragraph carries the three states a zero
   there splits into (the holders are FRAMED, or HOST-OWED, or waiting on RANK, and only the last is the
   order's).
   AND THE FIXTURE ALREADY HOLDS THE CONTROLLED PAIR THAT TELLS `never issued` FROM `issued and not consumed`,
   which is the half the old sentence hid. The endpoint is recorded BEFORE the park, so a fire-and-forget
   `fetch(...)` — the §5 Headers statements — emits its record whatever becomes of the reply, while a statement
   that AWAITS one emits only if the reply is delivered AND taken. `hdrs` and `fetch` are those two shapes over
   one provider and one door, so reading them together answers which of the two happened; reading either alone
   cannot. */

/* CSS 2.1 §14.2 "The background"'s first sentence, declared on the root of the documents that carry it: "the
   background of the root element becomes the background of the canvas". Appended in front of `</body></html>` and
   never inserted, because each document is one line and a `@WHY` frame's column is a reader's only coordinate into
   it. No assertion reads it: the paint selftests paint main's tf_selftest_tree_build tree, whose root declares the
   same colour. It costs each document one `document.styleSheets` member at the end, which `/api/idxkey`'s
   elimination chain reads as one more link. */
#define TF_CANVAS_INK "<style>html { background-color: #00ff00 }</style>"


void tf_cut_source_rows(const char *js, Probe *tab, int *n, const char *src, const char *fired, const char *cut,
                        const char *fired_anchor, const char *cut_anchor);

/* One value a nested layout document's record carries: at `addr`, `key` is `want`, else `why`. */
typedef struct { const char *addr, *key, *want, *why; } TfNestWant;
void tf_nest_fold(const char *js, const TfNestWant *w, size_t nw, int *tt, const char **why);

void tf_compile_rest_row(const char *js, Probe *tab, int *n, const char *row, const char *url, const char *key,
                         const char *val, const char *gapwhy);


/* The re-fire document's session markers (fixture/refire.h): two outside its filter, one holding `88`. */
#define TF_REFIRE_A "200000000000002"

#define TF_REFIRE_B "300000000000003"

/* The fixture's realm (quickjs.h's JSContext), set in main before the scheduler is seeded. */
typedef struct JSContext JSContext;
extern JSContext *g_probe_ctx;








/* The address the fixture's own statement composes out of the region its own host serves — see the statement.
   Stated here as the whole serialized URL because that is what the notice carries: §7.2.5 step 5's
   encoding-parse resolves the argument against the document's address before §7.4.4 ever sees it. */
#define FIXTURE_DECLARED_ROUTE "https://x.test/routes/us-west-2/admin"



/* The rows of the `requestroute` and `requestredrive` documents (fixture/requestroute.h): each click-sent request
   whose host a query value decides fires with its clicks as its whole route; in `requestroute` a chain driving a
   function the page never calls reaches the sink in fewer drives. */
#define RQ_CLICK(id) "{\"kind\":\"click\",\"target\":\"#" id "\",\"type\":\"click\"}"



/* The octets of the `recipe` hex string that follows the first `"recipe":"` in `js`, malloc'd with `*n`; NULL
   for none. */
char *rf_recipe_of(const char *js, size_t *n);

#define TF_REFIRE_FILTERED "188888888888888"


/* The five constructs `gapSite` crosses, as the result document's `_instanceGaps` states each: a DFAIL's literal,
   a DFAILF's format (a DFAILF_DETAIL's too), and for a text the site composed, that text as its first reach wrote
   it. */
#define TF_GAP_FIRST "the fixture's gapSite(0) was crossed: a construct only the release-only gapsite document reaches"
#define TF_GAP_SECOND "the fixture's gapSite(1) was crossed: a construct only the release-only gapsite document reaches"
#define TF_GAP_FORMAT "the fixture's gapSite(%d) was crossed, stated by its format"
#define TF_GAP_COMPOSED "the fixture's gapSite(3) was crossed, stated by a text the site composed"
extern const char tf_gap_site_file[];   /* the file gapSite's constructs state, as test_forced.c is compiled */
#define TF_GAP_DETAIL "the fixture's gapSite(4) was crossed with `%s`, tallied by that detail"

#endif /* ENGINE_HOST_TEST_FORCED_ROWS_H */
