#include "test_forced_rows.h"

/* The rows of the `fetchreply` document. */
static void probes_fetchreply(const char *js, Probe *tab, int *n) {
    /* THE PATH AND THE BODY, which this surface could not name at all. The address is RE-SPELLED so its hole
       is one the popup's `/\{([^{}]+)\}/` substitution can find — `{state}.id` has its braces around the root
       source and the member path OUTSIDE them, so the segment becomes `{state.id}` — and the param is that
       name at location "path" with NO value, because a symbolic server-injected field determined none. */
    /* THREE WHOLE-DOCUMENT EXISTENCES THAT NAMED NO RECORD BETWEEN THEM. `"name":"state.id"` and
       `"location":"path"` were asked of the whole document, so ANY param anywhere carrying that name and ANY
       param anywhere at that location satisfied them — including two different params of two different
       records, which is the shape this row exists to refuse. The emitter writes the two fields ADJACENT
       (`{"name":..,"location":..`), so asking for them as one needle INSIDE this record's own span is the join
       the row was always making, and it is one clause rather than two because the emitter joins them. */
    const char *path_param_why = NULL;
 int path_param = 1;
    fold_row(&path_param, &path_param_why, !!strstr(js, "\"/v1/users/{state.id}/posts\""),
             "NOT REACHED: there is no /v1/users/{state.id}/posts record at all, so the templated-address "
             "statement never ran and the clause below is not being reported on. That is the SCHEDULE");
    fold_row(&path_param, &path_param_why,
             emitted_record_has(js, "/v1/users/{state.id}/posts",
                                "\"name\":\"state.id\",\"location\":\"path\""),
             "the record EXISTS and its templated segment is not registered on it as a PATH param named "
             "`state.id` — path_scan re-spelled the address without minting the hole, or minted it at some "
             "other location or under some other name");
    /* THE BODY'S FIELDS, from the bytes the page composed, with the literals the code computed.
       FOLDED, WITH THE SAME FIRST-CLAUSE RULE THE SORT ROWS CARRY, applied to the one row in this document
       whose statement runs JSON.stringify. That is what makes it worth folding rather than a sweep: this
       fixture contains EXACTLY ONE `JSON.stringify` call, it is this statement's `body:`, so this is the only
       row a reader can plausibly mistake for a statement about that builtin — and it was read as one. A
       cross-revision report quoted body-param 1/0/1 across three runs while a JSON.stringify change was under
       suspicion. The flip was the SCHEDULE: the argument here is a wholly concrete object literal, so the walk
       meets no unknown, and a change confined to how the walk takes an UNKNOWN cannot reach it.
       THE CLAUSES ARE THE ORIGINAL CONJUNCTION REORDERED, NOT STRENGTHENED — a fold is a conjunction, so the
       truth value is byte-identical and nothing here is softened. Ordered structural-first, they separate: no
       body param at all (the POST never ran, OR the serialization yielded nothing readable — the one clause
       whose second reading should ever send anyone at that machine) from a schema that is present and missing
       a field (the walk ran and dropped a member). Two different next steps that used to be one 0.
       THE FIRST CLAUSE STILL DOES NOT ASSERT THE RECORD'S ADDRESS AND THE ONES BELOW IT NOW DO, which is not
       an inconsistency — it is the split. The `"location":"body"` clause is the one whose second reading sends
       somebody at a machine ("the POST never ran, or the serialization yielded nothing"), so it must stay
       answerable by a body param on ANY record: scoping it would fold that reading into the address and the
       row would lose it. Every clause AFTER it is a claim about one member of ONE schema, and asked unscoped
       those were satisfied by any `title` and any `firstPost` anywhere in the document — the join defect, not
       a localisation choice. The coupling that used to be the reason for leaving them bare is real and is now
       stated where it can be acted on: the scoped clauses NAME `path-param` in their own message, so a red
       body row caused by a re-spelled address says so instead of being unfalsifiable to avoid saying it. */
    const char *body_param_why = NULL;
    int body_param = 1;
    fold_row(&body_param, &body_param_why, !!strstr(js, "\"location\":\"body\""),
             "no body param on the surface AT ALL — either the POST statement never ran or its "
             "`body:` JSON.stringify produced nothing a schema could be read out of; `path-param` is the row "
             "that separates those, since it asserts the same statement's record and nothing about the body");
    fold_row(&body_param, &body_param_why,
             param_value_is(js, "/v1/users/{state.id}/posts", "title", "firstPost"),
             "the body schema is there and this statement's own record does not carry `title` = `firstPost` — "
             "the walk dropped the member, or it lost the computed literal. IT CAN ALSO MEAN THE ADDRESS "
             "MOVED: this clause is scoped to `/v1/users/{state.id}/posts`, so a re-spelled path reddens it "
             "here as well, and `path-param` is the row that says which of the two it is");
    fold_row(&body_param, &body_param_why, !!strstr(js, "\"name\":\"count\""),
             "the body schema is there and `count` is missing — one member was dropped from the walk");
    /* THE ALIGNED EXAMPLE: the shape's hole and the concolic's concrete URL line up segment for segment, so the
       path param carries `visible` — the value the document actually has. The query param on the same record is
       what proves all three locations coexist rather than one overwriting the others. */
    const char *path_example_why = NULL;
 int path_example = 1;
    fold_row(&path_example, &path_example_why, !!strstr(js, "\"/v1/vis/{hidden|visible}/reports\""),
             "NOT REACHED: there is no /v1/vis/{hidden|visible}/reports record at all, so this run did not "
             "answer the statement. That is the SCHEDULE");
    fold_row(&path_example, &path_example_why,
             param_value_is(js, "/v1/vis/{hidden|visible}/reports", "hidden|visible", "visible"),
             "the record EXISTS and its PATH hole `hidden|visible` does not carry `visible` — path_scan's "
             "alignment did not line the concolic's concrete URL up with the shape segment for segment, so the "
             "hole was minted without the example the run actually had");
    fold_row(&path_example, &path_example_why,
             param_value_is(js, "/v1/vis/{hidden|visible}/reports", "deep", "1"),
             "the record EXISTS with its path hole filled and the QUERY param `deep` is not there carrying "
             "`1` — a path param and a query param on ONE record is the whole claim, so this says one "
             "location overwrote the other rather than coexisting with it");
    /* FETCH-AWAIT-RESULT: `await fetch('/api/config')` delivered the reply and §6.4.3 json() parsed it,
       whose .region flowed into /api/user?region=us-west-2 as a CONCRETE example — a safe GET's result driving
       API-value learning, through the Response the shipped fetch component actually hands back.
       THE REGION CLAUSE WAS UNSCOPED AND ITS REFUTATION WAS TWELVE LINES BELOW IT. `us-west-2` is the field
       of the reply this fixture's own host serves, so EVERY statement that reads that reply carries it:
       `/api/chain`'s `chain2-us-west-2`, and `/api/bodyiso`'s `us-west-2-bodyADMIN` / `us-west-2-bodyPUBLIC`.
       The `then_chain` comment below says so in as many words — "an unscoped match would find
       `chain2-us-west-2` in any other statement that happens to carry the region" — and this row WAS that
       other statement. So the term could not fail while any sibling reply-reader emitted, and what it appeared
       to assert (that json()'s field reached THIS endpoint) was never measured. Scoped to the one param of the
       one endpoint, which is what the claim was always about. */
    /* AND THE EXISTENCE CLAUSE IS ITS OWN RUNG. Standing beside a scoped one in a single `&&`, it added
       nothing a reader could act on — `param_value_is` returns 0 when the record is absent, so the scoped
       clause already answers it, and folding them made "the await never delivered" and "the reply's field
       did not reach this param" one 0 that named neither. */
    /* THE CONTROL FOR THE FIVE REPLY ROWS — same reply, same await machinery, one difference: the
       program issuing it ENDS in the step that starts it, so `flow_frame(f)` is released and the
       delivery arm is reachable. See the frame-control <script> for why the pair is the
       experiment and why either row alone answers nothing — AND for why this row has never yet
       been about the frame at all: `deepest`, the highest program index any flow has ever compiled,
       has stood below this program's own index in every run measured, so the statement has not
       been executed and the message below says so instead of concluding.
       THE MESSAGE IS WHERE THAT MATTERS RATHER THAN THE COMMENT, because a comment is read by
       whoever opens this file and a row's own text is read by everyone who reads a report. The
       one it replaced ended `and it says the frame is not what gates the delivery`, which is a
       CONCLUSION drawn from a program that never ran — the same mistake the <script>'s own
       paragraph records, emitted into every log instead of sitting in one file. */
    const char *frame_ctl_why = NULL;
 int frame_ctl = 1;
    fold_row(&frame_ctl, &frame_ctl_why, !!strstr(js, "\"/api/framectl\""),
             "NOT REACHED: there is no /api/framectl record — and this row cannot say WHY, because "
             "its own program has not been started. Read `deepest` beside it, on the same @COLD "
             "line: it is the highest program index this document has ever compiled across every "
             "flow. Below this <script>'s own index this 0 is the row not running and says nothing "
             "whatever about the frame, the queue, the rank or the reply path; only at or above it is "
             "it about the subject. The cursor bucket at that index is this program's DOOR and not a "
             "point short of it: those members have finished the long row above. Whether any of them is IDLE is a "
             "second question the cursor does not answer — read `live` minus `framed` beside it, which "
             "bounds the idle population of the whole frontier and has been smaller than this bucket");
    fold_row(&frame_ctl, &frame_ctl_why, param_value_is(js, "/api/framectl", "r", "us-west-2"),
             "the reply WAS delivered to a program that ended its own frame, and json()'s field did "
             "not reach this endpoint — so the frame gate is not the whole of it");
    /* AND THIS ROW'S NOT-REACHED ARM MADE THE SAME UNSUPPORTED CLAIM THE FRAME CONTROL'S DID, ONE ENDPOINT
       OVER, SO IT IS RETIRED IN THE SAME BREATH. It read: so `await fetch('/api/config')` never delivered
       its reply and json() never ran. That names a CAUSE from the absence of a record two steps downstream
       of it, and the census refutes the cause outright — `deliver-one-reply` is non-zero in every run at
       the artifact stamped 1d666bda. What the row can see is that /api/user is absent; what it cannot see
       is which of three things produced that, and they take different work. See the frame control's own
       residual for the row that would separate them rather than a second copy of it here. */
    const char *fetch_await_why = NULL;
 int fetch_await = 1;
    fold_row(&fetch_await, &fetch_await_why, !!strstr(js, "\"/api/user\""),
             "NOT REACHED: there is no /api/user record at all, and this row does not say why. Three "
             "readings produce it and they are not shades of one: this flow's reply was never delivered "
             "to it, or it was and json()'s own promise never settled (the then-chain row below names "
             "that signature), or it settled and the continuation was never dispatched again. "
             "`deliver-one-reply` on the same @COLD line refutes only the strongest form of the first — "
             "it is non-zero, so replies ARE being delivered somewhere in this frontier, and the row "
             "that would say whether any of them was a fetch() reply is not built");
    fold_row(&fetch_await, &fetch_await_why, param_value_is(js, "/api/user", "region", "us-west-2"),
             "the reply WAS delivered and /api/user's `region` does not carry `us-west-2` — §6.4.3 json() "
             "parsed the host's bytes and its field did not flow into this endpoint as a concrete example");
    /* AN EXAMPLE THAT IS `undefined`, per site class (fixture/fetchreply.h's __UDX statement). */
    const char *udarith_why = NULL, *udcoerce_why = NULL, *udcodec_why = NULL;
    int udarith_tt = 1, udcoerce_tt = 1, udcodec_tt = 1;
    fold_row(&udarith_tt, &udarith_why, !!strstr(js, "\"/api/udarith\""),
             "there is no /api/udarith record: the statement over the served `__UDX.a` never ran");
    fold_row(&udarith_tt, &udarith_why, param_value_is(js, "/api/udarith", "v", "NaN"),
             "/api/udarith's `v` is not `NaN`: `__UDX.a * 2` over an example of `undefined` did not run §6.1.6.1.4 "
             "on it, so the arithmetic hook read the example as absent");
    fold_row(&udcoerce_tt, &udcoerce_why, !!strstr(js, "\"/api/udcoerce\""),
             "there is no /api/udcoerce record: the statement over the served `__UDX.a` never ran");
    fold_row(&udcoerce_tt, &udcoerce_why, param_value_is(js, "/api/udcoerce", "v", "undefined-true"),
             "/api/udcoerce's `v` is not `undefined-true`: String() or `!` over an example of `undefined` did "
             "not run §7.1.19 or §7.1.2 on it, so a coercion hook read the example as absent");
    fold_row(&udcodec_tt, &udcodec_why, !!strstr(js, "\"/api/udcodec\""),
             "there is no /api/udcodec record: the statement over the served `__UDX.a` never ran");
    fold_row(&udcodec_tt, &udcodec_why, param_value_is(js, "/api/udcodec", "v", "undefined"),
             "/api/udcodec's `v` is not `undefined`: encodeURIComponent over an example of `undefined` did not "
             "run the codec on it, so the builtin read the example as absent");
    const char *udcall_why = NULL;
    int udcall_tt = 1;
    fold_row(&udcall_tt, &udcall_why, !!strstr(js, "\"/api/udcall\""),
             "there is no /api/udcall record: the statement over the served `__UDX.a` never ran");
    fold_row(&udcall_tt, &udcall_why, param_value_is(js, "/api/udcall", "v", "true"),
             "/api/udcall's `v` is not `true`: URL.canParse over an example of `undefined` did not parse the "
             "USVString `undefined` against its base, so the URL component read the example as absent");
    /* THE SECOND REACTION OF `.then(r => r.json()).then(…)` — and the row is the PAIR, because either half
       alone is a term that cannot localise. `chain1` alone says the reply was delivered and the first handler
       ran; `chain2` is the only thing that says json()'s own promise ever SETTLED, and its absence beside a
       present `chain1` is the exact signature of §27.5.1.3 CreateResolvingFunctions ( toResolve ) step 2.i
       having taken its true arm over an unknown: the promise is adopted into a `then` this engine answers with
       another unknown, so it settles neither way, no flow is blocked, nothing parks, and the run reports that
       it completed. Measured on the built artifact through the production ABI: `arrayBuffer()` — whose value
       is a container the reply's provenance is not wrapped around — settles and emits, while `json()` and
       `text()` on the identical bytes emit nothing at all.
       ASKED THROUGH THE PARAM READER AND NOT AN `strstr`, for the reason those helpers were written: both tags
       are values of ONE param of ONE endpoint, and an unscoped match would find `chain2-us-west-2` in any
       other statement that happens to carry the region. WHOLE-VALUE AND NOT `_has`, because each tag IS one
       whole value the statement builds (`?at=chain1`, and `'chain2-' + c.region` with nothing after it), so
       containment asserts strictly less than the claim and admits an `at` some later statement spells
       `chain1b`. */
    int then_chain = (param_value_is(js, "/api/chain", "at", "chain1") &&
                      param_value_is(js, "/api/chain", "at", "chain2-us-west-2"));
    /* §6.4 clone(): the copy read the body, the ORIGINAL still read it afterwards, and cloning a read body
       threw where the page put its catch. A caching layer's first move is `res.clone()`, so without it the
       reply — and every endpoint behind it — was lost at that line.
       THE `used` CLAUSE WAS THE WORST UNSCOPED NEEDLE IN THIS FILE: `sync` is a substring of FIVE endpoints
       this same document learns (`/api/abortsync`, `/api/asynccall`, `/api/asyncloop`, `/api/asyncmethod`,
       `/api/ceasync`), of the value `issync` that `/api/abortsync` emits, of `asyncThrew`, and of the PARAM
       NAME `sync` that `/api/insertsteps?sync=` puts in the document as `"name":"sync"`. So the term read 1
       for any run in which ANY of those statements produced a record, whatever this one did — it could not
       fail, and what it appeared to assert (the throw was synchronous) was never once measured. */
    const char *clone_body_why = NULL;
 int clone_body = 1;
    fold_row(&clone_body, &clone_body_why, !!strstr(js, "\"/api/clonebody\""),
             "NOT REACHED: there is no /api/clonebody record at all, so this run did not answer the statement");
    /* THE TWO READS ARE TWO PARAMS OF THIS RECORD, AND THE OLD CLAUSES ASKED FOR THEIR NAMES. `"copy"` and
       `"orig"` matched `"name":"copy"` anywhere in the document, so the pair stated that two params exist
       somewhere and nothing about what either read BACK — and both are the region field of the reply this
       fixture's own host serves, so asking for the VALUE is what says the clone and the original decoded the
       same bytes rather than merely being registered. */
    fold_row(&clone_body, &clone_body_why, param_value_is(js, "/api/clonebody", "copy", "us-west-2"),
             "§6.4 the CLONE's json() did not reach this endpoint with the reply's own field: /api/clonebody's "
             "`copy` does not carry `us-west-2`");
    fold_row(&clone_body, &clone_body_why, param_value_is(js, "/api/clonebody", "orig", "us-west-2"),
             "§6.4 the ORIGINAL's json() did not reach this endpoint with the reply's own field: "
             "/api/clonebody's `orig` does not carry `us-west-2` — the clone consumed the body the original "
             "still had to read");
    fold_row(&clone_body, &clone_body_why, param_value_is(js, "/api/clonebody", "used", "sync"),
             "§6.4 clone() on an already-read body did not throw SYNCHRONOUSLY: `used` is not `sync`");
    /* §6.4.1/§6.4.2: the reply read as BYTES. 22 is the fixture reply's length and 123 is its leading '{' — the
       two agreeing is what says arrayBuffer() and bytes() are two views of ONE byte sequence, and a length the
       record carried rather than one a strlen guessed. */
    /* AND `22` IS TWO FACTS, WHICH ONE `strstr` CANNOT BE. The claim is that arrayBuffer()'s `byteLength` and
       bytes()'s `length` AGREE, and the statement puts them on two params — so a single whole-document
       `strstr(js, "\"22\"")` was answered by EITHER of them, and a run in which the two DISAGREED satisfied
       the row exactly as the correct one does. That is the join defect at its sharpest: the row's headline
       claim is an equality between two params and the spelling could not see either param. */
    const char *body_bytes_why = NULL;
 int body_bytes = 1;
    fold_row(&body_bytes, &body_bytes_why, !!strstr(js, "\"/api/bodybytes\""),
             "NOT REACHED: there is no /api/bodybytes record at all, so this run did not answer the "
             "statement. That is the SCHEDULE");
    /* The observed run's records: a forced world in which another script's json() took JSON.parse's throw arm
       has contradicted the reply's example, so its bytes hold none and its length is the unknown's shape. */
    fold_row(&body_bytes, &body_bytes_why, param_value_only_observed(js, "/api/bodybytes", "len", "22"),
             "§6.4.1 arrayBuffer()'s `byteLength` on the observed run is not exactly 22 — the record did not "
             "carry the reply's own length");
    fold_row(&body_bytes, &body_bytes_why, param_value_only_observed(js, "/api/bodybytes", "n", "22"),
             "§6.4.2 bytes()'s `length` on the observed run is not exactly 22 — it disagrees with "
             "arrayBuffer()'s byteLength on the SAME reply, so the two are not two views of one byte sequence");
    fold_row(&body_bytes, &body_bytes_why, param_value_only_observed(js, "/api/bodybytes", "b0", "123"),
             "§6.4.2 the first byte is not exactly 123 (`{`) — the two reads agreed on a length and not on "
             "the bytes");
    fold_value_only(&body_bytes, &body_bytes_why, js, "/api/bodybytes", "kind", "truetrue",
                    "§6.4.1/§6.4.2 the two results are not an ArrayBuffer and a Uint8Array");
    /* THE SPAN REACHED THE @H SURFACE AS A NAMED FIELD -- the whole point of recording which BYTES of a body
       came from an unknown, and the thing that turns "replay these bytes verbatim" into a field a reviewer can
       vary. §10.4.5.18's store records the range; endpoint.c names it `body[<off>:<end>]` at location
       "body"; this asks whether that survived to the record.
       THE RUNGS ARE ENTAILED, WHICH IS WHAT MAKES THE LOWEST 0 THE LOCALISATION: the third implies the second
       by construction (a param named `body[1:2]` at location "body" IS a param at location "body"), and the
       second implies the first. A ladder whose rung does not imply its predecessor has a false contract and
       the finding is the ladder.
       ASKED INSIDE THIS RECORD'S OWN SPAN and never of the whole document, for the reason the path-param row
       one screen down gives: `"location":"body"` asked of the document is answered by ANY param of ANY
       record, including two different params of two different records, which is the join this is written to
       refuse. The emitter writes the two fields ADJACENT, so one needle is the join. */
    const char *body_span_why = NULL;
 int body_span = 1;
    fold_row(&body_span, &body_span_why, !!strstr(js, "\"/api/bodyspan\""),
             "NOT REACHED: there is no /api/bodyspan record at all, so the typed-array-body statement never "
             "ran and the clauses below are not being reported on. That is the SCHEDULE");
    fold_row(&body_span, &body_span_why, emitted_record_has(js, "/api/bodyspan", "\"location\":\"body\""),
             "the record carries no param at location \"body\" -- the body's bytes reached this surface with "
             "no field named off them, so a reviewer is handed an opaque blob and §10.4.5.18's span record "
             "bought nothing");
    fold_row(&body_span, &body_span_why,
             emitted_record_has(js, "/api/bodyspan", "\"name\":\"body[1:2]\",\"location\":\"body\""),
             "a body param is named but not `body[1:2]` -- the unknown was written at ELEMENT 1 of a "
             "Uint8Array with concrete neighbours either side, so the range is one byte at offset 1 and a "
             "different one is the store's offset arithmetic disagreeing with the element that was written");
    /* AND WHAT CURRENTLY STANDS AT THAT RANGE, WHICH IS A SEPARATE ROW BECAUSE THE TWO ARE NOT ENTAILED. The
       ladder above asks whether the unknown byte RANGE reached the record as an addressable param; this asks
       whether the bytes it addresses reached it too, and neither implies the other: a store that names the
       ranges and drops the bytes hands a reviewer an address with nothing at it, and one that publishes the
       bytes under a range nobody named hands them an opaque blob. Folded into one ladder they would put a 1
       above a 0 the first time either half broke alone, which is the false contract the entailment note above
       exists to refuse — so the same document answers two rows rather than one row with four rungs.
       THE VALUE IS PREDICTED IN FULL AND THAT IS THE CLAIM. `u8` is [65, screen.width, 66, 67];
       §10.4.5.18 TypedArraySetElement ( obj, index, value ) stores the unknown's OWN EXAMPLE through the real
       coercion (core/frame/screen.c's SCREEN_WIDTH is 1920 and ToUint8 of 1920 is 128), so the data block
       holds 0x41 0x80 0x42 0x43 and its base64 is `QYBCQw==`. A rung that asked only for the KEY would pass
       over a store that published four zero bytes — which is exactly the value known only to satisfy a gate
       that §@H forbids, and the one wrong answer this capability is able to give. The middle rung is kept
       under it anyway so that a MISSING key and a WRONG value are two different localisations rather than one.
       NOTHING HERE ASKS THAT THESE BYTES ARE NOT PUBLISHED AS `bodyBase64`, and that is a deliberate absence:
       solver/endpoint.c asserts the three keys are exclusive at its own emit, and a probe row restating an
       invariant a DCHECK already holds is the second copy §AN-AUDITOR-DERIVES-THE-RULE forbids — it would
       read 1 in every build where the abort is compiled in and say nothing the abort has not already said. */
    const char *body_ex_why = NULL;
 int body_ex = 1;
    fold_row(&body_ex, &body_ex_why, !!strstr(js, "\"/api/bodyspan\""),
             "NOT REACHED: there is no /api/bodyspan record at all, so the typed-array-body statement never "
             "ran and the clauses below are not being reported on. That is the SCHEDULE");
    fold_row(&body_ex, &body_ex_why, emitted_record_has(js, "/api/bodyspan", "\"bodyExampleBase64\":\""),
             "the record names the body's unknown byte range and carries no example bytes -- so a reviewer "
             "is handed an ADDRESS with nothing at it and can change WHICH value the range carries without "
             "seeing what it currently carries, which is the half the span params cannot state");
    fold_row(&body_ex, &body_ex_why,
             emitted_record_has(js, "/api/bodyspan", "\"bodyExampleBase64\":\"QYBCQw==\""),
             "the example bytes are present and are not `QYBCQw==` -- the statement writes [65, screen.width, "
             "66, 67] into a Uint8Array and screen.width's example is 1920, so the block is 0x41 0x80 0x42 "
             "0x43. All-zero bytes here (`AAAAAA==`) are the store having INVENTED a byte for the unknown "
             "rather than writing its example, and any other value is the example or the concrete "
             "neighbours disagreeing with what the statement wrote");
    /* THE LATCH TIME-TRAVELS: two arms forked BEFORE either read one shared reply, and BOTH read it. If the
       body-used flag did not ride the COW delta, the second arm's read would throw and only one tag would be
       here — which is exactly what it did, as a `body stream already read` page error. */
    const char *body_iso_why = NULL;
 int body_iso = 1;
    FORK_ROW(js, &body_iso, &body_iso_why, "/api/bodyiso", "v",
             "the COW capture of §6.4's body-used latch, which is what lets two arms forked before the read "
             "both read one shared reply instead of the second throwing `body stream already read`",
             "us-west-2-bodyADMIN", "us-west-2-bodyPUBLIC");
    /* THE REQUEST'S IDENTITY IS THE PAIR: a GET and a POST of ONE address were listed as one request and
       answered with one reply, so the POST's promise settled with the GET's. `p` is the method the fixture host
       ECHOED onto the reply the POST's flow actually received, so `POST` here is the seam delivering each flow
       the answer to its own question — and the old `p=GET` is exactly the wrong answer this probe exists for.
       The `v` prefix is what makes the assert about THIS value: a bare `POST` also appears as an endpoint
       record's own method field, so the probe would pass on a record that says nothing about which reply
       arrived. `vPOST` can only have come through the header on the POST's own reply.
       AND THE PREFIX IS NOT THE SCOPE — the two echoes are values of TWO DIFFERENT params of this one record
       (`?g=v…&p=v…`), which is why this is a pair of whole-value reads and not a FORK_ROW: the worlds a
       FORK_ROW folds are values of ONE param, and asking for `vPOST` on `g` would be a different claim from
       the one this row makes. The `v` prefix stays because it is what distinguishes an ECHOED method from the
       record's own method field; what it never was is a guarantee that no other statement spells it. */
    int verb_key = (param_value_is(js, "/api/verb", "g", "vGET") &&
                    param_value_is(js, "/api/verb", "p", "vPOST"));
    /* §5 Headers: the record fill ran (acc), the list keeps repeats (sc=2 with both values), `get` combines
       them (join=k1, k2), `set` replaces them all (set=k3), a name is matched case-insensitively (has=truefalse)
       and an absent header is null rather than "".
       SIX FACTS, SIX PARAMS, AND THEY WERE SIX WHOLE-DOCUMENT EXISTENCES. The statement builds
       `?acc=&sc=&join=&set=&has=&miss=` on ONE record, so every clause here names one param of it — and asked
       unscoped, none of them was about this endpoint at all. Two are reachable rather than merely possible.
       `application/json` is a CONTENT TYPE, so any statement that sets a JSON content-type, and any header
       record the ENGINE synthesises, spells it — and probegate's own footer puts engine-synthesised tokens
       outside its universe, so the scan that reports this needle unique is the scan that cannot see the class
       of token most likely to contain it. `"null"` is worse: it is the spelling of an ABSENT value, which is
       the most widely emitted token there is, and the clause meant to prove that THIS header read back null
       rather than `""` was satisfied by any absent value anywhere in the document.
       ASKED AS `_only` AND NOT `_is`, FOR THE REASON THE SIBLING ROW BELOW IS: every one of these six is a
       value the code DETERMINED — a real `Headers` object answering a real `get` — so a SECOND DISTINCT VALUE on
       any of them means the flow forked where this statement cannot, which is a finding rather than a match.
       AND THE EXISTENCE CLAUSE LEADS, so "§5 never ran" and "§5 ran and got one of these six wrong" are two
       readings; folded, they were one 0 that named neither. */
    const char *hdrs_why = NULL;
 int hdrs = 1;
    fold_row(&hdrs, &hdrs_why, strstr(js, "\"/api/hdrs\"") != NULL,
             "NOT REACHED: there is no /api/hdrs record at all, so the §5 Headers statement never ran and none "
             "of the six facts below is being reported on. That is the SCHEDULE");
    fold_value_only(&hdrs, &hdrs_why, js, "/api/hdrs", "acc", "application/json",
                    "§5 the record fill: /api/hdrs' `acc` is not exactly `application/json` — the Headers record "
                    "constructor did not take the init bag's entry, or `get` did not read it back");
    fold_value_only(&hdrs, &hdrs_why, js, "/api/hdrs", "sc", "2:a=1:b=2",
                    "§5 the list keeps REPEATS: /api/hdrs' `sc` is not exactly `2:a=1:b=2` — two `Set-Cookie` appends "
                    "did not stay two entries, so getSetCookie read a map rather than a header list");
    fold_value_only(&hdrs, &hdrs_why, js, "/api/hdrs", "join", "k1, k2",
                    "§5 §2.2.2 `get` COMBINES: /api/hdrs' `join` is not exactly `k1, k2` — append did not keep both "
                    "entries, or get returned one instead of the combined value");
    fold_value_only(&hdrs, &hdrs_why, js, "/api/hdrs", "set", "k3",
                    "§5 `set` REPLACES every entry with that name: /api/hdrs' `set` is not exactly `k3`");
    fold_value_only(&hdrs, &hdrs_why, js, "/api/hdrs", "has", "truefalse",
                    "§5 a name is matched CASE-INSENSITIVELY: /api/hdrs' `has` is not exactly `truefalse` — `accept` "
                    "did not find the header stored as `Accept`, or `nope` found one that is not there");
    fold_value_only(&hdrs, &hdrs_why, js, "/api/hdrs", "miss", "null",
                    "§5 an ABSENT header is null and not \"\": /api/hdrs' `miss` is not exactly `null`");
    /* The record arm through a PROXY: its ownKeys and its get ran as the page's code (seen == 'trapped') and
       the header still arrived.
       THE TWO FACTS ARE TWO PARAMS OF ONE RECORD AND WERE TWO WHOLE-DOCUMENT EXISTENCES. The statement builds
       `?v=&t=` on ONE record, and asked unscoped neither clause was about this endpoint: a run that put `tv`
       on some other endpoint and `trapped` on a third satisfied the row exactly as the real one does, and so
       did a seam that SWAPPED them onto each other's param. `trapped` is the worse of the two — a single
       generic English word, satisfiable by any statement of any document that ever spells it, and one this
       fixture is free to add tomorrow with nothing to say the row stopped meaning anything.
       `_only` AND NOT `_is`: both values are DETERMINED here — the trap returns `t[k]` and `seen` is assigned
       exactly once — so a second DISTINCT VALUE on either means the flow forked where this statement
       cannot, which is a finding and not a match. AND THE EXISTENCE CLAUSE LEADS, so "the proxy statement
       never ran" and "it ran and the trap or the header is wrong" are two messages rather than one 0
       that named neither. */
    const char *hdrproxy_why = NULL;
 int hdrproxy = 1;
    fold_row(&hdrproxy, &hdrproxy_why, strstr(js, "\"/api/hdrproxy\"") != NULL,
             "NOT REACHED: there is no /api/hdrproxy record at all, so the §5 record-arm-through-a-Proxy "
             "statement never ran and neither fact below is being reported on. That is the SCHEDULE");
    fold_value_only(&hdrproxy, &hdrproxy_why, js, "/api/hdrproxy", "v", "tv",
                    "§5.1 the record arm converts a PROXY like any other object: /api/hdrproxy' `v` is not exactly "
                    "`tv` — the header did not survive a trap-bearing init, so ownKeys or get did not deliver it");
    fold_value_only(&hdrproxy, &hdrproxy_why, js, "/api/hdrproxy", "t", "trapped",
                    "§5.1 the trap RAN as the page's code: /api/hdrproxy' `t` is not exactly `trapped` — the "
                    "conversion read the target behind the proxy instead of driving its get");
    /* §5.2's iterable<>: sorted names, values combined per name, set-cookie NOT combined, and forEach handing
       (value, key, headers) in that order. `for...of` over the Headers is entries, so e and f agree.
       FOUR BEHAVIOURS, FOUR PARAMS OF ONE RECORD, ASKED AS FIVE WHOLE-DOCUMENT EXISTENCES. The statement
       builds `?k=&v=&e=&f=` on ONE record, so each clause here names one param of it; unscoped, none of them
       was about this endpoint, and the conjunction was satisfied by any run that emitted those four strings
       anywhere — including one that put the `e` spelling on the `f` param and the `f` spelling on `e`, which
       is precisely the confusion between `for...of` and `forEach` these two clauses exist to tell apart.
       THE `BADTHIS` CLAUSE IS GONE BECAUSE THE EXACT `f` VALUE ALREADY REFUSES IT, and that is the whole
       reason to say so here: the callback appends `BADTHIS` after any pair whose third argument is not the
       headers object, so a run with a wrong `this` cannot produce an `f` equal to the string below. Asked as a
       whole-document `!strstr` it was a weaker claim wearing the shape of an extra one — it could be defeated
       by no statement of this fixture and satisfied by every one — and a reader who re-derives the missing
       clause would re-introduce a check that `param_value_only_all` already subsumes.
       `_only` throughout: every one of these four is a value the code DETERMINED from a real Headers list, so
       a second DISTINCT VALUE means the flow forked where this statement cannot. AND THE EXISTENCE CLAUSE
       LEADS. */
    const char *hdriter_why = NULL;
 int hdriter = 1;
    fold_row(&hdriter, &hdriter_why, strstr(js, "\"/api/hdriter\"") != NULL,
             "NOT REACHED: there is no /api/hdriter record at all, so the §5.2 iterable<> statement never ran "
             "and none of the four behaviours below is being reported on. That is the SCHEDULE");
    fold_value_only(&hdriter, &hdriter_why,
                    js, "/api/hdriter", "k", "set-cookie|set-cookie|x-a|x-b",
                    "§5.2 keys() SORTS by name and keeps one entry per set-cookie VALUE: /api/hdriter' `k` is not "
                    "exactly `set-cookie|set-cookie|x-a|x-b` — the two x-a appends did not combine into one key, or "
                    "the two set-cookies did, or the names came back unsorted");
    fold_value_only(&hdriter, &hdriter_why, js, "/api/hdriter", "v", "c1|c2|1, 9|2",
                    "§5.2 values() COMBINES a name's values and does NOT combine set-cookie: /api/hdriter' `v` is not "
                    "exactly `c1|c2|1, 9|2` — x-a's two values did not join as `1, 9`, or set-cookie's two did");
    fold_value_only(&hdriter, &hdriter_why,
                    js, "/api/hdriter", "e", "set-cookie=c1;set-cookie=c2;x-a=1, 9;x-b=2;",
                    "§3.7.9 @@iterator and entries are the SAME function object, so `for...of` over the Headers walks "
                    "PAIRS: /api/hdriter' `e` is not exactly the entries spelling — for...of found no pair iterator, "
                    "or found one that is not entries");
    fold_value_only(&hdriter, &hdriter_why,
                    js, "/api/hdriter", "f", "set-cookie:c1;set-cookie:c2;x-a:1, 9;x-b:2;",
                    "§5.2 forEach hands the callback (value, key, headers) IN THAT ORDER: /api/hdriter' `f` is not "
                    "exactly the forEach spelling — the first two arguments arrived swapped, or the third was not the "
                    "headers object, which appends BADTHIS and is why no separate clause looks for it");
    /* WEB IDL §3.7.9.1 "Default iterator objects"' ITERATOR AS A GC CYCLE — AND THIS ROW IS THE
       REACHABILITY WITNESS AND NOT THE LEAK CLAIM, on `weak-reach`'s terms and for a harder reason than that
       row has. It is a positive statement standing in front of four rows that CAN see their subject; this one
       stands in front of an instrument no probe can read at all. A probe reads the emitted document; the leak the
       class's gc_mark exists to prevent is named by JS_FreeRuntime's gc_obj_list walk at teardown, which runs
       after this document is composed and is a `[gcleak]`/`[gcroot]` report and a DCHECK on the process rather
       than a column of anything. So a 1 here says the cycle was BUILT and stepped, which is exactly what that
       walk needs in order to have been asked anything at all, and it says nothing whatever about what the walk
       then answered — that verdict is the run's own teardown, and a reader scoring this pair reads BOTH.
       WHAT MAKES IT ABLE TO FAIL, WHICH A WITNESS OWES MORE THAN A TWO-WORLD ROW DOES. Delete the statement,
       or let the flow park before it, and the first clause is 0. Build the engine on a runtime where a class
       instance refuses an expando and `c` is `nocyc`: the pair exists, both walks answer, and there is no
       cycle — the one state in which every other clause here is satisfied by a document that asked the walk
       nothing. Give the header list a wrong order or lose the value and `v`/`w` names which half moved.
       Return a pair where the list holds one and `d` is `more`.
       ASKED AS `_only` AND NOT `_is` FOR THE REASON THE SIX HEADERS CLAUSES ABOVE ARE: every one of these four
       is a value the code DETERMINED off a Headers this statement built out of literals, so a SECOND DISTINCT
       value on any of them means the flow forked where this statement cannot, which is a finding rather than a
       match.
       NAMED RESIDUAL. WHAT IS NOT COVERED: whether the cycle this statement builds was COLLECTED. That is a
       fact about the process's teardown and this row is a fact about the document, and the two are reported in
       different places by different mechanisms, so a reader scoring core/idl_iter.c's gc_mark has to read both
       and nothing says so in either. WHAT THE NEXT DIFF BUILDS: main's teardown already runs `JS_RunGC(rt)`
       and `JS_FreeRuntime(rt)`, and JS_FreeRuntime already prints `[gcleak]` and `[gcroot]` and aborts on a
       non-empty list — so what is missing is not a walk but a STATEMENT of its outcome in the stream this
       table's verdict is composed into, on the clean day as well as the bad one, the way `@HUNASKED` states
       what it could not ask. HOW ITS ABSENCE WOULD SHOW: a run that reports `=> OK` over this table having
       collected the cycle and a run that reports it having never been able to is one line of output, and the
       difference is recoverable only by knowing that a dev build would have aborted instead — which is an
       inference about a build mode and not a reading of a result. */
    const char *itercyc_why = NULL;
 int itercyc_tt = 1;
    fold_row(&itercyc_tt, &itercyc_why, strstr(js, "\"/api/itercycle\"") != NULL,
             "NOT REACHED: there is no /api/itercycle record at all, so the statement that builds a pair "
             "iterator into a cycle with its own target never ran — JS_FreeRuntime's gc_obj_list walk was "
             "therefore asked NOTHING about core/idl_iter.c's gc_mark on this run, and a clean leak report "
             "from it is not evidence about that entry either way. That is the SCHEDULE");
    fold_value_only(&itercyc_tt, &itercyc_why, js, "/api/itercycle", "c", "cyc",
                    "the statement RAN and `c` is not exactly `cyc`: the expando `h.it` did not read back as the "
                    "iterator it was assigned, so THERE IS NO CYCLE — the iterator holds its target and nothing "
                    "holds the iterator, the pair dies by refcount, and the gc_obj_list walk is asked nothing "
                    "however clean it reports. This is the clause the whole statement exists for");
    fold_value_only(&itercyc_tt, &itercyc_why, js, "/api/itercycle", "v", "x-cyc",
                    "the statement RAN and `v` is not exactly `x-cyc`: the first pair's KEY is not the name the "
                    "Headers was built with, so the iterator this cycle is made of is not stepping the list it "
                    "holds, and what the cycle reaches is not what this row believes it reaches");
    fold_value_only(&itercyc_tt, &itercyc_why, js, "/api/itercycle", "w", "cv",
                    "the statement RAN and `w` is not exactly `cv`: the first pair's VALUE is not the one the "
                    "Headers was built with");
    fold_value_only(&itercyc_tt, &itercyc_why, js, "/api/itercycle", "d", "done",
                    "the statement RAN and `d` is not exactly `done`: a one-header list answered a SECOND pair, so "
                    "the cursor is not bounded by the list it iterates");
    /* §5.1's sequence arm: a generator init (the protocol, not an array walk), a Map (iterable, not an array),
       an array, a malformed pair, and null — which is NOT "no init". */
    int hdrseq = (param_value_only_all(js, "/api/hdrseq", "g", "g1, g2") &&
                  param_value_only_all(js, "/api/hdrseq", "m", "m1") &&
                  param_value_only_all(js, "/api/hdrseq", "a", "a1") &&
                  param_value_only_all(js, "/api/hdrseq", "bad", "threw") &&
                  param_value_only_all(js, "/api/hdrseq", "nul", "threw"));
    /* §3.2.23's record dedup is by ByteString KEY and case-SENSITIVE, so both pairs of {'X-Rec','x-rec'} reach
       the fill and both APPEND — `get` combines them into "r1, r2" over the one name the list holds. The fill's
       old replace loop matched the lowercased HEADER name instead and answered "r2". */
    int hdrrec = (param_value_only_all(js, "/api/hdrrec", "v", "r1, r2") &&
                  param_value_only_all(js, "/api/hdrrec", "k", "x-rec"));
    /* §4.10.22.8's escape over a field name written inside quotes: `a"\r\nb` is `a%22%0D%0Ab`, and the RAW
       quote must be gone — a body that carried it would let a page's own field name close the quoted name and
       forge a part header. */
    int mpesc = (param_value_only_all(js, "/api/mpesc", "esc", "true") &&
                 param_value_only_all(js, "/api/mpesc", "raw", "false"));
    /* THE ENDPOINT CARRIES ITS HEADERS: the two literals as the strings the code computed, and the
       Authorization as a SHAPE, because a value built out of unknown input is not one this engine may invent.
       The method comes from the same init, so a POST recorded as a GET would fail here too. */
    /* FIVE WHOLE-DOCUMENT EXISTENCES OVER ONE RECORD, AND THE METHOD CLAUSE IS THE ONE WORTH NAMING. The three
       header needles are each unique bytes, so nothing CONTAINED them and the containment axis called them
       clean — but `"POST"` is answered by EQUALITY from every other POST record this fixture emits, and there
       are several, so the clause that read "this request was recorded as a POST" could not fail while any POST
       existed anywhere. The headers were the same defect one step weaker: three tokens somewhere, on no stated
       record, so a seam that filed them under a different endpoint satisfied the row. */
    const char *needsauth_why = NULL;
 int needsauth = 1;
    fold_row(&needsauth, &needsauth_why, !!strstr(js, "\"/api/needsauth\""),
             "NOT REACHED: there is no /api/needsauth record at all, so this run did not answer the "
             "statement and none of the four facts below is being reported on. That is the SCHEDULE");
    fold_row(&needsauth, &needsauth_why, emitted_record_method(js, "/api/needsauth", "POST"),
             "the record EXISTS and its own `method` is not POST — the init bag's method did not reach the "
             "record, so a request this page makes as a POST is reported as something a client may repeat");
    fold_row(&needsauth, &needsauth_why,
             emitted_record_has(js, "/api/needsauth", "\"x-api-version\":\"2024-11-01\""),
             "/api/needsauth's own headers do not carry `x-api-version: 2024-11-01` — a literal the code "
             "computed, so this is the header list not reaching the record rather than a value to supply");
    fold_row(&needsauth, &needsauth_why,
             emitted_record_has(js, "/api/needsauth", "\"content-type\":\"application/json\""),
             "/api/needsauth's own headers do not carry `content-type: application/json`");
    fold_row(&needsauth, &needsauth_why,
             emitted_record_has(js, "/api/needsauth", "\"authorization\":\"Bearer {state}.token\""),
             "/api/needsauth's own headers do not carry the Authorization as the SHAPE `Bearer "
             "{state}.token` — a value built out of unknown input either collapsed to an invented example or "
             "was dropped, and either way the surface stops saying what a caller must supply");
    /* PENDING await: the awaited promise resolved LATER (via a microtask, standing in for the network); the flow
       parked at the await and resumed when it settled -> /api/lazy?r=lazyRegion. The real fetch-parking path. */
    const char *pending_await_why = NULL;
 int pending_await = 1;
    fold_row(&pending_await, &pending_await_why, !!strstr(js, "\"/api/lazy\""),
             "NOT REACHED: there is no /api/lazy record at all, so the flow parked at the await and never "
             "resumed. That is the SCHEDULE");
    fold_row(&pending_await, &pending_await_why, param_value_is(js, "/api/lazy", "r", "lazyRegion"),
             "the flow RESUMED and /api/lazy's `r` does not carry `lazyRegion` — the continuation was "
             "delivered without the settled value, so the await resumed on something other than what the "
             "promise settled with");
    /* PER-FLOW PROMISE STATE: a promise created BEFORE a snapshot fork and settled per-flow with a DIFFERENT
       value in each arm; both shBETA and shSTABLE present ⇒ the shared promise's settlement is isolated per
       flow (no cross-flow contamination) — async STATE time-travels, not just async execution. */
    const char *promise_state_why = NULL;
 int promise_state = 1;
    FORK_ROW(js, &promise_state, &promise_state_why, "/api/shared", "v",
             "the COW capture of a promise's SETTLEMENT, which is what lets one pre-fork promise settle with a "
             "different value in each arm instead of one arm's value surviving for both",
             "shBETA", "shSTABLE");
    /* ─── A JAVASCRIPT REPLY IS A PROGRAM, AND THE CONTROL THAT MAKES THAT READABLE ────────────────────────
       Three clauses, in the order the fact is built, so a 0 names which of three things happened — and the
       three are not all about the same thing, which is the point. The first two are about the REPLY DOOR
       (`/api/progseen`, whose `ct` is the header this host served) and the third is about the PROGRAM
       (`/api/progran`, which nothing but the served bytes can emit). Two records on purpose: "the reply
       arrived" and "the reply was compiled" are the two facts this row exists to keep apart, and a row that
       asked only the second would read 0 for a schedule that never delivered anything.
       §AND-THE-SAME-HOLE-SWALLOWS-A-PREDICTION: a prediction that `/api/progran` is PRESENT is worth nothing
       without evidence the delivery happened at all, and clauses 1-2 are that evidence. Clause 2 in
       particular splits the one failure that is THIS FILE's rather than the engine's. */
    const char *replyprog_why = NULL;
 int replyprog_tt = 1;
    fold_row(&replyprog_tt, &replyprog_why, !!strstr(js, "\"/api/progseen\""),
             "NOT REACHED: there is no /api/progseen record at all, so the reply to `/chunk/replyprog.js` "
             "never reached a reaction and the clauses below are not being reported on. That is the SCHEDULE, "
             "and it says nothing whatever about whether a JavaScript reply becomes a program");
    fold_row(&replyprog_tt, &replyprog_why,
             param_value_is(js, "/api/progseen", "ct", "text/javascript"),
             "the reply ARRIVED and this host did not serve it as a program: /api/progseen's `ct` is not "
             "`text/javascript`, so fixture_provide's TF_SERVED lookup did not match the address the park "
             "carried. THAT IS A DEFECT IN THIS FIXTURE AND NOT IN THE ENGINE — the delivery arm was never "
             "asked the question — and it is its own clause for exactly that reason");
    fold_row(&replyprog_tt, &replyprog_why, !!strstr(js, "\"/api/progran\""),
             "A JAVASCRIPT REPLY WAS DELIVERED AND DID NOT BECOME A PROGRAM. The two clauses above say the "
             "reply reached a reaction carrying `text/javascript`, so solver/engine.c's delivery arm was "
             "asked and answered no — or it answered yes and the row engine_queue_fetched_script appended "
             "never ran. §Solver's trust boundary requires the EXECUTED half: `fetch('/api/progran')` is the "
             "served program's own body, and no statement of this document emits that address");
    /* …AND THE CONTROL, ARMED. §A-CONTROL-ARMS-ONLY-ON-A-SITE-THE-INSTRUMENT-CAN-JUDGE: an absence asserted
       over a statement that never ran is satisfied BY the statement never running, which is a row that cannot
       fail and therefore is not a control. So the absence is the LAST clause and the two before it establish
       that this host really did serve the same-shaped body as DATA, to a delivery that really happened. */
    const char *replyctl_why = NULL;
 int replyctl_tt = 1;
    fold_row(&replyctl_tt, &replyctl_why, !!strstr(js, "\"/api/ctlseen\""),
             "NOT REACHED: there is no /api/ctlseen record at all, so the control reply never reached a "
             "reaction and the absence below is UNARMED — it would read green for a run that never asked the "
             "question. That is the SCHEDULE");
    fold_row(&replyctl_tt, &replyctl_why,
             param_value_is(js, "/api/ctlseen", "ct", "application/json"),
             "the control reply ARRIVED and was not served as DATA: /api/ctlseen's `ct` is not "
             "`application/json`, so this host handed the delivery something other than the control it was "
             "meant to hand it, and the absence below is a statement about some other experiment");
    fold_row(&replyctl_tt, &replyctl_why, !strstr(js, "\"/api/ctlran\""),
             "A REPLY SERVED AS `application/json` BECAME A PROGRAM. /api/ctlran is emitted by nothing but "
             "the control body, so its presence says the delivery arm compiled bytes whose `computedType` is "
             "not in MIME Sniffing §4.6's JavaScript group — the type gate is not a gate, and `reply-program` "
             "above is therefore not evidence that a TYPE decided anything");
    const Probe rows[] = {
        { "path-param", path_param, "/v1/users/", SESS_EXPLORE, path_param_why },
        { "body-param", body_param, "firstPost", SESS_EXPLORE, body_param_why },
        { "path-example", path_example, "/v1/vis/", SESS_EXPLORE, path_example_why },
        /* THE SAME RULE THE ROW ABOVE STATES, AT THE OTHER DOOR. `lazy`'s chunk arrives through `loadScript`,
           which is this host calling engine_queue_fetched_script directly; these two arrive through `fetch()`,
           are parked, answered and delivered, and become programs — or do not — at solver/engine.c's delivery
           arm. The KEY is the `fetch` the document writes, for `lazy`'s reason exactly: `/api/progran` is in a
           body this host serves and in no document at all, and `/api/progseen` is composed by a reaction. */
        { "reply-program", replyprog_tt, "/chunk/replyprog.js", SESS_EXPLORE, replyprog_why },
        { "reply-program-typed", replyctl_tt, "/chunk/replyctl.js", SESS_EXPLORE, replyctl_why },
        { "frame-ctl", frame_ctl, "/api/framectl", SESS_EXPLORE, frame_ctl_why },
        { "fetch", fetch_await, "/api/user?region=", SESS_EXPLORE, fetch_await_why },
        { "undef-example-arith", udarith_tt, "/api/udarith", SESS_EXPLORE, udarith_why },
        { "undef-example-coerce", udcoerce_tt, "/api/udcoerce", SESS_EXPLORE, udcoerce_why },
        { "undef-example-codec", udcodec_tt, "/api/udcodec", SESS_EXPLORE, udcodec_why },
        { "undef-example-call", udcall_tt, "/api/udcall", SESS_EXPLORE, udcall_why },
        { "then-chain", then_chain, "at=chain1", SESS_EXPLORE },
        { "clone-body", clone_body, "/api/clonebody", SESS_EXPLORE, clone_body_why },
        { "body-bytes", body_bytes, "/api/bodybytes", SESS_EXPLORE, body_bytes_why },
        { "body-span", body_span, "/api/bodyspan", SESS_EXPLORE, body_span_why },
        { "body-example", body_ex, "/api/bodyspan", SESS_EXPLORE, body_ex_why },
        { "body-iso", body_iso, "/api/bodyiso", SESS_EXPLORE, body_iso_why },
        { "verb-key", verb_key, "/api/echo", SESS_EXPLORE },
        { "hdrs", hdrs, "/api/hdrs?", SESS_EXPLORE, hdrs_why },
        { "hdr-proxy", hdrproxy, "/api/hdrproxy", SESS_EXPLORE, hdrproxy_why },
        { "needs-auth", needsauth, "/api/needsauth", SESS_EXPLORE, needsauth_why },
        { "hdr-iter", hdriter, "/api/hdriter", SESS_EXPLORE, hdriter_why },
        { "hdr-seq", hdrseq, "/api/hdrseq", SESS_EXPLORE },
        { "hdr-record", hdrrec, "/api/hdrrec", SESS_EXPLORE },
        { "mp-escape", mpesc, "/api/mpesc", SESS_EXPLORE },
        /* THE REACHABILITY WITNESS FOR core/idl_iter.c's gc_mark, and NOT a claim that nothing leaked — a
           probe reads the document and the leak walk runs at teardown. It sits after the `hdr-*` run rather
           than inside it so that prefix grouping keeps the Headers family whole; its own prefix pairs it
           with `iter-iso` below. See its computation. */
        { "iter-cycle", itercyc_tt, "/api/itercycle", SESS_EXPLORE, itercyc_why },
        { "pending", pending_await, "/api/lazy", SESS_EXPLORE, pending_await_why },
        /* THE RUN OF ZEROES THAT OPENS HERE IS A ROW KIND AND NOT A POSITION, AND THIS TABLE HAS ALREADY
           CAUSED THAT MISREADING. `pending` directly above is the last row before it that answers, and its
           statement is the document line directly above this one — so the run reads as the document having
           STOPPED EXECUTING after /api/lazy. IT HAS NOT. Every row from here to `floc-iso` is a FORK_ROW, and
           a FORK_ROW's own `why` on a 0 opens `the statement RAN`: the record EXISTS and what is missing is
           the SECOND WORLD. Statements far below these answer in the same census, `/api/conshape` and
           `/api/xkspki` among them, which is what says the document did not stop.
           THE DISCRIMINATOR IS THE ROW'S KIND AND IT IS HANDED OVER AS A DERIVATION, because a count written
           here rots: `grep -n 'FORK_ROW(js' test_forced.c` is the two-world set, and a terminal `@H` line
           scored against that set separates those rows from the `fold_row`/`param_value_only_all` ones they are
           INTERLEAVED with in DECLARATION order. The adjacency is what makes the interleaving look like a
           boundary, and a reader who stops at `floc-iso` never sees the single-world rows below it answering.
           AND ONE CENSUS CANNOT SAY WHETHER THE LOST WORLDS ARE A BUDGET FACT, WHICH IS EXACTLY WHAT
           fork_row_impl's third state refuses to claim. That refusal is honest about ONE reading and the
           question is a SERIES: score the two sets against `schedEvents` across several runs and read whether
           they move together. No column here can make that comparison about itself, which is why it is named
           rather than left to be inferred from a value.
           RETIREMENT: this record goes when a 0 row's diagnostic carries its own KIND, so a reader scanning
           the values line can tell a lost world from an unexecuted statement without this paragraph. */
        { "promise-state", promise_state, "/api/shared", SESS_EXPLORE, promise_state_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_fetchreply);
