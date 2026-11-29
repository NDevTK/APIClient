/* THE PRODUCTION ABI, DECLARED ONCE — the `qjs_*` entries `engine/host/main.c` DEFINES and every host that
 * DRIVES them reads through.
 *
 * WHY IT EXISTS AT ALL, GIVEN THAT MAIN.C IS THE ABI. Until there was a second HOST in this repository there
 * was no C caller, so the list of entries lived in exactly two places that could disagree — main.c's bodies
 * and `engine/build.mjs`'s `QJS_ABI` export list — and that pair is checked against each other by a regex over
 * main.c's own `QJS_EXPORT` markers, in both directions. A C caller cannot use that check: it needs
 * DECLARATIONS, and a caller that writes its own is the hand-aligned copy `engine/route.mjs` spends a page
 * warning about ("a fourth and fifth hand-aligned copy of a list that has now gone short twice"). Emscripten's
 * own wrapper is one-sided about the same skew — too MANY arguments assert, too few are zero-filled in silence
 * — so a short caller reaches a `const char *` parameter as NULL and every later argument one slot early.
 *
 * SO THE DEFINITION AND THE CALLER ARE CHECKED AGAINST ONE STATEMENT BY THE COMPILER, which is strictly
 * stronger than the regex and is the whole reason main.c includes this rather than merely agreeing with it. A
 * parameter added to an entry here and not to its body is a compile error at the definition; a caller passing
 * the wrong count is a compile error at the call. Neither can be silent, which is the property the two lists
 * that already existed could not have.
 *
 * `QJS_EXPORT` IS HERE FOR THE SAME SENTENCE. The marker and the declaration are one fact about an entry — it
 * is what puts the symbol in the module's export table and what `build.mjs`'s check reads — so a header that
 * declared the entries while the marker was defined somewhere else would be a caller and a definition agreeing
 * about the signature and disagreeing about whether the thing is exported at all.
 *
 * WHAT THIS HEADER IS NOT: an ABI DOCUMENT. Every entry's contract — what it may be handed, what it asserts,
 * which of the scheduler's three codes it answers, who owns the pointer it returns — is stated at its BODY in
 * main.c, where the code that enforces it is. A second prose copy here would be the stale-comment failure with
 * a header's authority behind it. */
#ifndef APICLIENT_QJS_ABI_H
#define APICLIENT_QJS_ABI_H

#include <stdint.h>   /* the pixel run below is BYTES, and a byte has a spelling this header must name */

#ifdef __EMSCRIPTEN__
#include <emscripten.h>
#define QJS_EXPORT EMSCRIPTEN_KEEPALIVE
#else
#define QJS_EXPORT
#endif

/* PHASE 1 — root an agent at a document, or JOIN a second document of that same origin-keyed agent cluster.
   The two take the identical parameter list because they answer the identical questions about a document that
   arrives from outside; main.c's bodies say which of them is a fact of the OPERATION and which of the TARGET.
   qjs_join adds one, the joined document's arrival grade, which a rooted instance states through
   qjs_set_arrival instead because its boot flow does not exist until qjs_begin. Both keep `html` without copying
   it (the load reads through it across its fills), so the caller frees it only with the instance. */
QJS_EXPORT int qjs_init(const char *html, unsigned html_len, const char *url, const char *doc_id,
                        const char *headers, const char *top_level_url,
                        const char *inherited_csp, const char *inherited_csp_report_only,
                        const char *inherited_csp_self_origin,
                        const char *inherited_coep, const char *inherited_coep_endpoint,
                        const char *inherited_coep_report_only,
                        const char *inherited_coep_report_only_endpoint,
                        const char *inherited_referrer_policy,
                        const char *parent_navigable, const char *opener_navigable,
                        const char *container_policy,
                        const char *ancestor_origins, const char *frame_owner,
                        const char *creation_sandbox_flags);
QJS_EXPORT int qjs_join(const char *html, unsigned html_len, const char *url, const char *doc_id,
                        const char *headers, const char *top_level_url,
                        const char *inherited_csp, const char *inherited_csp_report_only,
                        const char *inherited_csp_self_origin,
                        const char *inherited_coep, const char *inherited_coep_endpoint,
                        const char *inherited_coep_report_only,
                        const char *inherited_coep_report_only_endpoint,
                        const char *inherited_referrer_policy,
                        const char *parent_navigable, const char *opener_navigable,
                        const char *container_policy,
                        const char *ancestor_origins, const char *frame_owner,
                        const char *creation_sandbox_flags, const char *arrival);
/* qjs_init returns with the root document's load begun; this fills it a work quantum per call, answering 1
   while bytes remain and 0 once the document is installed. Nothing else of the instance is called between. */
QJS_EXPORT int qjs_load(void);
QJS_EXPORT void qjs_unload(const char *doc_id);
QJS_EXPORT const char *qjs_check_request_policy(const char *doc_id, const char *url, const char *destination);
QJS_EXPORT const char *qjs_referrer_policy(const char *doc_id);
QJS_EXPORT unsigned qjs_bundle_id(void);

/* PHASE 2 — seed the frontier, then step it a cooperative quantum at a time. */
/* The digest of the module this instance runs, stated before qjs_begin (main.c). */
QJS_EXPORT void qjs_set_binary_digest(const char *digest);
QJS_EXPORT void qjs_begin(const char *recipes, const char *writer);
QJS_EXPORT int qjs_step(void);
QJS_EXPORT const char *qjs_result(void);
/* The result document's next page, "" after the last (main.c). */
QJS_EXPORT const char *qjs_result_next(void);
/* The park document's next page, "" after the last, read before qjs_teardown (main.c). */
QJS_EXPORT const char *qjs_park_next(void);
QJS_EXPORT void qjs_teardown(void);

/* WHAT THE TRUSTED ZONE OWES THE FRONTIER, and how it pays. */
QJS_EXPORT const char *qjs_pending(void);
/* …and the requests awaited from a send it took before the park, in the same grammar; the zone answers each from
   that send's record or refuses it, and never sends it. */
QJS_EXPORT const char *qjs_pending_awaits(void);
/* The header list and body of one line of qjs_pending, named by the line's identity fields: the JSON text
   `{"headers":[[name,value,class],…],"body":<RFC 4648 §4 base64>|null,"bodyClass":<word>}`, or `null` for an
   identity
   with no outstanding park. Valid until the next call. */
QJS_EXPORT const char *qjs_request(const char *method, const char *mode, const char *referrer_policy,
                                   const char *referrer, const char *headers, const char *body,
                                   const char *occurrence, const char *url);
QJS_EXPORT void qjs_provide(const char *method, const char *mode, const char *referrer_policy,
                            const char *referrer, const char *headers, const char *request_body,
                            const char *occurrence, const char *url, const char *how, const char *reach,
                            const char *reply, const char *body, unsigned body_len);
/* …AND HOW IT REFUSES ONE, WHICH IS THE OTHER HALF OF PAYING AND NOT A KIND OF FAILURE. `qjs_provide` with the
   JSON `null` is Fetch §5.6 "Fetch methods"' NETWORK ERROR, and that is the honest answer wherever a real
   browser performing this same request would also produce one. Where none would — the firing policy declining
   to spend an act, the destructive deny list — this entry is the answer:
   nothing is fabricated about the origin, the flow keeps its park, and the engine forks the arm that runs the
   page's failure path so the `catch` is explored without the wait being spent. `line` is the qjs_pending line
   the zone judged, verbatim and without its newline: the refusal answers that line, so it reaches only the
   parks the line absorbs (solver/engine.h's engine_decline). */
QJS_EXPORT void qjs_decline(const char *line, const char *reason);
/* …AND A STREAMED REPLY'S LATER RECORDS. A `qjs_provide` reply carrying a `stream` token is a response's head
   (Fetch §5.6 resolves `fetch()` there) with the first read of its body; each further read arrives here, the
   last stating how the body ended. */
QJS_EXPORT void qjs_provide_body(const char *token, const char *state, const char *body, unsigned body_len,
                                 const char *meta);
QJS_EXPORT const char *qjs_host_requests(void);
QJS_EXPORT const char *qjs_host_notices(void);
QJS_EXPORT void qjs_host_answer(unsigned req, const char *json, unsigned completion,
                                const char *body, unsigned body_len);
/* …and a network send's answer, which states how the zone produced it and its asker's reach (engine_host_reply). */
QJS_EXPORT void qjs_host_reply(unsigned req, const char *how, const char *reach, const char *json, const char *body,
                               unsigned body_len);
/* …AND THE REFUSAL OF ONE, WHICH IS `qjs_decline`'S SIBLING AND NOT A CASE OF IT. `qjs_decline` is keyed on the
   request's identity, and `pending_push` deliberately keeps a HOSTREQ out of that index — a request this zone
   was ASKED for by id is answered by id, because the id is the only thing that names the one flow's register
   holding it. So a §7.4 navigation the firing policy declines has no spelling in the pair entry at all, and the
   arm that fired instead was a `DFAIL` naming this entry as the thing to build. Returns 1 if a parked flow's
   record was marked, 0 if none holds that id — the same reading `qjs_host_answer` gives, since the asking flow
   can legitimately be gone by the time the trusted zone comes back. */
QJS_EXPORT int qjs_host_decline(unsigned req, const char *reason);

/* THE CROSS-INSTANCE SEAM — a record routed in, an operation performed here, a peer's completion coming back.
   `qjs_set_referenced` is the seam's LIFETIME half and is stated before the frontier is seeded, because it
   decides whether this instance's last timeline may finish at all. Everything below it is a record arriving at
   a document that is still there to receive one; without it there eventually is not. */
QJS_EXPORT void qjs_set_referenced(int referenced);
/* How the document was reached, as an arrival word, stated before qjs_begin (main.c). */
QJS_EXPORT void qjs_set_arrival(const char *arrival);
/* The attacker's site the person configured, a lowercase domain, stated before qjs_begin (main.c). */
QJS_EXPORT void qjs_set_attacker_site(const char *site);
/* A verify session's recipe (hex) as this instance's one frontier member under its marker, stated before
   qjs_begin; "" when queued, else the refusal (main.c). */
QJS_EXPORT const char *qjs_refire(const char *recipe_hex, const char *marker);
/* A resumed residue's environment, `api call value` lines, stated after qjs_init and before qjs_receive_cookies;
   "" when adopted, else the refusal (main.c). */
QJS_EXPORT const char *qjs_adopt_environment(const char *lines);
/* Set-Cookie [URL, field] pairs (JSON) for this agent's jar, stated after qjs_init (main.c). */
QJS_EXPORT void qjs_receive_cookies(const char *pairs_json);
QJS_EXPORT int qjs_referenced(void);
QJS_EXPORT void qjs_route(const char *record, const char *sender_origin, const char *due);
QJS_EXPORT void qjs_world_gone(const char *world);
QJS_EXPORT void qjs_perform(const char *token, const char *record);
QJS_EXPORT int qjs_host_answer_remote(unsigned req, const char *world, const char *marks, const char *completion);
QJS_EXPORT void qjs_host_answers_exhausted(unsigned req);

/* Level 1's account of this instance, RAM pressure, and the streamed partial. */
QJS_EXPORT const char *qjs_level1_account(void);
/* The host's turn inside a slice, in wall milliseconds, 0 for never (main.c). */
QJS_EXPORT void qjs_set_host_turn(unsigned ms);
/* The renderer's disk tier, installed once at boot (main.c). */
QJS_EXPORT void qjs_set_spill_store(void);
/* The renderer measures the platform's room, stated once at boot (main.c). */
QJS_EXPORT void qjs_set_platform_room(void);
QJS_EXPORT void qjs_request_park(void);
QJS_EXPORT void qjs_emit_partial(int whole);
/* The same line at a census instant, over the census objects the host just printed (solver/result.h's
   ResultCensus, which stays the caller's): a native line-stream host's form, so one sample walks the frontier
   once. */
struct ResultCensus;
void qjs_emit_partial_census(const struct ResultCensus *c);

/* The product's known identities for this cluster (solver/novelty.h's set text), at boot and incrementally. */
QJS_EXPORT void qjs_novelty_learn(const char *text);

/* NAMED RESIDUAL OVER THE WHOLE PAINT SURFACE BELOW — IT HAS NO CONSUMER IN THE TRUSTED ZONE, AND THE
   ENGINE HALF IS NOT WHAT IS MISSING. Every paint entry declared below is in build.mjs's `QJS_ABI`, so each
   is `--export=`'d on wasm-ld and reaches the shipped module as `Module._qjs_*`; a host could call one today
   with no change to this file, to main.c or to the solver. What no party outside this process does is CALL
   one.
   WHAT IS NOT COVERED — A PROPERTY AND NOT A LIST: an ABI entry whose only caller is a fixture is exercised
   at exactly the cadence the fixture is run and never at the one the product is, so the per-world reach
   `qjs_request_paint_every_world` buys is spent only by a host that already renders. §Testing rates that the
   same as a translation unit that is in the program and in nobody's build, and the paint surface is fourteen
   entries in that state rather than one.
   WHAT THE NEXT DIFF BUILDS — THE CLAUSE THAT STOOD HERE WAS WRONG, AND IT IS REWRITTEN RATHER THAN DELETED
   BECAUSE IT WAS DISPATCHED AS A BRIEF BEFORE ANYBODY RE-DERIVED IT AND THE NEXT READER WILL COMPOSE IT
   AGAIN. In its own wording, unquoted because a run of this tree's prose is not a spec quotation and the
   citation auditor's channel cannot tell the two apart: the YIELD arm of the step loop in the trusted zone,
   the branch on ENGINE_STEP_YIELD, asks `qjs_paint`, reads the twelve entries beside it and hands the bytes
   and the world to the zone that may present them. The READ is right and test_forced.c's `abi_paint` is it
   already written; everything that made it sound like WORK is not.
   THE DECISIVE FACT IS THE STANDARD'S OWN PARTITION AND IT IS ONE STEP WIDE. HTML §8.1.7.3's update the
   rendering has twenty-three steps, core/rendering/rendering.c writes them, and its own note at step 22 is
   that this step is THE PAINT and the only one of the twenty-three with no headless equivalent — everything
   before it computes values that exist whether or not anything is drawn, and this one draws. Steps 1 to 21
   and 23 are the whole of what a page can OBSERVE: the animation frame callbacks, the resize and scroll
   steps, the media query evaluation, the ResizeObserver delivery, the focus fixup, the intersection
   observations, the top layer drain. THE MACHINERY FOR THEM IS WIRED ON THE SHIPPED PATH, AND WHETHER IT
   RUNS IS A SEPARATE QUESTION THIS ENTRY DOES NOT ANSWER — a correction to the sentence that stood here,
   recorded rather than made silently because the over-claim it contained would have been refuted by one
   census row and would have taken the argument down with it. WIRED is verified: core/platform.c installs
   rendering_init on its unconditional agent table, that entry registers `engine_set_rendering_hook`, and
   solver/engine.c asks the hook under a comment naming exactly that list. What the sentence got wrong is
   `as a rung of every flow's own step` — the rung sits INSIDE `if (!flow_frame(f))`, so only a member with no
   live frame ever descends to it, and engine.c's own note on that ladder says the whole of it is
   unreachable for the population its live/framed census names. A relayed native drive read
   `renderingOpportunityAsks 6` against `renderingOpportunities 0`; that row is UNSCORED IN BOTH DIRECTIONS
   and is deliberately not re-derived here, because a lifetime zero in it is equally an ABI nobody asks and
   an arm nobody reaches, and those take opposite work.
   AND THE CORRECTION CUTS TOWARD THE SAME ANSWER RATHER THAN AWAY FROM IT, WHICH IS WHY IT IS WORTH ITS
   LINES. If those steps under-run, then page code behind the animation frames and the two observers is being
   lost — and a paint RECOVERS NONE OF IT, because a paint performs step 22 and no other:
   core/paint/document_paint.c sizes a surface, walks CSS 2.1 §E.2 "Painting order" and rasterizes. So the
   reach defect, if it is one, is at the frame gate one component away and is already named at its own site,
   and a cross-boundary landing spent on THIS ABI would have bought an output nobody presents while leaving
   that gate exactly where it was. NO PAGE CODE IS WAITING ON THIS ENTRY under either reading.
   THE MOMENT WAS WRONG TOO, AND IT IS THE MOMENT THIS ABI ALREADY REPLACED. A yield hands the thread back
   mid-flow with whatever member was standing, which is the by-luck reach main.c's own retired residual names
   and which `qjs_request_paint_every_world` below was built to end: a host that wants pictures MARKS the
   timelines it wants and is handed each marked member at the CLOSING edge of its turn. An unconditional
   render per yield is the mechanism that ask REPLACED, proposed back as the thing to build — and on a
   forking frontier it is a render per yield per world, which §A-capability-materialized-per-flow rates a
   ceiling rather than a cost.
   AND THE COST ARGUMENT THAT CARRIED IT IS NOT ABOUT THIS ENTRY AT ALL. What a paint opens that nothing else
   does is core/css/css_cascade_pass.h's and core/layout/flow_placement.h's spans, and both are pure MEMOS —
   flow_placement.h says in its own words that it answers nothing outside a pass, so a page reading
   `offsetTop` between two renders gets the same freshly-walked answer it always did. A pass changes what a
   read COSTS and never what it ANSWERS, so no correctness is waiting on this entry either, and whether those
   spans should exist on the shipped path is answered at those headers rather than by rendering for them.
   WHAT IS ACTUALLY ABSENT IS A CONSUMER AND NOT A CADENCE, WHICH IS A PRODUCT QUESTION THIS ABI MAY NOT
   ANSWER: whether a person is ever shown what one of this engine's forced arms looks like. The engine half
   is built and so is the per-world ask; what is missing is whoever owns the popup deciding that an image of
   the `if (__FLAGS.admin)` sibling is surface worth presenting. It is CROSS-BOUNDARY in CLAUDE.md's sense
   when it comes — the zone's JavaScript is live on WRITE and this half only after a BUILD — so its two
   halves land together or neither lands.
   HOW ITS ABSENCE WOULD SHOW — STATED AS AN OBSERVATION AND NOT AS AN INSTANCE: a run of the shipped
   extension over a document that forks emits its findings and no image of any world, and nothing in the
   result says a picture was ever available — so a reader asking what one of this engine's forced arms LOOKS
   like has neither an artifact nor a statement that there could have been one. It is observed as the absence
   of any paint entry in the extension's own step loop, which is the one place a host that wanted a picture
   would have to ask; the same loop already records what this shape cost once, at the NEED_FETCH branch that
   made a whole reply path unreachable in the shipped extension while every gate stayed green.
   THE ACT THAT RETIRES IT, AND WHO MAY PERFORM IT, BECAUSE A PASSIVE CONDITION READS AS MERELY PENDING: the
   observation is about the SHIPPED extension, so what changes it is a trusted-zone diff landed TOGETHER with
   a build and an install of the module — and a lane in this project may not build, so the act belongs to the
   one role that may. A reader who runs the observation, gets the defer answer and correctly leaves this
   standing is asked to SAY SO rather than to wait, since nothing anywhere accumulates those readings.
   RETIREMENT — THE CONDITION THAT STOOD HERE IS REWRITTEN RATHER THAN DELETED, BECAUSE IT FOLLOWS FROM THE
   HEADLINE ABOVE AND A READER WILL RE-DERIVE IT. It read `this record goes when qjs_paint has a caller
   outside engine/host/`, which is what `what no party outside this process does is CALL one` invites — and it
   fires on a diff that leaves every other clause here answering DEFER. A Node driver that loads the glue and
   `ccall`s these entries is outside `engine/host/`; testing/render_engine.mjs is that driver already written,
   against `qjs_request_dump`; and such a driver is worth making and is not this record's subject, which the
   observation clause above states is the SHIPPED extension. A retirement that fires on a diff worth making is
   worse than one that never fires, because it will actually fire.
   THE CONDITION IS THEREFORE A DECISION AND NOT A CADENCE, WHICH IS THE CORRECTION: this record goes when
   the product has settled whether an image of a forced world is surface it presents — by a presenting
   consumer existing, or by these fourteen entries being deleted as surface nobody wants. Both are landings.
   What is neither, and what the old condition fired on, is a host rendering at a moment nobody asked for
   into a register nobody drains. */

/* AN IMAGE OF THE DOCUMENT — the ONLY pair of entries in this ABI that carries BYTES outward, and two
   entries rather than one because linear memory has no length. `qjs_paint` rasterizes the standing world's
   last painted frame and answers where the run starts; `qjs_paint_bytes` answers how long the run `qjs_paint` last produced is. A pointer
   and a count are answers of two different KINDS, and two of those taken from one call are free to be read
   into the variable named for the other — separate entries make that mistake a different CALL instead. The
   ownership, the lifetime and the order they must be asked in are at their bodies in main.c. */
QJS_EXPORT const uint8_t *qjs_paint(void);
QJS_EXPORT unsigned qjs_paint_bytes(void);
/* …AND WHETHER THERE WAS A FRAME TO READ. `qjs_paint` reads the frame update the rendering step 22 last painted in
   the standing world (core/paint/painted_frame.h), and a world no rendering opportunity painted has none: a NULL
   image is that, or a frame with no rendered region, and this entry is the bit that tells the two apart. */
QJS_EXPORT int qjs_paint_framed(void);

/* AND THE FACTS THAT MAKE THOSE BYTES AN IMAGE RATHER THAN A BAG OF PIXELS. `qjs_paint_width` and
   `qjs_paint_height` are the SHAPE, which the extent does not determine — `4 * w * h` has many factorisations,
   so a host holding only the pointer and the length cannot write the picture into any container, every one of
   which states its dimensions in its own header. `qjs_paint_offers`, `qjs_paint_marks` and
   `qjs_paint_complete` are core/paint/document_paint.h's `DocumentPaintCount` made readable, and that header
   is the whole argument for them: "a surface with no ink on it means the walk reached no box, or reached
   boxes that painted nothing, or was STOPPED — and a caller handed only the bitmap cannot separate them".
   `complete` FALSE is a PARTIAL picture, which is the one of the three a host must never publish as a whole
   one. Each asserts that a render happened, for `qjs_paint_bytes`' own reason: zero is already an answer.
   AND THE THREE OF THEM ARE A SUMMARY WHOSE PARTITION IS THE BLOCK BELOW — `qjs_paint_offers` is a total over
   four outcomes that entry states and `qjs_paint_marks` is the ink those outcomes are counted against.
   THE BODIES AND THE REST OF THE CONTRACT ARE IN main.c, including why `spans` and `pixels` have no entry. */
QJS_EXPORT unsigned qjs_paint_width(void);
QJS_EXPORT unsigned qjs_paint_height(void);
QJS_EXPORT unsigned qjs_paint_offers(void);
QJS_EXPORT unsigned qjs_paint_marks(void);
QJS_EXPORT int qjs_paint_complete(void);

/* …AND WHAT BECAME OF EACH OF THOSE OFFERS, WHICH IS THE NUMBER ABOVE BROKEN APART. `qjs_paint_offers` beside
   `qjs_paint_marks` separates a walk that ran from one that did not; it does NOT separate the three things a
   walk that ran and laid nothing can mean, and those take opposite work. Every box was legitimately
   transparent — the picture is correct and the document has no ink in it. A step or a replaced element's kind
   has no ink IN THIS ENGINE — a capability to build, named by core/paint/box_paint.h's residuals. The painter
   STOPPED — a partial picture whose remaining boxes were never looked at.
   `qjs_paint_offer_outcome` IS A PARTITION AND `qjs_paint_decline` IS NOT, which is why they are two entries
   and not one indexed register. The four outcomes sum to the offer count and core/paint/box_paint.c asserts
   it; the reasons are NOT exclusive, because one offer is one of CSS 2.1 §E.2 "Painting order"'s STEPS and a
   step's sub-list holds several items — a box declaring neither a background nor a border meets two of them.
   Separate entries are what make reading a reason as a share of the offers a different CALL rather than a
   different index.
   THE INDEX IS A `BoxPaintOutcome` AND A `BoxPaintDecline`, which core/paint/box_paint.h declares and every
   host of this ABI includes. Indexing is sound here for the one reason it ever is: the set is THIS ENGINE's
   own and is fixed at its declaration, so a position is a fact about the operand rather than an ordinal over
   something that moves. Both crash on an index outside their enum.
   THEY ARE LIFETIME COUNTERS OVER ONE RENDER, like every number beside them, and their DENOMINATOR is
   `qjs_paint_offers` — a host quoting one without it has published a numerator alone. */
QJS_EXPORT unsigned qjs_paint_offer_outcome(unsigned outcome);
QJS_EXPORT unsigned qjs_paint_decline(unsigned reason);

/* …AND HOW BIG THE TREE WAS THAT THE WALK RAN OVER, which is the one fact none of the numbers above can
   carry because every one of them is the WALK's own. An offer count is a statement about the painter and this
   is a statement about the DOCUMENT, taken at the same instant, by the same walker, over the same subtree.
   IT IS THE ONLY THING THAT SEPARATES AN EMPTY DOCUMENT FROM AN UNREACHED ONE. Seven offers over three
   elements is a page with nothing in it; seven offers over nine hundred is a walk that reached almost none of
   a page that HAS something in it — and for a document whose UI its own JavaScript builds, those are the two
   readings a host holding an image most needs to tell apart.
   IT IS A COMPARISON AND NEVER A BOUND. core/paint/document_paint.h states why no sound inequality holds in
   either direction, and the answer is not asserted anywhere. */
QJS_EXPORT unsigned qjs_paint_elements(void);

/* …AND WHICH WORLD THE PICTURE IS OF, WHICH IS THE ONE FACT THAT MAKES AN IMAGE OF THIS ENGINE DIFFERENT FROM
   AN IMAGE OF A BROWSER. Everything above states what the ink IS; this states whose TIMELINE it was laid in.
   A document under this engine has as many appearances as it has flows — a forced sibling that took the other
   arm of `if (__FLAGS.admin)` holds a DOM and a heap its primary never had — so `qjs_paint`'s bytes are an
   answer to what this page looks like only once somebody has said WHOSE page. Without it two renders of
   two worlds are two files, and a reader holding them cannot say they are two worlds rather than two reads of
   one; that is the same unattributable-artifact defect `qjs_paint_bytes` closes one axis over, a render
   rather than a length.
   IT IS NEVER EMPTY AND IT NEVER ANSWERS `NULL`. The BASELINE — the document as no flow has written it — is a
   real world to paint and is what every run that ends with its frontier drained is standing in, so it is
   stated in a word rather than left as an absence a reader fills in. THE BODY IN main.c IS WHERE THAT WORD IS
   AND WHY A NAME AND A BASELINE CANNOT BE CONFUSED.
   It asserts that a render happened for the same reason its five neighbours do, and it answers about the
   render `qjs_paint` LAST PERFORMED rather than about this instance now: the world the engine is standing in
   moves with every `qjs_step`, so a live read would name a timeline that is not the one in the picture. */
QJS_EXPORT const char *qjs_paint_world(void);

/* …AND WHETHER THAT TIMELINE STANDS ON A CONTRADICTION, WHICH IS THE HALF A NAME CANNOT CARRY. The entry
   above says WHICH of a document's appearances this is; it says nothing about whether the path that laid the
   ink ever took an arm its own concrete example CONTRADICTS, and a picture of such a path is a picture of a
   page no session reaches. solver/flow.h's `path_forced` is that fact and main.c's body is where the words
   are — including, as a NAMED RESIDUAL, the one thing this is NOT: an answer to whether this is the
   appearance a browser would have produced. It is NECESSARY for that and it is not sufficient. */
QJS_EXPORT const char *qjs_paint_forced(void);

/* THE INSTRUMENT SEAM — a program a DRIVER wants evaluated in the analysed document's realm, and the dumped
   completion values coming back, one per live timeline. Its contract is at its body in main.c and its whole
   design at solver/engine.h's engine_request_dump; what is worth knowing from a declaration is that the two
   are a PAIR and that neither is part of the product's finding surface. */
QJS_EXPORT void qjs_request_dump(const char *program);
QJS_EXPORT const char *qjs_dumps(void);


/* …AND EVERY WORLD THIS RUN GOES ON TO MINT, WHICH THE ASK ABOVE CANNOT COVER AT ANY CADENCE — @PERWORLD. The
   ask above names the timelines alive when it is called; a host reaches this engine only BETWEEN two steps, so
   a timeline that is forked, run and finished inside one step is standing at no boundary and is photographed by
   no number of re-asks. This one is that ask plus a standing mode read where a timeline is MINTED, so the two
   together name every world of the run. It is one-way, it renders nothing, and it costs one extra return per
   timeline that ever ends. The contract is at solver/engine.h's engine_request_paint_every_world. */
QJS_EXPORT void qjs_request_paint_every_world(void);

#endif
