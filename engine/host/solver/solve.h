/* @S SOLVER — the NOVEL contribution. When a concolic ATTACKER source reaches a code-execution sink, construct
 * a breakout DERIVED from the sink context and VERIFY it by FIRING (the witness must actually post), not a
 * fixed-payload guess. The emitted finding IS a replay-verified PoC; absence is never a "safe" verdict, only
 * search-not-yet-solved.
 * WHERE EACH CLASS'S BREAKOUT COMES FROM IS A COLUMN OF THE SINK TABLE, and there are exactly two answers.
 * TWO of the three classes DERIVE it, each from the parser that owns the sink's own language and each from a
 * string a REAL run of the page produced: solve_html.c reads the §13.2.5 tokenizer state off the Lexbor parse
 * of the markup sink's output, and solve_js.c scans the eval sink's argument per ECMAScript §12 for the
 * lexical state the attacker's bytes are in. Both are fed by the same mechanism — a probe candidate run that
 * injects an inert locator at the source instead of a breakout.
 * The URL sink STATES it, and it is the only class left that may: the sink IS one context, so there is nothing
 * to derive — navigating executes the `javascript:` scheme and nothing else does. */
#ifndef ENGINE_HOST_SOLVER_SOLVE_H
#define ENGINE_HOST_SOLVER_SOLVE_H

#include <stdbool.h>

#include "core/json_buf.h"   /* JsonBuf: the composers below write into the caller's */
#include "quickjs.h"
#include <lexbor/dom/interfaces/element.h>
#include "core/fetch/fetch.h"   /* the request a request-class fire reads */
#include "core/url/url.h"       /* the records a URL parse the solver observes reads and returns */
struct Flow;
struct Recipe;

/* The witness every breakout fires: `void(top.opener||top).postMessage(M,String.fromCharCode(42))`, M the
   marker, a post of the marker to the attacker page that opened or embeds the delivered document's top-level
   traversable. Live verify sends a
   PoC's bytes unchanged, so the witness is the bytes the engine solved through the page's filters and
   transforms. The marker is a token of one class: SOLVE_WITNESS_MARKER_DIGITS decimal digits, the first not
   zero, so it is an exact JS Number. An instance's breakouts carry the analysis marker solve_init mints; a re-fire
   carries the marker of the verify session that asked it (solve_recipe_member). */
#define SOLVE_WITNESS_MARKER_DIGITS 15
/* The witness: the expression every breakout runs when it fires, the bytes live verify sends unchanged. It posts
   the marker to the attacker page from any document of the victim's tree: the page is the top-level
   traversable's opener when it opened the victim, and the top-level traversable itself when it embeds it.
   HTML §7.2.2 "The Window object" declares `top` [LegacyUnforgeable], and §7.2.1.3.1 "CrossOriginProperties
   ( O )" lists `opener` and `postMessage`, so both reads pass a cross-origin top.
   Named residual. Not covered: a sink in an auxiliary browsing context the victim itself opened, whose top's
   opener is the victim. Next diff builds: the witness walking openers to the attacker page's window. Absence
   shows as: a search on a popup's sink that escapes and never fires. The marker is a
   number so the witness carries no quote, space, `<`, `=`, `#` or `%` for a context or a percent-encode set to
   act on; the targetOrigin `*` is spelled String.fromCharCode(42) for the same reason. It begins with `void`,
   a word, so ECMAScript §12.10.1 "Rules of Automatic Semicolon Insertion" treats it as the identifier call
   it replaced. */
#define WITNESS_HEAD "void(top.opener||top).postMessage("
#define WITNESS_TAIL ",String.fromCharCode(42))"
/* Replaces the analysis marker solve_init minted with `marker` (CHECKed of the class): the native fixture's literal,
   so its rows can name the witness's bytes. No other host states one. */
void        solve_set_witness_marker(const char *marker);
/* The witness's bytes (borrowed, static); CHECKs that solve_init minted a marker. */
const char *solve_witness(void);
/* The fire oracle: `data` is a message the attacker page's window received (solver/attacker_window.h), and a
   candidate flow's own code posting the marker its own payload carries fires its search. */
void        solve_witness_received(JSContext *ctx, JSValueConst data);
/* The person opened a finding's proof in their page, whose witness carries `marker` (CHECKed of the class): stated
   before the session begins, in their world's instance. */
void        solve_watch_proof(const char *marker);
/* `data` is a message a window of navigable `target` receives. Where the watched proof's witness runs in the person's
   page, which no attacker opened, `top.opener||top` is that page, so the marker's receipt at its top-level window
   is stated to the zone once (`proof.ran`).
   Named residual. Not covered: whose code posted the marker, which a page can read out of its own address and post
   itself. Next diff builds: the post's running source holding the witness, as a candidate's is asked for. Absence shows
   as: a page made to deceive its reader said to have run a proof it did not. */
void        solve_message_delivered(JSContext *ctx, JSValueConst target, JSValueConst data);
/* Queue `len` octets of recipe text (solver/recipe.h) as one frontier member under `marker`, a session's marker of
   the witness's class (CHECKed): a from-baseline flow seeded at the next pick, `marker` in every witness slot, its
   forced arms answered and its drives seated. Its fire states that session's record in `securityRefires`
   (solve_refires_json), never a new finding and never paid. Answers 1 when queued, else 0 with `*why` naming the
   refusal: text this format refuses, a sink class this build lacks, no witness slot, a search of this instance
   for the finding with another root, the analysis marker, the finding's fired one, or one already asked. */
int         solve_recipe_member(const char *text, size_t len, const char *marker, const char **why);
/* The `F` entry's sink field of a recipe that verifies an API record's witness (solver/endpoint.c) rather than
   fires a sink: no class of this file has the name, so solve_recipe_member refuses it as one it cannot fire. */
#define SOLVE_RECIPE_RECORD "api-record"
/* The recipe of the running candidate world when it verifies an API record's witness: the record's `F` entry over
   the flow's source, the head its delivery sits behind (or NULL), the `ngate` further sources it set, and the
   world's own entries as a fire's recipe states them. malloc'd, `*len` its length and `digest` its SHA-256.
   Asserts a candidate flow is switched in.
   Named residual. Not covered: a re-fire of such a recipe, which solve_recipe_member refuses. Next diff builds:
   its member seeded as the witness's verification flow under the session's marker, fired at the record's
   request. Absence shows as: a live verify of an API record answering that the recipe names no sink class. */
char       *solve_record_recipe(JSContext *ctx, const char *head, char *const *gsrc, char *const *gval, int ngate,
                                size_t *len, char digest[65]);
/* solve_recipe_member over the recipe of this instance's finding of (`src`, sink class `sink_name`); 0 when it
   holds none. */
int         solve_refire(const char *src, const char *sink_name, const char *marker);
/* The re-fire queued for recipe `digest` (64 lower-case hex) under `marker`, as Flow.cand_refire names it, or 0. */
int         solve_refire_named(const char *digest, const char *marker);
/* The recipe digest and marker of queued re-fire `refire` (a Flow.cand_refire), borrowed. */
void        solve_refire_name(int refire, const char **digest, const char **marker);
/* The recipe flow `f` is a re-fire's member of (its `cand_refire`), borrowed for the instance's life, or NULL. */
const struct Recipe *solve_refire_recipe(const struct Flow *f);
/* Queued re-fire `refire`'s recipe as its canonical text (recipe_write), malloc'd and `*len` its length: the bytes
   it was queued from, which a park document holds once for every member that names it. */
char       *solve_refire_text(int refire, size_t *len);
/* A park document's re-fire coming back: the one queued for `len` octets of recipe text under `marker`, or one
   queued now as solve_recipe_member queues it and standing seeded, since its members come back as the document's
   own records; `leaner` as solve_refire_leaner answered for it. Answers its Flow.cand_refire, or 0 with `*why` naming
   solve_recipe_member's refusal. */
int         solve_refire_resumed(const char *text, size_t len, const char *marker, bool leaner, const char **why);
/* Whether queued re-fire `refire` asks if a finding's proof holds with one of its acts left out: its fire is then a
   finding's proof of its own and is stated in `securitySinks`, never in `securityRefires`. */
bool        solve_refire_leaner(int refire);
/* A re-fire member the cold tier rebuilt (its `cand_refire` read back, its `dec_blob` at its chain's start) answers
   its recipe's forced arms again (decide_blob_answer). */
void        solve_refire_rebuilt(struct Flow *f);
/* The due point of the `i`-th of flow `f`'s recipe acts (recipe.h's `after`), from the replies its path consumed,
   malloc'd: what the person's world states of an act as it is performed (solver/act_record.c). */
char       *solve_act_after(JSContext *ctx, const struct Flow *f, int i);
/* Whether a queued recipe's member is still to be seeded: before a session begins, the session's only seeding. */
int         solve_refires_owed(void);
/* The running flow, a re-fire member, has left its recipe's path for the divergence rule's reason `why` (static):
   an observation its run made falsified an entry the recipe states. */
void        solve_refire_left(const char *why);
/* The re-fires with a verdict as a JSON array into `b`, each its marker, recipe digest, sink and source, then
   either its fire's `diverged` (the divergence rule's reason, absent for a re-fire), `poc`, `acts` where the
   fire states acts, and `attack`, or `left`: the reason the last member standing on the recipe's path left it
   or ended, with no fire. */
int         solve_refires_json(JsonBuf *b);
/* Registers the eval sink's seam and checks the @S tables. Call once at engine init. */
void solve_init(JSContext *ctx);
void solve_free(void);

/* eval(arg): a JS-context code-execution sink. innerHTML=arg: an HTML-context sink. Detection records the
   source; a candidate re-run executes/re-parses the injected value so firing can be observed. Each sink entry
   runs inside an analysis span (core/timing/thread_work.h), so nothing it does is charged to the running flow. */
/* THE JS ONE IS REACHED DIFFERENTLY FROM THE OTHER TWO, and the difference is OWNERSHIP rather than taste. A
   markup sink and a URL sink are HOST operations, so the browser component that performs one calls its
   detector directly. `eval` is not: 19.2.1 "eval ( source )" and 20.2.1.1.1 CreateDynamicFunction are
   ECMAScript intrinsics inside the engine, so this function is REGISTERED with it (JS_SetEvalSinkHook, from
   solve_init) and the engine announces every value offered to a program evaluation — direct eval in both its
   spellings, indirect eval, `new Function`, ShadowRealm.prototype.evaluate — beside HTML §8.7 Timers's string
   handler, which timer.c announces because that arm is the host's. Before that registration existed this function had
   ONE caller in the whole tree and it was the fixture, so solve_js.c's entire ECMAScript 12 derivation ran
   only when a test asked for it and a real page's `eval(prefix + attackerInput)` produced no finding.
   IT IS HANDED BOTH ARMS OF 19.2.1.1 STEP 2 and it needs both: unknown external input is not a String, so
   `eval(location.hash)` takes step 2 and is DETECTED here, while a candidate run's substitution makes the very
   same expression a real String whose bytes this function scans for its own locator and its own breakout.
   AND IT FIRES NOTHING — the engine compiles and runs those bytes the moment this call returns, which is the
   fire oracle §@S asks for. A modelled evaluation beside the real one runs every PoC twice. */
/* The kinds of code a policy refuses, one for each sink class whose breakout such code is. */
typedef enum { SOLVE_DOOR_NONE = 0, SOLVE_DOOR_MARKUP, SOLVE_DOOR_COMPILE, SOLVE_DOOR_NAVIGATION } SolveDoor;
/* A policy the running flow's document enforces has refused the `n` bytes at `source`, which were to run through
   `door`: `directive` is the directive that refused and `policy` the policy that holds it. Called by the check that
   refuses, so a search states what the browser itself answered. When the bytes hold the running candidate's
   witness, its search keeps the refusal, and its parked entry states it as `policyBlocks`. */
struct CspPolicy;
void solve_policy_refused(JSContext *ctx, SolveDoor door, const char *directive, const struct CspPolicy *policy,
                          const char *source, size_t n);
void solve_eval_sink(JSContext *ctx, JSValueConst arg);
void solve_html_sink(JSContext *ctx, JSValueConst arg);
/* Answers true where the running candidate emitted its measurement at this write, so its run ends here: a caller
   inside a step machine yields before it asks anything else, and the driver's offer parks the flow to retire. */
bool solve_url_sink(JSContext *ctx, JSValueConst arg);
/* A sink write, named by the call path the page's code stood on when it handed the sink its value
   (JS_RunningCallPathHash). `frames` 0 is host time, which no page frame names. */
typedef struct { int frames; uint64_t path; } SolveWriteSite;
/* The write the page's code stands at now. */
SolveWriteSite solve_write_site_here(JSContext *ctx);
/* The write of attribute `attr` of `el` (NULL for the Window) where its text runs or its address is navigated to: the
   page's call path where page code did it (`a.click()`), and at host time, where a person's act did, the attribute
   itself, by the element's creation name. The sinks below are announced at it. */
SolveWriteSite solve_write_site_of(JSContext *ctx, const lxb_dom_element_t *el, const char *attr);
void solve_eval_sink_of(JSContext *ctx, JSValueConst arg, SolveWriteSite at);
bool solve_url_sink_of(JSContext *ctx, JSValueConst arg, SolveWriteSite at);
/* The JS-context sink at a program's compile: the text of a classic script the attacker's server writes
   (HTML §8.1.4.3 Creating scripts' create a classic script compiles it whole, so its context is a Script's
   start), announced at `at`, the page write that parked the program's request, since the compile runs at host
   time where no page frame names it. Detected over the unknown answer where the request is declined; read for
   the probe and the breakout where a candidate's serve act answered it. */
void solve_program_sink(JSContext *ctx, JSValueConst text, SolveWriteSite at);
/* A candidate's program request its serve act answers, parked at the page write `at`: the candidate stands at
   that write, where its search's detection announced the program's compile over the unknown answer
   (solve_attacker_program_unknown), so a question it asks after the park and before the compile is past its
   recorded path, not short of its write. */
void solve_program_parked(SolveWriteSite at);
/* A script whose address is an unknown `address`, resolved against `base`, which this engine cannot fetch: a
   `<script src>` (HTML §4.12.1.1 prepare the script element) or an `import()` specifier (§8.1.6.7.3
   HostLoadImportedModule). Where the address's own bytes leave its host open, the program is the attacker's
   answer to that request (core/fetch/reply_source.h's reply_source_attacker of its display shape), which HTML
   §8.1.4.3 Creating scripts compiles whole, a classic script as a Script and a module script as a Module, so it
   is announced at the JS-context sink (solve_program_sink) at `at`, the page write that made the request. A
   candidate whose serve act answers the same request is announced at its delivery, at the park's write. */
void solve_attacker_program_unknown(JSContext *ctx, JSValueConst address, const char *base, SolveWriteSite at);
/* A request whose scheme and host an attacker source decides (solver/endpoint.c's mint), with `url` the address
   the page handed it, `base` the document base URL it resolves against and `at` the page write that composed
   it, which a door whose request is made in a later task or microtask carries from where it was started:
   detected on an exploring flow, and read for the context probe on a candidate run of the request class. */
void solve_request_sink(JSContext *ctx, JSValueConst url, const char *base, SolveWriteSite at);
/* The payload the running flow delivers as an @S candidate (borrowed), NULL for any other flow. */
const char *solve_candidate_payload(void);
/* The running candidate's click found no point of its target a person could click (no box with an area, or none that is
   visible, unclipped and takes the pointer): the search keeps it as its `why`, and the candidate ends at its caller's
   next yield. */
void solve_click_unreachable(void);
/* Whether the running world proves a record by the acts it performs, an @S candidate's or a witness verification's, so
   that a click in it is one a person can perform. */
bool solve_click_proves(void);
/* URL §4.4 URL parsing: the basic URL parser ran over `input` (`len` bytes) against `base` (NULL for none) and
   returned `out` (NULL for failure). Kept on the running candidate when its input holds the candidate's payload, so
   a URL-context sink's witness is read at the earliest parse those bytes entered, and learned as a request search's
   witness where its probe failed the parse of the address. Called by core/url's url_parse,
   the parser's one entry without a state override. */
void solve_url_parsed(const char *input, size_t len, const UrlRecord *base, const UrlRecord *out);
/* …and its fire: a candidate run's request leaving the engine (solver/request_observe.h). */
void solve_request_parked(JSContext *ctx, const FetchRequest *req);
/* The attacker's answer to a request: `reply` the attacker-server base source its body is
   (core/fetch/reply_source.h's reply_source_attacker), named while its address is unknown, and `address` the
   identity the request class searches that address under (the source a search over it is keyed by). A search
   at `reply` delivers the request class's fire for `address` as its address link. Both borrowed. */
void solve_attacker_reply_named(const char *reply, const char *address);
/* The attacker-server base source whose bytes the attacker's server answers the request `method` `url` with in
   the running world, or NULL where its candidate holds no serve act for it: the act its search's address link
   states, or a re-fire's recipe `S` entry. Borrowed. */
const char *solve_attacker_serve(const char *method, const char *url);
/* The request the running world's serve act for the attacker-server base `src` answers: its URL, and its method
   in `*method`; NULL where it holds none. Borrowed. */
const char *solve_attacker_serve_url(const char *src, const char **method);

/* …AND THE SAME PAIR OF DECISIONS FOR A HOST ALGORITHM THAT TURNS A STRING INTO CODE ITSELF. Announces `handler`
   at the JS-context sink UNCONDITIONALLY and returns the program TEXT (owned) that algorithm should compile, or
   JS_UNINITIALIZED when there is no program in it.
   THEY ARE ONE OPERATION BECAUSE SPELLING THEM APART IS THE DEFECT. Announcing and "is there a program here"
   are the same question asked twice, and a caller that asks them separately answers them differently: the arm
   that had no program announced and queued nothing, the arm that HAD one queued it and announced nothing, and
   the result was exactly half a search — detection worked and every candidate run after it was invisible, so
   the ladder's own honest record read `witnessed:0` for ever and the search parked at probes == payloads with
   nothing left to try. That is the same shape the engine's own seam states in reverse ("the announcement is
   unconditional and is not the alternative to running the program"), and the only way a caller cannot get it
   half right is for the program text to come OUT of the announcing operation.
   WHY A HOST ALGORITHM IS A STRING-TO-CODE SINK WITHOUT BEING AN ECMAScript EVAL. HTML §8.7 Timers's timer
   initialization steps check a string handler at step 1 — 1.4's get trusted type compliant string over
   TrustedScript, then 1.5's "EnsureCSPDoesNotBlockStringCompilation(global's relevant realm, « », handler,
   handler, timer, « », handler)", the CSP gate a page opts into with `unsafe-eval` and the same one `eval`
   passes — and step 9's task creates a classic script from it and runs it. The spec says the equivalence itself, in the
   note under substep 9.8.6.2: "The effect of these steps ensures that the string compilation done by
   setTimeout() and setInterval() behaves equivalently to that done by eval()." So the value is a JS-context
   sink for the same reason `eval`'s argument is, and it is the SINK_EVAL class: the same CSP and Trusted Types
   questions, asked through core/html/ensure_can_compile_strings.h.
   AND IT IS NOT THE ECMAScript SEAM, WHICH IS WHY IT IS A SEPARATE ENTRY RATHER THAN A CALL INTO ONE. What
   §19.2.1.2 HostEnsureCanCompileStrings covers is §19.2.1.1 PerformEval step 5 and §20.2.1.1.1
   CreateDynamicFunction step 11, and §8.7 performs neither — it reaches CSP directly and then runs a plain
   classic script, whose compile is JS_EVAL_TYPE_GLOBAL — so the engine's own two-sided `is_sink`/`announced`
   assert, which fires when a compile that IS an eval arrives unannounced, would be answered YES by a program
   that is not one. This entry therefore announces and returns text and touches THAT latch not at all; it
   raises its own, below, whose consumer is the host site that compiles. (The reason written here used to be
   that "a host algorithm queues a task between the two", and that stopped being true when §8.7's create-and-run
   moved into step 9's task: the announcement and the compile are now adjacent statements of one stage. The
   reason that survives is the one about the eval TYPE, which is a fact about what the two latches ask.)
   STEP 2's DECISION IS THE SOLVER'S TOO. A concolic carrying a STRING example is a source (§solver: the triple
   rides the value and every operator runs the real operation on the concrete), so a handler this engine has an
   example for names a real program and is returned as one — the same answer the engine gives `eval`, which is
   what the note above requires. A concolic with no example, or one whose example is not a string, names no
   program: nothing is compiled and there is nothing to drop. */
JSValue solve_eval_sink_source(JSContext *ctx, JSValueConst handler);

/* …AND THAT SEAM'S COVERAGE, TAKEN ONCE PER PROGRAM THE HOST COMPILES OUT OF A STRING. Answers 1 iff the
   bytes about to be compiled are the ones the call above just returned, and CLEARS itself in the answering — so it is
   read into a local and asserted, never spelled inside a DCHECK, whose condition a release build does not
   evaluate at all and would leave raised for the next program.
   IT EXISTED BECAUSE THE ARM WAS ABOUT TO MOVE, AND THE ARM HAS MOVED — which is the case it was built for
   and not a reason to retire it. §8.7 Timers puts the script's create-and-run inside step 9's task (the fire's
   steps, not the set's), and
   core/timing/timer.c performed them at the SET, queueing the program through a host edge whose own body took
   this latch. Relocation is exactly the shape in which an announcement gets left behind — the queue call
   travels, the detector call does not, and nothing breaks: the timer still fires, the page still runs, and
   every candidate run after it is silently invisible again. It did not happen, because the assert is at the
   CONSUMER: the consumer is whoever turns those bytes into a program, that is now the task machine's own
   JS_Eval, and the DCHECK moved to stand over it. A route added later FIRES here instead of quietly widening
   the old wrong answer. */
int solve_eval_sink_announced(void);

/* After detection, SEARCH breakout candidates for every recorded source: inject each at the source, re-run the
   REAL program (`rerun`), and record the first that FIRES as the replay-verified PoC. */
/* SEED one candidate flow per (detected sink, breakout) onto the ONE frontier — the re-fire is a FLOW, never a
   driver that runs the program to completion beside the BFS.
   IT IS A CURSOR, NOT A LATCH, and that is what a DERIVED breakout needs: a markup sink's breakouts do not
   exist when it is detected, they are constructed from a probe run that has to HAPPEN first, so the search
   grows after it has already been seeded once. Everything past the cursor is taken, so nothing is seeded twice
   and nothing appended later is missed — the two halves the old `if (tried) continue` could not both say. */
int  solve_seed_candidates(JSContext *ctx);   /* seeds whatever each search has added since last time */
int  solve_seeds_owed(void);   /* whether solve_seed_candidates has a payload to consider; it may still withdraw it */
long solve_seed_visits(void);  /* `seedVisits`: the searches the seeding visited, over the instance */
long solve_seed_ready(void);   /* `seedReady`: those of them that held a payload they could seed */
/* The frontier has no member left to run: lifts the wait of the searches a page keeps extending (solve.c's
   search_seeds_from) for the next solve_seed_candidates, and answers whether that gives it a payload. */
int  solve_seeds_release(void);
/* How many candidate flows this document has seeded in total. Each one RE-RUNS the page, so this number times
   the page's cost is most of what an @S search spends — and it is what says whether a run got slower because
   there were more searches or because each search grew. */
int  solve_candidate_count(void);
/* The engine work retired when this session's first fire-verified finding was recorded, or -1 before one. */
int64_t solve_first_fire_work(void);
/* THIS SEARCH'S BYTES JUST ENTERED THE PAGE'S OWN PROGRAM — reported by the component that performs the
   substitution (solver/concolic.c's concolic_deliver), because that is the only site on the runway that can
   state it: every other number a parked entry carries is observed AT a sink, and §@S(i) wants an observation
   strictly before the thing it is a distance to.
   IT IS THE REPORT'S COUNT AND NOT THE FLOW'S RUNG. flow_observe_rung records the same event as
   FLOW_RUNG_DELIVERED — the COMPARATOR, monotone per flow, re-earned across a park, read at the pick; this is
   a COUNT on the SEARCH, which orders nothing, outlives the flows that produced it, and is the only one of the
   two a reader ever sees. §@S(ii) is why they are two quantities and not one.
   CALLING IT IS NOT OPTIONAL FOR A SECOND SUBSTITUTION DOOR: solve.c's two sink entries assert that a search
   measuring bytes in a sink's string has recorded at least one substitution, so a door that does not report
   here fires there rather than making the report quietly say the runway was never left. */
void solve_observe_substitution(struct Flow *f);
void solve_flow_begin(struct Flow *f);
/* The switched-in flow `f` has composed its delivery (Flow `compose`, delivery_compose_step): its consumer takes
   the values (a witness verification's queue entry, or an @S candidate and the search that awaits it), the
   composition is freed, and the delivery is installed as a switch-in installs one, before any page code runs. */
void solve_flow_composed(struct Flow *f);
void solve_flow_end(struct Flow *f);
/* The two other edges of a search's flow population, beside the seed and solve_flow_end: an arm a fork minted off
   a candidate flow, called once the fork has copied the substitution onto `sib`, and a candidate flow retired
   without finishing (engine.c's FLOW_STEP_RETIRED arm), called before its release. Both ignore a flow that is no
   sink search's, as solve_flow_end does. */
void solve_flow_forked(const struct Flow *sib);
void solve_flow_retired(const struct Flow *f);
/* Whether candidate `f` has not yet stood at a write of its search's call path: its recorded route, which ends at one,
   has not been met to its end. 0 for a flow that is no sink search's, and for a search whose write no page frame
   names. */
int solve_candidate_short_of_write(const struct Flow *f);
/* Candidate `f` left its recorded path (decide.c's dec_leave_path). Short of that write, its search takes the next path
   that reaches the sink in this one's place. Ignores a flow that is no sink search's. */
void solve_candidate_left(const struct Flow *f);

/* THE DELIVERY ROOT OF THE SEARCH A LIVE CANDIDATE BELONGS TO — the PARK's half of what the call below is the
   RESUME's half of, asked at the moment cold.c writes that candidate's recipe.
   THE ROOT IS A FACT ABOUT THE SEARCH AND NOT ABOUT THE FLOW, which is why a candidate does not carry one: one
   sink's N candidates have ONE root between them because cand_learn_root refuses a second (a derivation UNIONS
   its operands' roots, so one injection identity can arrive with one root or with two), and a copy on each Flow
   would be N owned strings whose only content is that they are equal — plus a dup obligation
   at every clone, park and free site. The park DOCUMENT still writes one per record, and that is a different
   thing: a record is rebuilt alone, by a session that has nothing else, so it has to be whole.
   Aborts rather than answering for a candidate whose search this session does not hold, or for a search that
   never learned its root — this is the last moment either fact exists in this process. */
const char *solve_candidate_root(const struct Flow *f);
/* The minimal input classes the running search's route holds over each attacker source, as text
   solve_resume_candidate reads back (owned), or NULL where no exploring flow has read them. They come from the
   constraints of the flow that detected the sink, which a resumed candidate does not carry. */
char       *solve_candidate_inputs(const struct Flow *f);

/* A PARKED @S CANDIDATE IS COMING BACK — the cold tier's one call, and it does the whole of what a resumed
   candidate needs this file to know. It answers the sink table's OWN pointer for `sink_name`, which is what
   re-binds a class that crossed the tier by NAME (a `fire.sink` is a pointer into static storage with no
   identity outside the session it was minted in), and it re-registers that sink as PENDING and already-TRIED
   once — OR it REFUSES the record, which is the fourth thing and the reason the payload is an argument.
   ALL FOUR OR NONE, WHICH IS WHY IT IS ONE CALL AND NOT FOUR.
     - The pending list is rebuilt by DETECTION, and a VERIFYING flow does not detect (solve_eval_sink and its
       siblings take the candidate branch and never call add_pending). So a resumed candidate that finished
       before any exploration flow had re-reached its sink would hand record_sink a finding for a sink it has
       never heard of, and that assert would be right to fire.
     - And the COUNT has to move with it: `tried` is the whole of what makes solve_seed_candidates idempotent,
       so a resumed candidate that did not raise it would be seeded a SECOND time out of the table, and the
       frontier would grow by one duplicate per visit — precisely what the park's write-once assert exists to
       prevent, arriving through the other door.
     - And the ROOT arrives with them, because a resumed candidate opens its search HERE and a verifying flow
       never detects, so nothing else in the resuming session has a value to read one off. Without it the entry
       stood at NULL and every emit of that search — the parked entry AND a fire-verified PoC taken off it —
       hit emit_delivery's assert: the whole @RESULT aborted in dev, and in release the envelope rendered the
       silence that MEANS "no component carries these bytes to the victim" over a payload whose delivery the
       ended session knew exactly. It crosses as the 'c' record's own field; see cold.h's grammar.
     - And the PAYLOAD arrives with them, because learning the root is what makes the payload ANSWERABLE and
       this is the only moment both are in one hand. cand_learn_root seeds the search's delivery table from the
       root's carrier declaration, so the instant after it runs these bytes can be asked about — and a record
       written by a build that PREDATES that narrowing names a payload carrying a byte the carrier can neither
       percent-encode nor hold. Handed the root and not the bytes, this door registered such a record as a live
       candidate and the whole session then rested on concolic_deliver's abort to notice, one document re-run
       later, with the crash naming the delivery site rather than the record. It is refused HERE, against the
       same delivery table the seed door asks of a freshly derived escape (solve_delivered_refuted, since the
       bytes were derived under an earlier session's measurement).
   Returns the table's pointer, or NULL for a record this session declines — and the two NULLs are different
   facts the caller must not merge. A sink-class NAME this build's table does not have is a residue written by
   a build whose classes this one has dropped, and it ABORTS in dev before returning. A refused PAYLOAD is not
   a residue and not an error: the record is well-formed, this build's carrier rules have simply moved past the
   session that wrote it, so it is withdrawn quietly, counted as `resumed_withdrawn`, and NEITHER `tried` nor
   `resumed` moves for it — those count candidate RUNS and a withdrawn record has none. The caller drops the
   candidate fields and keeps the FLOW: the recipe outlives the bytes, so the path comes back as an ordinary
   exploration flow that re-detects the sink and re-opens the search against the table this call just
   narrowed. See cold.c's 'c' arm, which is the one caller. */
struct FlowCandWrite;   /* the write the record names (solver/flow.h); its `search` is written where it is accepted */
const char *solve_resume_candidate(const char *src, const char *root, const char *sink_name,
                                   const char *payload, struct FlowCandWrite *w, const char *inputs);

/* EVERY DETECTED SINK as a JSON ARRAY (caller frees). Two entry shapes, because a sink is in one of two states
   and they must never be confused:
     fire-verified  `{"sink":..,"source":..,"poc":..,"firesOn":..[,"requestLeft":{..}],"searched":N
                      [,"deliveryProbed":B][,"sourceEncodes":".."]
                      [,"sourceDelivers":".."][,"delivery":".."][,"deliveryPrefix":"#"][,"deliveryKey":".."]
                      [,"precondition":".."][,"principalDemand":".."][,"principalPins":[..]][,"originCandidates":[..]]
                      [,"pinnedSources":[..]],"assumes":[..],"inputClass":[..]}`
     unfired search `{"sink":..,"source":..,"search":"parked"|"over"[,"why":".."],"writes":Q,"tried":N,"resumed":R,"resumedWithdrawn":RW,
                      "reached":M,"turns":T,
                      "substituted":D,"sinkStrings":X,"runwayPerMille":R2,"survived":S,
                      "survivedOf":L[,"survivedAt":A,"survivedTo":O],"escaped":E[,"fires":F][,"witnessed":W]
                      [,"deliveryProbed":B],"probes":P,"payloads":[..],
                      "survivedBy":[..],"withdrawn":[..]
                      [,"sourceEncodes":".."][,"sourceDelivers":".."][,"delivery":".."][,"deliveryPrefix":"#"]
                      [,"deliveryKey":".."][,"precondition":".."][,"principalDemand":".."][,"principalPins":[..]]
                      [,"originCandidates":[..]][,"policyBlocks":[{"directive":..,"policy":..,"poc":..},..]]
                      [,"senderDemand":[[..]..]][,"firedUnderUndeliveredSource":U][,"firedUnstated":U,"missing":".."]}`
   The parked shape exists because absence is never a "safe" verdict: a sink an attacker source REACHES is
   reported whether or not its breakout has been solved, and it carries how far the search got plus the source's
   own declaration. There is deliberately no "verified":false — the entry states what was searched, never that
   the sink is safe.

   An arrival behind an unforgeable check is a parked search too. An exact equality against `event.origin` pins
   the attacker's principal, so the sender must be a document at that origin: an attacker reaches the sink
   through a gadget there, a document of that origin that itself posts attacker-influenced bytes. The detection
   records the pin as the search's `senderDemand` and does not open the search on that path, so a parked entry
   with `tried:0` and a `senderDemand` is a search waiting on a sender rather than on the scheduler. A sibling
   flow reaching the same sink without the demand still opens it. An array for the same reason the @H surface
   is one — result.h owns the document.

   How far the search got is two numbers. `tried` is raised where a candidate is seeded; `reached` where a
   breakout's own bytes arrive at this sink. `tried:5,reached:0` is five flows not yet explored far enough;
   `tried:5,reached:5` is every breakout delivered and none breaking out: opposite verdicts, opposite work.
   `reached` is a report counter, not the WFQ's crossing. Every arrival raises it, including a spelling
   `withdrawn` marks (its bytes did arrive). The ledger rung is a distance to firing, so it is not paid for an
   arrival the search has measured cannot fire; solve.c keeps the two as separate state.
   `reached` COUNTS BREAKOUTS AND NOT CONTEXT PROBES, and the distinction is the whole value of the field: a
   probe carries an inert locator and cannot fire by construction, so counting its arrival makes `reached:1`
   mean either "the probe got here and the breakout has not run" or "the breakout got here and failed" — the
   two readings the field exists to separate.
   `witnessed` IS WHERE A DERIVED CLASS'S PROBE ARRIVAL IS STATED, and this paragraph used to say the arrival
   "is already stated by `payloads` holding more entries than the probes it opened with (its breakouts exist
   only because a probe returned them)". That is an implication read BACKWARDS: breakouts do imply an arrival,
   and their ABSENCE implies nothing whatever, so `probes == payloads` was carrying two opposite facts under one
   spelling — the probe has not reached the sink yet, and it reached it and the state its bytes landed in has no
   exit this source can carry. The first is the same distance question `turns` and `survived` are asked for; the
   second is the joint solve's CORRECT and final answer for a percent-encoded source, and is what the markup
   sink fed a raw fragment reports. §@S forbids leaving those behind one number, and names the tell exactly:
   a rung whose absence and whose zero read alike. So the arrival is counted where it happens — one entry per
   DISTINCT sink write the probe was observed at, deduped by the string itself, because a page that renders one
   template twice read one context and a page with two templates read two.
   ABSENT WHERE THE SEARCH HOLDS NO PROBE, read off its entries: a single-context class runs no context probe,
   and a search no detection has opened (waiting on a sender, or rebuilt by the cold tier) has pushed none yet.
   `0` there would state that a probe the search does not hold failed to arrive.
   `turns` IS THE THIRD, AND IT IS WHAT MAKES `reached:0` READABLE AT ALL. Seeded, arrived and SCHEDULED are
   three different facts: `tried:2,reached:0,turns:0` is a search the WFQ has never once given the thread to,
   and `tried:2,reached:0,turns:900` is one whose flows have run and have not got as far as the sink. The first
   is a scheduling question and the second a distance-through-the-document one, they take opposite actions, and
   with two numbers they were the same report.
   `substituted` AND `sinkStrings` SPLIT THAT SECOND FACT INTO THE THREE IT WAS STILL SAYING AT ONCE, and they
   are the two OBSERVATION COUNTS beside the best-so-far quantities below. A ratchet reports the furthest
   anything got and is structurally silent about how many times it LOOKED, so `turns:900,reached:0,survived:0`
   was one number over three opposite instructions:
     `substituted:0`                — the runs ended before their own SOURCE READ, so the bytes never entered
                                      the page's program at all. A question about the PATH in front of the
                                      source: a gate is turning these flows away. Neither the payload, the
                                      filter nor the sink is implicated, and no field could say this before.
     `substituted:D,sinkStrings:0`  — the bytes DID enter the program and no code-execution sink has run while
                                      they were live. The distance-through-the-document question.
     `sinkStrings:X,survived:0`     — X sinks EXECUTED and not one byte of the candidate was in any string
                                      they were handed. A question about the PAYLOAD, and the opposite work
                                      from the line above it.
   §@S names that tell exactly — a rung whose ABSENCE and whose ZERO read alike — and `survived:0` was both.
   `runwayPerMille` IS THE ONE BENEATH BOTH OF THEM AND IS THE ONLY NUMBER HERE OBSERVED STRICTLY BEFORE THE
   SOURCE READ. All three states above begin at or past it, so `substituted:0` — the positive statement that
   these runs ended before their own source read — was itself two facts under one spelling:
     `runwayPerMille:0`     — the candidates held the thread and consumed NONE of their own recorded path. A
                              question about what turns a replay back at its first arm.
     `runwayPerMille:~1000` — they consumed all of it and the source read is still ahead. The distance
                              question, AND the statement that the fitness rung below FLOW_RUNG_DELIVERED is
                              saturated and directing nothing further, which is §@S(i)'s objection one level out.
   It is the report's copy of flow.h's `cand_replay` — the fraction of a candidate's recorded decision path
   this run has REPLAYED, written by flow.c's flow_observe_replay from dec_replay one arm at a time, monotone
   per flow, pinned to 1.0 at the delivery by flow_observe_rung, and until now read by flow_distance and by
   NOTHING ELSE. Held as the search's BEST over its candidates, like `survived`, because the record outlives
   every flow; sampled where solve.c has a seam on a candidate (the switch-in and the finish), which under-reads
   a candidate parked mid-runway and can never over-read. IN THOUSANDTHS, with the unit in the key, because
   every other number here is a count. A FRACTION OF DECISION ARMS AND NOT OF STATEMENTS: a short recorded path
   saturates it while the source read is still far away in program order, which is a property of the comparator
   itself and is exactly what the saturated reading above says out loud.
   `runwayArms`, `runwayWalked` AND `runwayOf` ARE WHAT MAKE THAT ZERO READABLE, and they are three different
   questions rather than three spellings of one. `runwayArms` is the length of the path cand_learn_path FROZE
   for the route this search stands on, so 0 says the detecting flow decided no branch at all and every candidate began on nothing —
   the fraction above is then a tautology and the work is at the DETECTION. `runwayWalked`/`runwayOf` are the
   best reading actually TAKEN, held as the two halves the thousandths round away: `(int)(frac*1000+0.5)` is 0
   below one part in two thousand and decide.h records replay depths of 8000, so `runwayWalked:3` beside
   `runwayPerMille:0` is the rounding and `runwayWalked:0` beside it is a replay that took no arm. `runwayOf`
   is that reading's own denominator (`dec_total()` when it was taken) and is NOT `runwayArms`, which an arm
   forked off a candidate can exceed by the slots its own fork appended. Below the delivery the three
   reconcile — `runwayPerMille == round(runwayWalked/runwayOf*1000)` — and past it they part, because the
   thousandths carry flow_observe_rung's pin (a policy, "BY DEFINITION AND NOT BY OBSERVATION") and the pair
   is only ever an observation.
   `substituted` IS OBSERVED AT THE SOURCE READ, which is what §@S(i) asks for of everything above it; `sinkStrings` is observed where the survival fraction is, class-independently,
   so it counts every code-execution sink write during this search's candidate runs and not only its own class's.
   BOTH ARE COUNTS AND NEITHER IS A RUNG: nothing about the WFQ moves at either write, so §@S(ii)'s ledger and
   the flow's comparator are untouched. `substituted` counts SUBSTITUTIONS rather than distinct candidates (a
   page that reads its source in a loop delivers many times in one run) and `sinkStrings` counts STRINGS rather
   than arrivals — `reached` is the one that counts a breakout arriving at its own sink. In both the ZERO is
   what is load-bearing, which is why both are emitted unconditionally and neither has an absent form.
   `survived`/`survivedOf` AND `escaped` ARE THE TWO MIDDLE RUNGS, and they are the fields that make the other
   three actionable rather than merely different. §@S says the search is "DISTANCE-DIRECTED (a fitness of
   {filter-survived, sink-reached, context-escaped, handler-fires} the WFQ reads)"; only the second and fourth
   of those had an observation site, and BOTH of them are at or past the sink, so a candidate's reward was 0
   for its entire runway and nothing could prefer a near-miss to an unstarted flow.
   `survived` is the LONGEST CONTIGUOUS RUN of a candidate's own bytes that has ever been seen in a string a
   re-execution handed ANY code-execution sink, and `survivedOf` is the length of the candidate that achieved
   it — held as a pair rather than a ratio because the card has to be able to say WHICH numbers. A run and not
   a tally: an escape is a SEQUENCE, so twelve of its bytes scattered are worth nothing and four adjacent are
   worth something. It answers the question `reached:0` could not: `turns:900,reached:0,survived:11,
   survivedOf:14` is the page's own FILTER eating the candidate eleven-fourteenths of the way in, where
   `reached:0` alone said only that no whole breakout arrived. They took opposite work and were one report.
   ITS OWN ZERO IS NOT A THIRD READING OF THAT KIND, and this paragraph used to give it one ("a document
   nobody has explored far enough"). A best-so-far cannot say how many times it looked, so `survived:0` is
   read with `substituted` and `sinkStrings` above or not at all — the sentence it used to carry alone is one
   of the three those two separate, and it was the wrong one for the other two. §@S(2)'s other forms — dropped, escaped, re-encoded — are not separate numbers here on purpose: a
   byte the page re-encoded cannot break a sink out of its context, so for a FITNESS it is exactly "did not
   survive", and reporting `&lt;` as a surviving `<` is the false-PoC direction.
   `survivedAt`/`survivedTo` ARE WHERE THAT RUN IS, AND THEY ARE THE HALF THE PAIR ABOVE STRUCTURALLY CANNOT
   SAY. `survived`/`survivedOf` is a SIZE, and every mutation of a near miss is a question about a POSITION:
   `survived:11,survivedOf:14,survivedAt:0` is a payload whose TAIL the page cut — the escape opened and its
   terminator never arrived — while `survived:11,survivedOf:14,survivedAt:3` is one whose HEAD it ate, so the
   escape never opened at all. Identical gap, opposite segments, opposite work, and one report until now.
   `survivedAt` is the offset into the CANDIDATE at which the recorded run begins (so what is outside it is
   what died) and `survivedTo` is where that run was found in the string the sink was handed — §@S(2)'s "which
   bytes survive to which positions" read literally, and §@S's named input to the step that follows a near miss
   ("which segment died and where the rest landed").
   THEY EXIST BECAUSE THE OBSERVATION ALREADY DID AND NOTHING READ IT. solve_filter_survival has always
   reported both, and its own two-sided assert RE-READS the bytes at them, so they were computed and verified
   on every observation and then discarded with the C local that held them — §@S: "an observation with a
   computed writer and no reader is not a mechanism". That is the mirror of the read-with-no-writer defect and
   is harder to see, because nothing was absent, nothing defaulted, and the numbers were real.
   ABSENT TOGETHER WHENEVER `survived` IS 0, decided on the RUN and never on the offset: 0 is a real and common
   offset — the commonest one — so a 0 emitted for a search that has observed nothing would state that a run
   nobody has seen begins at the candidate's first byte. Same shape and same reason as `fires` and `witnessed`.
   `escaped` is how many arrivals reached an EXECUTABLE position, which is the fact between ARRIVING and
   FIRING and which nothing measured. Each class answers it from its own language: the eval sink asks the same
   ECMAScript §12 "ECMAScript Language: Lexical Grammar" scan that built the escape whether the marker now
   BEGINS an input element; the markup sink reads the marker out of an auto-firing handler in the real parse it
   already runs (HTML §8.1.1 Introduction lists "event handler content attributes" among the mechanisms that
   cause author-provided executable code to run); the URL sink asks whether the delivered address survived as a
   `javascript:` one, which for a single-context sink IS the escape. It is NOT `fires`, which counts every
   auto-firing handler in the parse INCLUDING the page's own template markup — so `escaped:0` is a statement
   about the PAYLOAD and `fires:0` is only sometimes one. Every state the scan cannot decide answers 0: an
   escape is never claimed on a scan that could not be made, because a rung that over-claims promotes a
   candidate that cannot fire while one that under-claims merely leaves it where it was.
   `survivedBy` IS `survived` PER CANDIDATE, one entry per `payloads` entry and in the same order, and it
   exists because the ratchet that makes `survived` cheap is also what blinds it. `survived`/`survivedOf` is
   the search's BEST, so it saturates at a full-length run the instant ANY candidate lands intact and can no
   longer say WHICH one did — and for a derived class the candidates are an inert context PROBE and the
   breakouts built out of what that probe observed, two flows whose only difference is these bytes. So
   `survived:16,survivedOf:16` beside `reached:0` is exactly the reading the pair cannot resolve, and
   `survivedBy:[16,0]` resolves it: the probe's bytes reached a sink and the breakout's never did, which is a
   question about the SECOND traversal, while `[16,9]` would say the breakout travelled and something after
   arrival is the problem. A ZERO is a real value each entry must be able to say, and a candidate whose payload
   this session's record does not hold contributes to `survived` and to no column here, because there is no row
   of this session's for it. The COLD TIER is the one producer of such a candidate — a resumed one's bytes ride
   the resumed FLOW rather than the record, which is the same reason `payloads` can be empty beside a non-zero
   `tried` — and it is a fact about the PAYLOAD rather than about the flow: where this session's own derivation
   independently constructs the same string, that is one payload and therefore ONE row, which both flows write,
   exactly as two seeded flows carrying identical bytes would (push_breakout dedups by text for the same
   reason). What has no row is bytes this session never held, never the fact of having been resumed.
   `withdrawn` IS THE THIRD COLUMN OF THAT SAME TABLE, and it exists because the row it describes is otherwise
   the exact report of its own opposite. The deliverability table a breakout is constructed under is MEASURED,
   by a delivery probe that has to run, so it narrows AFTER escapes have already been queued: a spelling built
   while everything still delivered can be one this search's own observation later contradicts. Such a spelling
   is WITHDRAWN — never seeded, so it never raises `tried` and its `survivedBy` entry stays 0, which is
   byte-for-byte what a breakout that WAS run and travelled nowhere reports. Those are opposite verdicts taking
   opposite work: `survivedBy:0, withdrawn:0` is the page's own code eating a candidate the search should keep
   mutating, and `survivedBy:0, withdrawn:1` is the SOURCE's percent-encode set making this exit unsatisfiable
   by construction, which is the joint solve's correct and final answer for that spelling. It is also the
   arithmetic that keeps `tried` and `payloads` readable together — `tried` counts the entries NOT marked here,
   plus any candidate resumed out of the cold tier whose bytes this session's own search never constructed, and
   which therefore has no row at all. `resumedWithdrawn` IS OUTSIDE THAT SUM AND IS NOT A THIRD TERM OF IT: a
   parked record this build refuses (solve_resume_candidate, on the root's carrier declaration) never becomes a
   candidate run, so it is in neither `tried` nor `resumed` and adding it would count a run that did not
   happen. It is emitted beside them because the three states — nothing was ever parked here, something was
   parked and ran, something was parked and this build's carrier rules refuse it — otherwise share the one
   answer `tried:0,resumed:0`, and that answer is read below as a positive statement about the columns.
   `resumed` IS THAT SECOND TERM, and until it was emitted this arithmetic
   was one a reader could not perform: the sentence named two quantities and the record carried one, so
   `tried:6` beside `payloads:[]` read identically as a cross-session search whose every run was rebuilt from a
   park document and as a producer that had dropped a field.
   `resumed` IS ALSO WHAT LICENSES THE IMPLICATIONS READ OFF THE THREE COLUMNS ABOVE. Each of them — a
   `survivedBy` zero, a `withdrawn` flag, and `probes == payloads` beside a non-zero `reached` — is a statement
   about the runs this search has had, and each is sound exactly while every one of those runs IS a row here. A
   resumed candidate is the one run that is not: its bytes ride the FLOW, so a search holding nothing but its
   own probes really can report a breakout ARRIVING, which is the opposite of what the probes-only reading
   says. `resumed:0` is therefore the positive statement that the columns are complete, and it is emitted
   unconditionally because that zero is the load-bearing value.
   WITHDRAWING IS PRUNING A CONTRADICTED ARM AND NOT A BOUND: no count, no age, no retry limit and no seen-set
   decides it — only whether a positive observation of this search's own says these bytes do not arrive, and
   the table narrows solely on evidence (an unobserved byte keeps its arm). A PROBE is never marked: the
   context probe is inert ASCII and the delivery probe is built OUT OF the bytes in question, so both are the
   instruments the measurement is made with rather than escapes made under it.
   `payloads` IS THE ONE FIELD THAT IS NOT A COUNT, and the search's most common state is the one
   that needs it: a breakout that ARRIVED and did not fire is a question about the BYTES, and no quantity
   answers it. The LEADING entries of a derived class are its probes — the inert context probe, and beside it
   the delivery probe where the source declares a percent-encode set for that probe to measure — and each is
   one of the runs `tried` counts, so omitting them would make the list disagree with the count; they are told
   apart by carrying no marker.
   `probes` IS HOW MANY OF THEM THOSE ARE, and it is what makes the sentence above READABLE rather than merely
   true. `payloads.length > probes` is exactly "this search has constructed an escape"; equal is the state
   nothing else in the record can express — the derivation RAN and built nothing, because the bytes an escape
   needs cannot arrive through this source at all. That is not a thin reading, it is the difference between
   two opposite instructions: an `innerHTML` sink fed the RAW fragment reports `turns:2, reached:0,
   survived:14, survivedOf:14`, from which a reader concludes the page's FILTER ate a breakout or the flows
   never re-traversed the document, and BOTH are false — the fragment percent-encode set holds every byte the
   escape needs, the delivery probe measured that none arrives, and the search correctly has nothing to try.
   The consumer may not re-derive it: the probe is told apart by carrying no marker, the marker vocabulary is
   this engine's, and reading it off the ORDER would be a view restating a producer fact it cannot check.
   UNCONDITIONAL, and `0` is a real value: a single-context class states its written-down vectors at detection
   and has no probe, so `probes:0` says every entry in the list is an attack.
   `fires` SEPARATES A SOLVER FAILURE FROM A SCHEDULING ONE, because ARRIVING at a sink is not reaching an
   EXECUTABLE position. A markup breakout becomes a program only if the real parse put its marker in an
   auto-firing handler and a URL one only if the delivered address survived as a `javascript:` URL, so
   `reached:1,fires:0` says the source's own transform defeated it (the fragment set encodes `<`, the markup
   parses as text) while `reached:1,fires:1` says the program exists and has not been run yet, which is the
   flow's sequence and not this file's. ABSENT for an eval sink: that class evaluates its own argument, so
   there is nothing to queue and a 0 would read as "nothing executable" when it means "nothing to count".

   THE FIRED ENTRY IS §S(d)'s REPRODUCTION ENVELOPE, and every field of it is a POSITIVE statement whose ABSENCE
   is equally positive — never a gap to be read as a default:
     `searched`     how many candidate runs the search took to fire — the one progress number that survives
                    success. A search that fires stops emitting the parked shape, so `tried`/`turns`/
                    `survived`/`escaped` all vanish at the moment they stop being about a search in progress
                    and start being the cost of a REAL exploit; without this a reader cannot tell a PoC that
                    fell out of the first written-down vector from one that took a probe, a derivation and
                    forty re-runs. ALWAYS present — every finding has a search behind it (record_sink asserts
                    the twin), so absence here would be a third state rather than a fact.
     `firesOn`      what makes the PoC RUN, off the sink's own fire oracle: "sink-evaluates" (the sink executes
                    the string where it stands), "parse-insert" (an auto-firing handler in markup, at insertion,
                    no interaction), "navigation" (a `javascript:` URL, when the navigation happens). ALWAYS
                    present — a PoC that does not say how it fires is not reproducible.
     `requestLeft`  the request the fire observed leaving for the attacker's host, present exactly on a request
                    finding: `{method, url, addressClass, destination, credentials}`, `addressClass` and
                    `credentials` in core/fetch/fetch.h's spellings and `destination` Fetch §2.2.5 Requests'
                    destination, the empty string included. The trusted zone computes the egress signals from it.
     `assumes`      the application state the fired path assumed, always present: its priced decisions as one
                    set in endpoint.h's `assumes` entry grammar, `[]` for a path that assumed nothing.
     `inputClass`   the minimal input class per attacker source in endpoint.h's grammar, always present: what the
                    route's path held over each source at the sink, the root's raised to `domain` (finding_inputs_of).
     `policyBlocks` each refusal of a breakout of this search by a policy of the document it was to run in, as its
                    checks refused it on the running path (solve_policy_refused): the directive, the policy that
                    holds it, and the payload refused. Parked entries only, since a fire ran past every policy;
                    absent where no policy refused one.
     `sourceDelivers` THE MEASURED HALF OF `sourceEncodes`, and the two are different facts that a reader has
                    to be able to hold against each other. `sourceEncodes` is the DECLARATION — what the
                    component that owns the source states the browser percent-encodes on the way in — and it
                    is a PRIOR, not an outcome: a page that runs `decodeURIComponent` over its own fragment
                    receives the `<` the browser encoded, and this engine already fires a markup PoC through
                    exactly that round trip. This field is the subset of those bytes a RUN observed arriving at
                    a sink, taken off a delivery probe seeded beside the context probe (solve.c), and it is
                    what every derived escape is constructed under. An empty value beside a full declaration is
                    the strongest thing a parked markup search can say — the source's own transform is the
                    whole of the failure and no re-derivation reaches past it. It is never emitted from the
                    permissive initial table, which would report "all of them arrive" for a question nobody
                    has asked. Absent is three facts, read with `deliveryProbed` below: the source declares no
                    percent-encode set (`sourceEncodes` is then absent too), no delivery probe of this search has
                    reached a sink yet, or one has and the page destroyed every token it was built out of.
     `deliveryProbed` HOW MANY TIMES THAT PROBE REACHED A SINK — `witnessed`'s counterpart for the search's
                    OTHER instrument, and the field that makes the absence above readable. Counted at the
                    arrival, before a single token is looked for, so the zero means "not yet" and nothing
                    else. `deliveryProbed:0` with `sourceEncodes` present is a search waiting on the
                    scheduler; `deliveryProbed:N` with `sourceDelivers` absent is a page whose own transform
                    eats the instrument, which is a finished answer rather than a distance. ABSENT where the
                    search HOLDS no delivery probe (a single-context class states its vectors at detection and
                    runs none; a derived search over server-injected page state has no byte in question) —
                    decided by reading the search's own entries, never by re-stating the rule that pushes one.
     `delivery`     HOW an attacker puts bytes in this source, from its declaration in the component that owns
                    it: "address" (the victim's own URL, at `deliveryPrefix`), "referring-address" (the
                    attacker's own URL, arrived from), "user-file", "user-input" (typed into the control the
                    typing act names), "cross-document-message" (HTML §9.3.3: posted to the running victim,
                    bytes untransformed), "navigable-name" (the attacker names the victim's navigable). ABSENT =
                    none declared, and a consumer never guesses one; a fired entry then carries `precondition`.
     `precondition` A root member no attacker writes: "same-origin" (the origin's own stores) or
                    "application-state" (cookies, server-injected state). Not an attacker PoC.
     `principalDemand` WHETHER AN ATTACKER CAN HOLD THE IDENTITY THIS DELIVERY NEEDS, and it is a different
                    question from `delivery` rather than a detail of one: `delivery` says HOW bytes get into the
                    source, and for a `cross-document-message` the post itself is performable by anything
                    holding a handle while the victim's handler reads `event.origin` BEFORE it reads
                    `event.data`. §Attacker-sources decides the pair and this states which half a path is in:
                      `none`        the path every candidate of this search replays pinned no declared
                                    principal. Where it tested one without pinning it, the candidates delivered
                                    origins composed from the path's constants and the fire chose; a fired
                                    entry's message acts carry that `origin` and who can hold it
                                    (`originOwned`), and a layer that cannot present it says so rather than
                                    substituting an opaque one.
                      `unforgeable` it PINNED one, so the sender must be a document at the pinned origin,
                                    which an attacker reaches only through a gadget there; `principalPins`
                                    says which. Reachable only through the second capture door — a candidate
                                    flow arriving with its own context probe (solve_eval_sink's verifying
                                    branch) — because a DETECTION that pinned a principal records a
                                    `senderDemand` instead of opening the search.
                      Absent is not one of those and is never read as `none`: this engine did not state it, for
                    a search whose path was never frozen. Read as `none` it would deliver with an opaque identity
                    to origin-gating victims, so a consumer spells all three arms.
     `principalPins` the evidence under an `unforgeable` verdict, present exactly then: one entry per pin the
                    replayed path made, `{"principal":<src>,"equals":<token>,"kind":<report kind>,"loose":B
                    [,"subject":<identity compared>]}`. They conjoin. `subject` is the principal's own `src` for
                    `event.origin === X` and a derived identity for `event.origin.toLowerCase() === X`; absent
                    where the compared value was a derivation owning no identity. `loose` is §7.2.13
                    IsLooselyEqual ( x, y ), which demands the same sender as §7.2.14 for two Strings.
     `originCandidates` each message origin source of the search's message template, `{"source":<src>,
                    "origins":[..]}`, with the origins its candidate runs deliver in variant order, composed from
                    the constants the detecting flow compared that source with (message_compose_origins).
     `senderDemand` the senders a parked search waits on: a list of alternatives, each a `principalPins` list
                    whose pins one path that reached the sink needs together. A list that contains another is
                    left out. Emitted on the parked shape only, since a fired search has a PoC. A delivery needs a
                    document at each `equals` that posts to the victim, a gadget; nothing in this record yet
                    names one.
   The engine owns this whole vocabulary. A delivery layer switches on these tokens and may say it cannot
   perform one, but it never decides which source uses which. */
/* A parked entry is one source at one sink class, folded from the searches of its `writes`: each call path the page
   writes the source at, and each string of its own shape there, is searched on its own (solve.c's Cand). The counts
   are their sums, and the runway, `survived` to `survivedBy` and `payloads` describe the one that got furthest. */
int solve_json_array(JsonBuf *b, JSContext *ctx);   /* written at the end of `b`; 0 when `b` was lost */
/* The fire-verified findings stored since the take last reached the end, for the trusted zone's record store: the
   line SOLVE_TAKE_SPELLING, then one line per finding, each a row as solve_json_array writes it with `identity`
   (solver/novelty.h's spelling of its NOVELTY_FINDING identity) first, the first finding of an identity only. A
   page holds rows up to a size and at least one; "" once every finding was taken. The page is this file's until
   the next call. */
#define SOLVE_TAKE_SPELLING "finding-rows/1"
const char *solve_take(JSContext *ctx);
int   solve_count(void);

#endif
