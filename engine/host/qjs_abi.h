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
/* This instance runs the person's own world, once and without forking, as a browser does; stated before
   qjs_init (main.c). A solving instance states nothing. */
QJS_EXPORT void qjs_set_observed_world(void);
/* Its page's timers and frames keep real time: the moment a stalled step waits for, and real time reaching it (main.c). */
QJS_EXPORT void qjs_pace_clock(void);
QJS_EXPORT const char *qjs_paced_wait(void);
QJS_EXPORT void qjs_paced_reached(double ms);
/* A window presents that world to the person, so its timeline lives while the window is open; stated after
   qjs_set_observed_world and qjs_adopt_environment, before qjs_init (main.c). */
QJS_EXPORT void qjs_set_presented(void);
/* The person clicked the document of this instance named `doc` (the zone's hit test over its composed surfaces
   found it); between steps (main.c). */
QJS_EXPORT void qjs_person_pointer(const char *doc, int kind, double client_x, double client_y, double screen_x,
                                   double screen_y, double movement_x, double movement_y, int button, int buttons,
                                   int modifiers, int clicks, unsigned act);
QJS_EXPORT int qjs_person_move_waiting(void);
/* The person turned a mouse wheel over that document (main.c). */
QJS_EXPORT void qjs_person_wheel(const char *doc, double client_x, double client_y, double screen_x,
                                 double screen_y, double delta_x, double delta_y, int modifiers);
QJS_EXPORT void qjs_person_traverse(int delta);
QJS_EXPORT void qjs_person_fragment(const char *url);
QJS_EXPORT void qjs_person_command(const char *command);
/* The person opened a finding's proof here; its marker is watched for (main.c). */
QJS_EXPORT void qjs_watch_proof(const char *marker);
QJS_EXPORT void qjs_seat_history_entry(const char *record);
QJS_EXPORT void qjs_set_seen(const char *differs);
QJS_EXPORT void qjs_set_readers(const char *lines);
/* The person pressed or released a key in the presenting window (main.c). */
QJS_EXPORT void qjs_person_key(int pressed, const char *key, const char *code, const char *text, int location,
                               int key_code, int modifiers, int repeat);
/* The person navigated the presenting window to another instance's document, or closed the window (main.c). */
QJS_EXPORT void qjs_person_leave(int closed);
/* The person began a navigation of the presenting window's traversable: its unload check runs (main.c). */
QJS_EXPORT void qjs_person_navigate(void);
/* The person asked to close the browser: the instance's top-level traversables' unload checks run (main.c). */
QJS_EXPORT void qjs_person_quit(void);
/* The person resized the presenting window: the display reading's lines; answers "" or why they are refused. */
QJS_EXPORT const char *qjs_person_resize(const char *lines);
/* The zone's view state for the presented document, core/frame/view_state.h's records; between steps (main.c). */
QJS_EXPORT void qjs_apply_view_state(const char *records);
/* This solving instance re-executes the person's presented world, stated before qjs_begin; the person's act that
   world stated (`person.act`'s fields), answering "" or why it is refused; and that world's end (main.c). */
QJS_EXPORT void qjs_set_replays_person(void);
QJS_EXPORT const char *qjs_person_act(const char *record);
QJS_EXPORT void qjs_person_ended(void);
QJS_EXPORT const char *qjs_person_display(const char *lines);
/* The `data-intent` the person's last click hit, "" for none; between steps (main.c). */
QJS_EXPORT const char *qjs_person_hit_intent(void);
/* The profile's popups content setting allows popups, so HTML §7.3.1.7 step 8's popup blocker is off; stated
   before qjs_init (main.c). An instance that states nothing blocks them, as Chrome's default setting does. */
QJS_EXPORT void qjs_set_popups_allowed(void);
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
                        const char *creation_sandbox_flags, const char *about_base_url,
                        const char *referrer);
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
                        const char *creation_sandbox_flags, const char *about_base_url,
                        const char *referrer, const char *arrival);
/* qjs_init returns with the root document's load begun; this fills it a work quantum per call, answering 1
   while bytes remain and 0 once the document is installed. Nothing else of the instance is called between. */
QJS_EXPORT int qjs_load(void);
QJS_EXPORT const char *qjs_check_request_policy(const char *doc_id, const char *url, const char *destination);
QJS_EXPORT const char *qjs_referrer_policy(const char *doc_id);
QJS_EXPORT unsigned qjs_bundle_id(void);

/* PHASE 2 — seed the frontier, then step it a cooperative quantum at a time. */
/* The digest of the module this instance runs, stated before qjs_begin (main.c). */
QJS_EXPORT void qjs_set_binary_digest(const char *digest);
QJS_EXPORT void qjs_begin(const char *recipes, const char *writer);
QJS_EXPORT int qjs_step(void);
QJS_EXPORT const char *qjs_result(void);
/* The surface rows of the result document, paged by qjs_result_next as qjs_result's are (main.c). */
QJS_EXPORT const char *qjs_surface(void);
/* The result document's next page, "" after the last (main.c). */
QJS_EXPORT const char *qjs_result_next(void);
/* The park document's next page, "" after the last, read before qjs_teardown (main.c). */
QJS_EXPORT const char *qjs_park_next(void);
/* The bytes of the park document's blob `i` (its i-th 'B' record), read before qjs_teardown, and their length,
   valid until the next call (main.c). */
QJS_EXPORT const uint8_t *qjs_park_blob(unsigned i);
QJS_EXPORT unsigned qjs_park_blob_bytes(void);
/* A blob the residue qjs_begin takes names, put before qjs_begin; copied within the call (main.c). */
QJS_EXPORT void qjs_park_blob_put(const char *bytes, unsigned len);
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
/* `grants` is the zone's grants text beside `how`: the grants the reply's sends relied on, "" for none
   (solver/reply_record.h's reply_grants_well_formed). */
QJS_EXPORT void qjs_provide(const char *method, const char *mode, const char *referrer_policy,
                            const char *referrer, const char *headers, const char *request_body,
                            const char *occurrence, const char *url, const char *how, const char *grants,
                            const char *reach, const char *reply, const char *body, unsigned body_len);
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
/* …and a network send's answer, which states how the zone produced it, the grants its sends relied on and its
   asker's reach (engine_host_reply). */
QJS_EXPORT void qjs_host_reply(unsigned req, const char *how, const char *grants, const char *reach, const char *json,
                               const char *body, unsigned body_len);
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
/* The environment the instance runs under (the person's display, a resumed residue's values), `api call value`
   lines, stated before qjs_init; "" when adopted, else the refusal (main.c). */
QJS_EXPORT const char *qjs_adopt_environment(const char *lines);
/* Set-Cookie [URL, field] pairs (JSON) for this agent's jar, stated after qjs_init (main.c). */
QJS_EXPORT void qjs_receive_cookies(const char *pairs_json);
QJS_EXPORT int qjs_referenced(void);
/* `sent`, on the three below, is the peer's own reply clock at the record, read off its notice by the zone. */
QJS_EXPORT void qjs_route(const char *record, const char *sender_origin, const char *due, const char *sent);
QJS_EXPORT void qjs_world_gone(const char *world);
QJS_EXPORT void qjs_perform(const char *token, const char *record, const char *due, const char *sent);
/* A peer timeline's completion for `req`, or with `world`, `marks` and `sent` all "-" the zone's answer from its
   record of the person's identical operation, which commits the asker to no timeline (main.c). */
QJS_EXPORT int qjs_host_answer_remote(unsigned req, const char *world, const char *marks, const char *sent,
                                     const char *completion);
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
/* How many bytes of this instance's park the host's store can keep, stated before a park begins (main.c). */
QJS_EXPORT void qjs_park_room(uint64_t bytes);
QJS_EXPORT void qjs_emit_partial(int whole);
/* The same line at a census instant, over the census objects the host just printed (solver/result.h's
   ResultCensus, which stays the caller's): a native line-stream host's form, so one sample walks the frontier
   once. */
struct ResultCensus;
void qjs_emit_partial_census(const struct ResultCensus *c);

/* The product's known identities for this cluster (solver/novelty.h's set text), at boot and incrementally. */
QJS_EXPORT void qjs_novelty_learn(const char *text);
/* What this instance filed since the last take reached the end, a page of set text per call, "" after (main.c). */
QJS_EXPORT const char *qjs_novelty_take(void);
/* The surface rows that changed since the last take reached the end, a page per call, "" after (main.c). */
QJS_EXPORT const char *qjs_record_take(void);

/* AN IMAGE OF THE DOCUMENT — the ONLY pair of entries in this ABI that carries BYTES outward, and two
   entries rather than one because linear memory has no length. `qjs_paint` rasterizes the standing world's
   last painted frame and answers where the run starts; `qjs_paint_bytes` answers how long the run `qjs_paint` last produced is. A pointer
   and a count are answers of two different KINDS, and two of those taken from one call are free to be read
   into the variable named for the other — separate entries make that mistake a different CALL instead. The
   ownership, the lifetime and the order they must be asked in are at their bodies in main.c. */
QJS_EXPORT const uint8_t *qjs_paint(void);
QJS_EXPORT unsigned qjs_paint_bytes(void);
/* `qjs_paint` for the document of this instance named `doc`, a child the zone composes into its embedder; then
   the image's layers as text (main.c states the grammar) and the `k`th picture layer, each `qjs_paint_bytes` long.
   The first picture is the run `qjs_paint` answers. */
QJS_EXPORT const uint8_t *qjs_paint_document(const char *doc);
/* Which frame that would read, without rasterizing it (main.c). */
QJS_EXPORT const char *qjs_paint_serial(const char *doc);
/* The page past the window's edges, for the zone to scroll before the page is painted again (main.c states the bytes). */
QJS_EXPORT const uint8_t *qjs_paint_ahead(unsigned margin);
QJS_EXPORT unsigned qjs_paint_ahead_bytes(void);
QJS_EXPORT const char *qjs_paint_layers(void);
QJS_EXPORT const uint8_t *qjs_paint_picture(unsigned k);
/* …AND WHETHER THERE WAS A FRAME TO READ. `qjs_paint` reads the frame update the rendering step 22 last painted in
   the standing world (core/paint/painted_frame.h), and a world no rendering opportunity painted has none: a NULL
   image is that, or a frame with no rendered region, and this entry is the bit that tells the two apart. */
QJS_EXPORT int qjs_paint_framed(void);
/* The title of the document the picture is of, as its painted frame captured it (HTML §3.1.7's getter steps), which
   the host's tab shows: a scalar value string, a pointer and a length because it may hold U+0000. */
QJS_EXPORT const char *qjs_paint_title(void);
QJS_EXPORT unsigned qjs_paint_title_bytes(void);
/* Whether that document was completely loaded (HTML §7.5.8) in the world the picture was read in. */
QJS_EXPORT int qjs_paint_loaded(void);
/* The colour of its canvas, 0xRRGGBB, for wherever the window has no pixel of the picture. */
QJS_EXPORT unsigned qjs_paint_canvas_color(void);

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
