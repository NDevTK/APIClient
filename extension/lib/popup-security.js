/* Popup security panel — extracted from popup.js (classic script, shares the popup global scope + DOM).
   Renders the @S securityFindings (source -> sink -> poc) and drives live-verify: _handleVerify asks the
   trusted zone to open the ATTACKER PAGE at a real registrable origin and arm its Run button, and _pollVerify
   reads the session back — the verdict, and the attacker document's own account of its run — reporting REAL
   EXPLOIT / NOT REPRODUCED. There is no message listener here any more: the click happens in another tab. */
// ─── Security Panel ──────────────────────────────────────────────────────────

// §@S(d)'s ENVELOPE VOCABULARY, rendered. The TOKENS are the engine's — solve.h documents both sets, one
// `firesOn` per sink class and one `delivery` per source mechanism — and this file owns only the English for
// them. Keeping the sentences here and the tokens in C is the split that was missing: the old card carried a
// host-side `{hash}|{search}|{pm}|{reply}` taxonomy of its own, which is a second statement of the engine's
// attacker-source model and had already drifted into naming sources no component declares. A token with no
// sentence is a contract drift and DCHECKs at the card rather than rendering the bare token, because a bare
// token in a reproduction envelope is exactly the silence this record exists to end.
var _FIRES_ON = {
  "sink-evaluates": "auto-fires: the sink evaluates the payload where it stands — no interaction, no navigation",
  "parse-insert":   "auto-fires at insertion: the browser dispatches the injected markup's onload/onerror handler when the page inserts it — no click needed",
  "navigation":     "fires on navigation: the payload is a javascript: URL, so it runs when the navigation this sink starts is performed (for a form action, on submission)",
  "request-observed": "proven by the request: the page sends it to a host the attacker's bytes chose, and it is seen leaving the browser with that host",
};
var _DELIVERY = {
  // A URL HAS EXACTLY TWO PLACES an attacker-controlled component lives, and `concolic_declare_source` refuses
  // an `address` source without one — so the third arm (`String(p)`) named a URL component no browser has, out
  // of a record that cannot exist. offscreen-brain.js's buildLiveDelivery asserts the identical pair at the
  // layer that PERFORMS the navigation; this is the same contract at the layer that DESCRIBES it, and the two
  // disagreeing is how a card and its verify came to say different things before.
  "address":           function (p, k) {
                         DCHECK(p === "#" || p === "?",
                           "an @S record declared an `address` delivery whose component is neither `#` nor `?` ("
                           + JSON.stringify(p) + ") — concolic_declare_source (solver/concolic.c) refuses an "
                           + "address source with no prefix, so this is either a component added in C with no "
                           + "placement here or a record that did not come from solve_json_array");
                         return "delivered in the victim's own URL (" + (p === "#" ? "fragment" : "query string")
                              + (k ? ", as the value of its `" + k + "` parameter" : "")
                              + ") — one navigation is the whole PoC";
                       },
  "referring-address": function ()  { return "the payload rides the address the victim ARRIVES FROM — the attacker's URL, not the victim's"; },
  "user-file":         function ()  { return "the user must hand the document an attacker-supplied file — no navigation delivers it"; },
  "user-input":        function ()  { return "the user must type the attacker's text into the field the typing act names — no navigation delivers it"; },
  // HTML §7.2.2.1: the name belongs to the navigable, so the document that opens or embeds the victim sets it.
  "navigable-name":    function ()  { return "the attacker names the victim's window (window.open(url, name), an iframe name, or window.name and then a navigation) — the name is the payload"; },
  // HTML §9.3.3 "Posting messages". No navigation and no plant: the attacker holds a SECOND DOCUMENT open
  // beside the victim — the victim in an iframe on the attacker's page, or opened as a popup — and posts to it
  // while it runs. The bytes are not transformed on the way in (§9.3.3 step 7's StructuredSerializeWithTransfer
  // and step 8.4's deserialize round-trip a string unchanged), which is why these reproduce where the same
  // candidate through a fragment does not.
  "cross-document-message":
                       function ()  { return "the attacker keeps the victim open in a document of their own (an iframe, or a popup) and postMessage()s the payload to it while it runs — no navigation, and nothing transforms the bytes on the way in"; },
};

// The delivery clause for either entry shape. An ABSENT `delivery` is a statement (the source declared none);
// a PRESENT one this view has no sentence for is drift, and drift asserts — then still says WHICH token it
// could not render, because a release build strips the assert and a thrown TypeError here would empty the
// whole panel, which reads as "nothing is here".
// What a root no attacker writes from outside the victim's own state requires, as solve.h's `precondition`.
var _PRECONDITION = {
  "same-origin":       "the value sits in one of the origin's own stores, which only that origin's script writes — the sink is reached, but no attacker delivers it",
  "application-state": "the value is application state (a cookie, or state the server injects), which only the application's own write path changes — the sink is reached, but no attacker delivers it directly",
};
function _deliverySentence(item) {
  if (item.precondition) {
    DCHECK(!!_PRECONDITION[item.precondition],
      "an @S record reached the popup with a precondition this view has no sentence for ("
      + JSON.stringify(item.precondition) + ") — the token vocabulary is solve.h's");
    return _PRECONDITION[item.precondition] || ("the engine labels this sink with the precondition `" + item.precondition + "`");
  }
  if (!item.delivery)
    return "the engine declares no browser delivery for this source — nothing carries or transforms these bytes "
         + "on the way in, so there is no navigation that reproduces it";
  DCHECK(!!_DELIVERY[item.delivery],
    "an @S record reached the popup with a delivery mechanism this view has no sentence for ("
    + JSON.stringify(item.delivery) + ") — the token vocabulary is solve.h's, declared beside each attacker "
    + "source in C, so either a mechanism was added there without its sentence here or this record did not "
    + "come from solve_json_array (source=" + item.source + ")");
  if (!_DELIVERY[item.delivery])
    return "the engine declares the delivery `" + item.delivery + "`, which this view has no sentence for";
  if (item.delivery === "cross-document-message" && Array.isArray(item.messageRoutes) && item.messageRoutes.length === 0)
    return "REFUSED: the target's response forbids both routes to it (framing, and an opener's handle), so no attacker page can post it a message";
  return _DELIVERY[item.delivery](item.deliveryPrefix, item.deliveryKey)
       + (Array.isArray(item.messageRoutes) ? " — route: " + item.messageRoutes.join(" or ") : "")
       + (item.attackerPolicy ? " (the attacker serves its page under Referrer-Policy: " + item.attackerPolicy + ")" : "");
}

// §@S(a): A FIRING BREAKOUT IN THE MODEL IS NOT YET A WORKING EXPLOIT — it has to run under the page's ACTUAL
// policy, and the engine answers that with TWO INDEPENDENT facts on the record. `cspBlocks` carries the policy
// text that kills this vector; `trustedTypes` carries the sink GROUP the document requires a trusted type for,
// which makes the assignment THROW before the markup is ever parsed. Either one alone means the payload does
// not run on the real page.
//
// The badge asked only the first. So a sink under `require-trusted-types-for 'script'` badged a clean HIGH XSS
// one line above an envelope that said the assignment throws — the card contradicting itself, and what a
// reader takes away from a card is the badge. That is CLAUDE.md's recorded `cspBlocked` defect a second time:
// there, the popup read a name the engine never wrote; here, it reads one of the two names the engine DOES
// write and ignores the other, and the visible consequence is identical — a policy-dead vector reported as a
// clean XSS. So the verdict is computed ONCE, here, and every surface that states one reads this.
function _policyBlockers(item) {
  var out = [];
  if (item.cspBlocks)    out.push({ what: "CSP", detail: item.cspBlocks });
  if (item.trustedTypes) out.push({ what: "Trusted Types", detail: item.trustedTypes });
  return out;
}
function _blockerNames(blockers) {
  var n = [];
  for (var i = 0; i < blockers.length; i++) n.push(blockers[i].what);
  return n.join(" + ");
}

// THE ENCODE SET IS THREE STATES AND THIS READ TWO. `concolic_source_encodes` (solver/concolic.h) returns the
// bytes a source's own component percent-encodes, the EMPTY STRING for a declared source that encodes nothing,
// and NULL only for a source with no delivery declaration at all — and `emit_delivery` emits the empty string
// as an empty string, because `if (enc)` is true for it in C. On this side `if (item.sourceEncodes)` is FALSE
// for it, so a source that carries the attacker's bytes to the page UNTOUCHED — the strongest fact this field
// has, and the reason a raw-fragment JS-context breakout is real — read exactly like a source the engine never
// declared. Returns a node list; an empty one for a source that declares no percent-encode set.
function _encodeSentence(item) {
  if (typeof item.sourceEncodes !== "string") return [];   // undeclared source — _deliverySentence states that
  if (item.sourceEncodes === "")
    return ["the browser percent-encodes ", domElement("strong", {}, ["nothing"]), " in this source — the bytes "
            + "reach the page exactly as the attacker wrote them"];
  // AND THE DECLARATION IS A PRIOR, NOT AN OUTCOME — solve.h says so at `sourceDelivers` in those words, and
  // this sentence stated the prior AS the outcome ("so a candidate needing those bytes arrives escaped") on
  // every card that carried one. On a FIRED card that is a flat contradiction of the finding printed two lines
  // above it. Measured: an `innerHTML` sink fed `decodeURIComponent(location.hash.slice(1))` emits
  // poc `<svg onload=W>` (W the engine's witness) with sourceEncodes `" \"<>`"` AND sourceDelivers the SAME set — the page's own
  // decode hands back every byte the browser encoded — and the envelope told the reader those bytes "arrive
  // escaped" beside a PoC built out of them. Confirmed on real Chrome through the declared delivery: the
  // fragment arrives as `#%3Csvg%20onload%3DW%3E`, the page decodes it, and the handler runs.
  // THE TWO ARE HELD AGAINST EACH OTHER, which is the whole reason the engine emits both. `sourceDelivers` is
  // the MEASURED subset that reached a sink; its ABSENCE is NOT a licence to report the prior as a result — so
  // with no measurement the sentence says what the browser does and stops there.
  //
  // …AND THAT ABSENCE IS THREE FACTS, NOT THE TWO THIS SAID. solve.h says so at `sourceDelivers` in exactly
  // those words — "ABSENT IS THREE FACTS AND IS READ WITH `deliveryProbed` BELOW OR NOT AT ALL, and this entry
  // used to say TWO and name the wrong pair" — and this file carried the same wrong pair on the consumer side:
  // the source declares no percent-encode set (handled above, where a non-string `sourceEncodes` returns
  // early), no delivery probe of this search has reached a sink YET, or one HAS and the page destroyed every
  // token it was built out of. The third was the one with no name here, and it is the LOUDEST reading this
  // instrument takes: `deliv_seen` is raised per TOKEN FOUND (solve.c), so a probe the page ATE clears no byte
  // and emits no `sourceDelivers` at all — arriving at this branch byte-identically with a search the
  // scheduler has never run. The card printed "unmeasured here" over a finished answer, which is the exact
  // inversion §@S forbids: a rung whose ABSENCE and whose ZERO read alike, and the two take opposite work.
  // `deliveryProbed` is what splits them, counted at the ARRIVAL before a single token is looked for.
  //
  // ITS OWN ABSENCE IS READ AS A FACT ABOUT THE RECORD AND NOT ABOUT THE SEARCH, WHICH IS A SEAM DECISION AND
  // IS DELIBERATE. solve.c emits `deliveryProbed` only where the search HOLDS a delivery probe
  // (cand_has_delivery_probe), so on a current engine its absence is positive: a single-context class states
  // its vectors at detection and runs none, and a derived search over server-injected page state has no byte
  // in question.
  //
  // THE HALF OF THIS THAT SAID THE SHIPPED WASM PREDATES THAT PRODUCER IS DISCHARGED, AND IT COULD ONLY EVER
  // BE DISCHARGED BY AN INSTALL — which is why it stood: the claim is falsified by a BUILD, a build leaves no
  // commit, and the source it defers against is byte-identical at both revisions, so every git-based staleness
  // check answers "unchanged" while the fact has flipped. It read `deliveryProbed` occurring ZERO times in
  // extension/lib/qjs/qjs.wasm against `sourceDelivers` once. Re-run by CONTENT with a negative control, on
  // the artifact this tree now loads:
  //     strings extension/lib/qjs/qjs.wasm | grep -c deliveryProbed         # 1   (was 0)
  //     strings extension/lib/qjs/qjs.wasm | grep -c sourceDelivers         # 2   (was 1)
  //     strings extension/lib/qjs/qjs.wasm | grep -c deliveryProbedControl  # 0   — the probe is armed
  // So for a record THIS engine writes, an absent `deliveryProbed` is now the positive statement the first
  // paragraph describes, and the two-facts-under-one-absence reading is gone.
  //
  // AND THE STORE IS WHY THE DECISION BELOW DOES NOT CHANGE, WHICH IS A BETTER REASON THAN THE ONE IT
  // REPLACES AND IS RETIRED BY NO INSTALL. A record restored from IndexedDB may have been written by an
  // engine that did not emit the field at all, and "stored by an older build" is a different fact from "this
  // search holds no probe" — the same pair `endpoint-record.js` states at `pathParamsForced`, and the same
  // reason it crashes there rather than reading the absence. An install moves the PRODUCER and moves nothing
  // already on disk. So this still states NEITHER as a fact about the search: it reports what the RECORD
  // carries, which is true of a record from either engine and is the strongest claim this side is entitled
  // to. It must not say "yet" — that word fabricates a pending measurement for a search that may hold nothing
  // to measure with.
  var enc = ["the browser percent-encodes ", domElement("code", {}, [item.sourceEncodes]), " in this source"];
  var strong = function (text) { return domElement("strong", {}, [text]); };
  if (typeof item.sourceDelivers !== "string") {
    if (item.deliveryProbed > 0)
      return [enc, ", and a delivery probe of this search REACHED a sink " + item.deliveryProbed + " time"
              + (item.deliveryProbed === 1 ? "" : "s") + " and ", strong("not one"), " of its tokens was in "
              + "what arrived — the page destroyed the instrument itself, so the source's own transform is the "
              + "whole of the failure and no re-derivation reaches past it. A finished answer, not a distance"];
    if (item.deliveryProbed === 0)
      return [enc, ", so a candidate needs those bytes to survive the way in — this search HOLDS a delivery "
              + "probe and it has not reached a sink yet, so whether they do is unmeasured and this is a "
              + "scheduling state, not an answer about the source"];
    return [enc, ", so a candidate needs those bytes to survive the way in — this record states no delivery "
            + "probe arrival at all, so whether they do is unmeasured here and nothing on it says a probe was "
            + "ever run"];
  }
  if (item.sourceDelivers === "")
    return [enc, " and a run MEASURED that ", strong("none"), " of them arrives — the source's own transform "
            + "is the whole of the failure, and no re-derivation reaches past it"];
  if (item.sourceDelivers === item.sourceEncodes)
    return [enc, ", and a run MEASURED that ", strong("all"), " of them arrive anyway — the page performs the "
            + "round trip that undoes it, so the encode set defeats nothing here"];
  return [enc, ", and a run MEASURED ", domElement("code", {}, [item.sourceDelivers]), " of them arriving "
          + "anyway — the page undoes part of the transform, and an escape is constructed out of exactly that "
          + "subset"];
}

// The senders a pinned path demands, as a sentence: solve.h's `senderDemand` on a parked search and
// `principalPins` under an `unforgeable` verdict share one row grammar. A path reaching the sink pinned the
// victim's `event.origin`, so the payload must be posted by a document at that origin: a gadget there that
// itself forwards attacker-influenced data. The rows are the engine's, so their shape is asserted, never
// defaulted, and nothing here composes an origin the record does not name.
function _senderPinSentence(rows) {
  DCHECK(Array.isArray(rows) && rows.length > 0 && rows.every(function (r) {
           return !!r && typeof r.principal === "string" && typeof r.equals === "string"
               && typeof r.kind === "string" && typeof r.loose === "boolean"
               && (r.subject === undefined || typeof r.subject === "string");
         }),
         "an @S sender list reached the popup with no rows or with a row outside solve.h's grammar "
         + "({principal, equals, kind, loose[, subject]}) (" + JSON.stringify(rows) + ")");
  return rows.map(function (r) {
    return "a sender at " + JSON.stringify(r.equals) + " (the page tests `"
         + (r.subject !== undefined ? r.subject : "a value derived from " + r.principal) + "` "
         + (r.loose ? "==" : "===") + " that " + r.kind + ")";
  }).join(", or ");
}

// WHICH QUESTION A PARKED SEARCH IS STUCK ON, which is the whole content of the parked card and which one
// number could never say. `solve.h` emits four fields for exactly this and the panel rendered none of them,
// so two states needing OPPOSITE work printed byte-identically:
//   * `turns:0` — the WFQ has never once given this search the thread. Nothing has RUN, so "N breakouts run"
//     was itself false: `tried` is raised where a candidate is SEEDED (solve_seed_candidates), `turns` where
//     one is switched in (solve_flow_begin). This is a scheduling question.
//   * `turns:N, substituted:0` — the candidates have held the thread and NOT ONE of them reached its own
//     SOURCE READ, so their bytes never entered the page's program at all. A question about the PATH in front
//     of the source: a gate is turning these flows away. Nothing here is about the payload, the filter or the
//     sink, and no field could say it before — every other number on the record is observed AT a sink.
//   * `substituted:D, sinkStrings:0` — their bytes ARE in the page's program and no code-execution sink has
//     run at all while they were live. A distance-through-the-document question, and the opposite action.
//   * `sinkStrings:X, survived:0` — X sinks EXECUTED and not one byte of the candidate was in any string they
//     were handed. A question about the PAYLOAD's own transform or routing, and the opposite instruction to
//     the line above it.
// THOSE THREE WERE ONE SENTENCE, and it was the middle one said for all of them: "the flows run and do not
// get this far through the document". It is a confident wrong instruction for the first (the flows did not
// get as far as the READ, which is a different distance and a different fix) and for the third (the flows DID
// get that far; the bytes did not). §@S's tell exactly — a rung whose ABSENCE and whose ZERO read alike —
// which is what `survived:0` was, because a best-so-far ratchet is silent about how many times it looked.
//   * `turns:N, reached:0, survived:S>0` — their bytes DID get through the page's own transforms, S of L of
//     them, and no whole breakout arrived. The page's FILTER is what is eating the candidate: a question about
//     the BYTES, arriving long before the sink, and until `survived` existed it printed as the line above it.
//   * `reached:M, escaped:0` — they arrived and none reached an EXECUTABLE position: the bytes are still
//     inside the literal, comment or text they were written into. Also a question about the BYTES.
//   * `reached:M, escaped:E>0` — a program EXISTS and has not been run yet. That belongs to the flow's
//     sequence, and this card becomes a fired PoC when it runs.
// THE THIRD STATE USED TO BE READ OFF `fires` AND THAT WAS THE WRONG FIELD. `fires` counts every auto-firing
// handler in the parse INCLUDING the page's own template markup, so an innerHTML template that already carries
// an `<img onerror=…>` raised it for a candidate that escaped nothing — and this card stated "NONE reached an
// executable position" as a fact about the payload on evidence that was partly about the markup around it.
// `escaped` is the observation itself (solve.h: the eval sink asks ECMAScript §12's own scan whether the marker
// BEGINS an input element, the markup sink reads it out of an auto-firing handler, the URL sink asks whether
// the address survived as a `javascript:` one), so that is what the sentence is now computed from.
// `fires` ABSENT is a statement and not a missing field: solve.c emits it only for a class whose `queues_fire`
// is set, and the eval class evaluates its own argument (ECMAScript §19.2.1 eval ( source ), and §20.2.1.1.1
// CreateDynamicFunction ( ctor, newTarget, kind, paramArgs, bodyArg ) for the Function form), so there is no
// queue to count. A `0` written there would read as "nothing executable" when it means "nothing to queue" —
// which is why this reads the absence positively rather than defaulting it.
function _parkedProgress(item) {
  // THE ONLY FACT ON THIS RECORD ABOUT A CANDIDATE'S OWN TERMINATION, AND IT HAD NO READER ANYWHERE — solve.c
  // emitted it, `git grep -l -F candEnds` answered that one file tree-wide, and §@S: an observation with a
  // computed writer and no reader is not a mechanism. It is the SAME shape as `witnessed` above it and was
  // found the same way, by the record-field contract audit, which reported it as a name a producer emits and
  // nothing reads. Every other numeric field of this record has a reader in this file; this one did not.
  // ASSERTED AND NEVER DEFAULTED, WHICH THE PRODUCER'S OWN CONTRACT LICENSES: solve.c writes this row
  // UNCONDITIONALLY and says so in as many words — "0 IS THE LOAD-BEARING VALUE: it is the state this engine is
  // in, so an omission here would be the defect rather than a statement". So absence is not a positive fact the
  // way `fires` and `survivedAt` are, and a `|| 0` here would turn a stale artifact into a plausible datum in
  // the one arm below that is read as a conclusion. The TYPE is asserted and never the content: a search whose
  // every flow is still live legitimately reads 0, and that arm is the load-bearing one.
  // AND THE CURRENTLY INSTALLED ARTIFACT DOES NOT CARRY IT, WHICH IS A STALE ARTIFACT AND NOT AN UNLANDED
  // PRODUCER — checked by CONTENT with both controls armed, never by timestamp, which is how the
  // `runwayPerMille` note below checks the same thing: `candEnds` occurs 0 times in extension/lib/qjs/qjs.wasm
  // while `runwayPerMille`, `survivedOf`, `witnessed`, `substituted` and `resumedWithdrawn` each occur and an
  // invented name occurs 0, and the reason is that the artifact's own stamp names a revision whose solve.c
  // contains the string 0 times and which is 73 commits behind the branch. So the producer half is LANDED and
  // what lags is an INSTALL. THE OBSERVATION THAT RETIRES THE DEFERRAL and the act that makes it true, because
  // an observation with no actor reads as merely pending: `candEnds` occurring in extension/lib/qjs/qjs.wasm,
  // which becomes true when whoever owns the builds installs an artifact of a revision containing the emit —
  // no edit here can make it true and none is owed.
  DCHECK(typeof item.candEnds === "number",
         "a parked search arrived with no candEnds — solve_json_array writes that row unconditionally on every " +
         "parked entry and states that its 0 is the load-bearing value, so an absence is this seam's contract " +
         "broken rather than a fact about the search. Either the installed artifact predates the row, in which " +
         "case install one of a revision that emits it, or the producer has stopped writing it and the two " +
         "readings this card splits on below have gone back to being one sentence.");
  var held = 'its candidates have held the thread ' + item.turns + ' time' + (item.turns === 1 ? "" : "s");
  // …AND WHICH SEGMENT THAT WAS, WHICH IS THE HALF A SIZE CANNOT SAY AND THE HALF A MUTATION ACTS ON.
  // `survivedAt` is the offset into the CANDIDATE at which the longest surviving run begins (solve.h), so the
  // two readings take OPPOSITE work: a run beginning at byte 0 is a payload whose TAIL broke — the escape
  // opened and its terminator never arrived — and one beginning later is a payload with no longer contiguous
  // run ahead of it, so what broke is the HEAD and the escape never opened at all. Same gap, same sentence,
  // until this line. `survivedTo` says where that segment landed in the string the sink was handed, which is
  // what distinguishes a run that arrived at the front of a large template from one buried inside it.
  // ABSENT IS NOT ZERO AND IS NOT DEFAULTED HERE: solve.c omits the pair exactly when no run was recorded, the
  // biconditional is asserted where the record arrives, and the `survived === 0` branches below never reach
  // this string. Nothing is claimed about bytes OUTSIDE the run — a shorter run of them may have survived
  // elsewhere — so the sentence states what the longest run says and no more.
  var seg = item.survived === 0 ? ""
    : item.survivedAt === 0
      ? (item.survived === item.survivedOf
         ? ' (all of it, contiguous, landing at byte ' + item.survivedTo + ' of what the sink was handed)'
         : ' — its leading ' + item.survived + ', landing at byte ' + item.survivedTo + ' of what the sink was '
           + 'handed, so what broke is the TAIL')
      : ' — the segment beginning at byte ' + item.survivedAt + ' of the candidate, landing at byte '
        + item.survivedTo + ' of what the sink was handed, with no longer contiguous run ahead of it, so what '
        + 'broke is the HEAD';
  var got  = item.survived + ' of ' + item.survivedOf + ' bytes of the furthest candidate' + seg;
  // HOW MANY OF THIS SEARCH'S CANDIDATES HAVE NEVER BEEN SEEN AT A SINK — counted, never indexed. solve.h
  // says the inert context probe is entry 0 of a DERIVED class and that it is told apart by carrying no
  // marker; deciding WHICH entry is the probe from its POSITION would be this view restating a producer fact
  // it cannot check, which is the drift these cards exist to end. A count needs no such claim and answers the
  // question anyway: with `survived` saturated at a full-length run, "and N of its M candidates have never
  // been seen at a sink" is what says the run belongs to one candidate and the others never travelled.
  // …AND A ZERO THERE IS TWO OPPOSITE FACTS UNTIL `withdrawn` SPLITS THEM, which is the same producer-states-it
  // rule one paragraph up. A candidate the search WITHDREW was never seeded at all — the delivery table it was
  // constructed under narrowed afterwards and its bytes are now known not to arrive — so its `survivedBy` entry
  // is 0 for a reason that has nothing to do with distance, while the branch below tells the reader a
  // never-seen candidate "has not re-traversed the document yet". That is the wrong instruction: nothing is
  // going to re-traverse anything, and what the page needs is a decode or another source. So the two are
  // counted apart and only the SENT ones are called unseen.
  // The column's presence and its length are asserted once, in the parked block that calls this — restating
  // them here would be the same contract in two places, free to disagree.
  var withdrawn = 0, unseen = 0;
  item.survivedBy.forEach(function (n, i) {
    if (item.withdrawn[i]) withdrawn++;
    else if (n === 0) unseen++;
  });
  var alsoUnseen = (unseen
    ? ', and ' + unseen + ' of its ' + item.survivedBy.length + ' candidate'
      + (item.survivedBy.length === 1 ? "" : "s") + ' ' + (unseen === 1 ? 'has' : 'have')
      + ' never been seen at a sink at all'
    : "")
    + (withdrawn
    ? ', and ' + withdrawn + ' more ' + (withdrawn === 1 ? 'was' : 'were') + ' WITHDRAWN before running — the '
      + 'search measured that the bytes ' + (withdrawn === 1 ? 'it needs' : 'they need') + ' do not survive '
      + 'delivery through this source, so ' + (withdrawn === 1 ? 'it was' : 'they were') + ' never sent'
    : "");

  // …AND A CANDIDATE THIS BUILD REFUSED AT THE DOOR IS NOT A CANDIDATE THE SCHEDULER HAS NOT REACHED, WHICH IS
  // THE STATE `turns:0,tried:0` COULD NOT SAY. A parked record carries bytes an EARLIER session derived, and
  // solve_resume_candidate seeds this search's delivery table from the root's carrier declaration the moment
  // the root arrives — so a record written before that narrowing names a payload this build positively
  // contradicts, and it is withdrawn at the door. solve.h is explicit that NEITHER `tried` NOR `resumed` moves
  // for it, because both count candidate RUNS and a withdrawn record has none. Without this field a search
  // whose every parked candidate was refused reports `tried:0,resumed:0,turns:0` byte-identically to a search
  // nothing was ever parked for, and the branch below states the SECOND for both — "seeded and queued and
  // nothing has run yet, so this is a scheduling state and not a search that failed" — which is a confident
  // wrong instruction for the first: nothing is queued, nothing is coming, and what happened is that this
  // build's carrier rules have moved past a stored recipe. The two take opposite work, so they are told apart
  // before the sentence that is wrong about one of them.
  // COUNTED AND NEVER SUBTRACTED FROM ANYTHING. It is disjoint from `tried` and from `resumed` by the producer's
  // own statement, so there is no arithmetic here to perform and none is attempted; the recipe outlives the
  // bytes (solve.h), so the path itself comes back as an ordinary exploration flow that re-opens the search
  // against the narrowed table, and this sentence says so rather than reporting a loss.
  var refused = item.resumedWithdrawn === 0 ? ""
    : ', and ' + item.resumedWithdrawn + ' parked candidate'
      + (item.resumedWithdrawn === 1 ? ' was' : 's were') + ' WITHDRAWN AT THE DOOR when '
      + (item.resumedWithdrawn === 1 ? 'it' : 'they') + ' came back from a previous session — this build\'s '
      + 'delivery table has narrowed past the recipe that wrote ' + (item.resumedWithdrawn === 1 ? 'it' : 'them')
      + ', so ' + (item.resumedWithdrawn === 1 ? 'its bytes are' : 'their bytes are') + ' known not to arrive '
      + 'through this source and ' + (item.resumedWithdrawn === 1 ? 'it' : 'they') + ' never ran. The path is '
      + 'not lost: it comes back as an ordinary flow that re-opens this search against the narrowed table';
  // FOLDED INTO `held` SO IT REACHES EVERY BRANCH BELOW AND NOT ONLY THE ONE THAT IS WRONG ABOUT IT. A
  // withdrawal is a fact about the SEARCH, not about the state the card happens to land in, and every sentence
  // under this point accounts for what ran out of `tried` and `payloads` — neither of which a withdrawn record
  // is in. Reporting it only where `turns === 0` would leave a search that ran ten turns and refused four
  // stored candidates describing its distance out of an account with a hole in it.
  held += refused;
  if (item.turns === 0)
    return (item.resumedWithdrawn > 0
            ? 'nothing has run for this search' + refused + (item.tried > 0
               ? ', and its ' + item.tried + ' other candidate' + (item.tried === 1 ? ' is' : 's are')
                 + ' seeded and queued'
               : ' — and it holds no other candidate at all, so this is NOT a scheduling state and no turn '
                 + 'will change it')
            : 'the scheduler has not yet given this search a turn — its ' + item.tried + ' candidate'
              + (item.tried === 1 ? " is" : "s are") + ' seeded and queued and NOTHING has run yet, so this is '
              + 'a scheduling state and not a search that failed');
  // THE RUNWAY STATE, CHECKED BEFORE EVERY SINK ONE BECAUSE ALL OF THEM ARE WRONG ABOUT IT — INCLUDING THE
  // PROBE BRANCH BELOW. `substituted` is raised where the page's own source read hands back the candidate's
  // bytes (solve.h), so its site is the lowest one in the page's own program. A zero here is
  // not a thinner reading of the distance question further down, it is a DIFFERENT question — about the path
  // in front of the SOURCE — and every sentence below names the wrong distance for it. It also subsumes the
  // probe branch's own `witnessed === 0` arm rather than competing with it: a context is READ off a string a
  // real run handed the sink, so a search that has never substituted cannot have witnessed one, and the arm
  // that would otherwise fire says "the probes have not got this far through the document" when what happened
  // is that they never got as far as the read.
  // THE RUNWAY SPLITS THAT SENTENCE IN TWO, AND THE TWO TAKE OPPOSITE WORK. `runwayPerMille` is the report's
  // copy of the ladder rung BELOW the delivery (flow.h's `cand_replay`, sampled by solve.c's observe_runway at
  // every switch-in and once more at the flow's end, ratcheted over the search), and it is the only number on
  // this record whose observation site is IN FRONT of the source read — every other one is at it or past it,
  // which is §@S(i)'s requirement that a rung be observed strictly before the thing it is a distance to.
  //   0     — no arm of a candidate's own recorded path has been OBSERVED consumed. TWO states under one
  //           reading, and this card cannot separate them: the replay was turned back at its first arm, or no
  //           arm was ever offered because the search has no recorded path. solve.c's own declaration now
  //           records the measurement — every `location.hash` record reads 0 here across 76 logs.
  //           AND THE PREDICTION THAT SHAPED THIS BRANCH WAS REFUTED BY THE FIRST BUILD THAT COULD SCORE IT,
  //           which is recorded here because the wrong half was an INSTRUCTION and instructions get followed.
  //           The reading was that `location.hash` records read 0 because their detecting flow decided no
  //           branch, so the frozen path had zero length and the work was at the DETECTION. The refuter was
  //           pinned in advance as "any hash row with arms > 0 and walked 0", and it fired on the first run
  //           to carry the fields: hash records at arms=11, walked=0. The path is ELEVEN arms and none were
  //           consumed, so the first-arm reading is the live one and the no-path reading is not.
  //           WHAT IS STILL OPEN IS NARROWER AND IS NOT THIS CARD'S: `observe_runway` samples a candidate at
  //           its switch-in and at its finish and nowhere between, so a walked of 0 is a refusal at the first
  //           arm OR an interval nobody sampled. Those take opposite work and the entry cannot separate them.
  //           THE FIRST INSTRUMENT PROPOSED FOR THAT WAS `distMax` AND HALF OF IT WAS WRONG, recorded because
  //           the wrong half was the half that would have been acted on. Its sound direction stands: `distMax`
  //           is the max of flow_distance over the whole frontier at every census and its rungs are each
  //           non-negative, so a `distMax` of 0 everywhere forces every flow's replay fraction to have been 0.
  //           The claimed converse — that a NONZERO `distMax` over a walked of 0 catches the under-read — is
  //           false, and by construction rather than by luck: it is a MAX, so any one search that walks its
  //           whole path pins it and no value the other flows take can move it. Measured: a run read
  //           `distMax` 0.200, which with FLOW_RUNGS_N of 5 is a rung sum of exactly 1.0, and since a nonzero
  //           survival rung requires a delivered one (which would carry the sum past 2.0) the only
  //           decomposition is one flow at a full replay — which that run had, in two records reading 1000.
  //           WHAT ACTUALLY SEPARATES THEM IS ON THE ENTRY ALREADY AND IS PER-SEARCH, so no other search can
  //           mask it: `tried` counts the candidate FLOWS seeded and `turns` counts their SWITCH-INS, and the
  //           runway is sampled at exactly those switch-ins. So `turns > tried` means some flow was switched
  //           in twice and was therefore sampled AFTER holding the thread for a whole turn — and a walked of 0
  //           beside it is a real refusal at the first arm. `turns == tried` means every flow was sampled once,
  //           before it ran, and the zero says nothing at all.
  //           AND THE READING HAS BEEN PERFORMED, so this is a note rather than an open question — but the
  //           framing above is a DICHOTOMY and the pair has THREE states. Over the terminal `@S` list of
  //           every log in the corpus, `turns < tried` is a large minority: more candidate flows were seeded
  //           than switch-ins were counted, so some seeded candidate was never handed the thread at all, and
  //           a record like that mixes flows that ran with flows that did not — NEITHER branch. It does not
  //           bite here, measured rather than hoped: every record carrying a walked of 0 is in the
  //           `turns > tried` bucket and none is in `turns == tried`, so the refusal reading holds. The
  //           derivation travels as a command and not a count, because the counts move: take the LAST `@S`
  //           line of each log — never every line, since a census series mixes one candidate before it ran
  //           with the same candidate after — bucket by `turns` against `tried`, read `runwayWalked` in each.
  //           WHAT DOES NOT MOVE: a two-branch pigeonhole over two counters is exhaustive only where one
  //           cannot exceed the other, and nothing here guarantees that.
  //           THE PRODUCER FLAG THIS USED TO WAIT FOR NOW EXISTS AND THE SENTENCE THAT SAID OTHERWISE IS GONE:
  //           it read "names the producer flag that would tell them apart. Until it exists, this is not a
  //           distance", and it went stale the moment solve.c gained `runwayArms` — the arm count of the frozen
  //           re-injection path, where 0 IS "this search has no recorded path" and N beside a 0 here IS the
  //           first-arm reading. `runwayWalked`/`runwayOf` split the same zero once more, since this field's
  //           own conversion rounds any path past 2000 arms with one arm consumed down to 0.
  //           THE READ IS NO LONGER DEFERRED, AND WHAT RETIRED IT IS THE OBSERVATION THE DEFERRAL NAMED
  //           RATHER THAN AN ARGUMENT. It read "the three names are ABSENT from extension/lib/qjs/qjs.wasm
  //           today", which was a claim about an ARTIFACT and went stale the moment one was produced —
  //           §A-CROSS-BOUNDARY-DIFF's own asymmetry, since this file deploys on WRITE and the engine's C is
  //           live only after a build. Re-checked by CONTENT and never by timestamp, with `runwayPerMille` as
  //           the positive control and an invented name as the negative one: all three now occur, the positive
  //           control occurs, the invented one does not. The branch above reads them.
  //           THE CURRENCY GATE IS WHAT MAKES THAT READ SAFE, AND IT COST A STAMP BUMP THE DEFERRAL DID NOT
  //           FORESEE. lib/store-record.js's `_srParkedSinkCurrent` now requires the three, so a record
  //           reaching this card has been judged to carry them; but that predicate is only ASKED of a store
  //           whose stamp predates the kind, and at the stamp every live store carries it would have been
  //           ASSERTED — an abort of the whole restore rather than the shed the deferral predicted. The
  //           deferral was right about the hazard and one category too small about its size. `_STORE_SHAPE`
  //           and `securityFindings.statedFrom` move with the predicate in the same diff, which puts those
  //           stores back on the ask arm where a short record is shed against its `pageUrl` recipe.
  //   1000  — SATURATED, which is not "nearly at the read". solve.c's own declaration is explicit that what
  //           this is a fraction of is DECISION ARMS and not statements, so a candidate whose recorded path is
  //           short saturates here while still far from its source read in program order: the bottom rung is
  //           spent and the remaining runway is UNMEASURED BY IT. A card that said "almost there" would be
  //           restating the comparator's arithmetic as a claim about the page's program.
  //   middle — the replay is consuming its path and stopping partway, which is the distance question this
  //           branch has always been read as, and the only one of the three it was ever right about.
  // IT UNDER-READS AND NEVER OVER-READS, which is solve.c's own named residual (a candidate that walks part of
  // its runway and is then parked contributes only what its last switch-in saw), so a low number is read as a
  // floor and never as a measured stop. That asymmetry is why the 0 arm speaks about the FIRST ARM — the one
  // reading no under-sampling can manufacture — rather than about a distance.
  // ITS ABSENCE WAS THE DEFECT THIS REPLACES, AND THE DEFERRAL THAT STOOD HERE WAS TRUE WHEN IT WAS WRITTEN.
  // It said a reader here would speak a protocol the shipped wasm does not implement (§A-CROSS-BOUNDARY-DIFF),
  // and that was exactly right on the day: the trusted zone's JS is interpreted from the tree and deploys on
  // WRITE while the C is live only after a build. What retired it is not an argument, it is the build — the
  // clause is a claim about an ARTIFACT and it went stale the moment one was produced. Checked the way the
  // `deliveryProbed` note below checks the same thing, by CONTENT and never by timestamp: `runwayPerMille`
  // occurs in extension/lib/qjs/qjs.wasm, beside `survivedOf` which this card already reads and unlike a name
  // no producer writes, so both halves are live and the deferral has nothing left to defer.
  if (item.substituted === 0)
    return held + ' and NOT ONE of them reached its own SOURCE READ — the substitution is performed where the '
         + 'page reads the attacker source, and it has never once happened for this search, so these bytes '
         + 'have never been in the page\'s program at all. '
         // AND WHICH QUESTION THAT IS, WHICH THIS SENTENCE ASSERTED OUTRIGHT AND IS NOT THIS CARD'S TO DECIDE.
         // It read `That is a question about the PATH in front of the source`, and the producer's own banner
         // says that reading needs `candEnds` beside it: with no flow of this search ENDED, nothing it has run
         // got there and nothing in front of the source has been shown to turn anything away, so the work is
         // THREAD and not a gate to find — solve.c calls that "the load-bearing one". The retired clause is
         // kept in its own words because the arithmetic invites it: a search that has never substituted LOOKS
         // like a search something is refusing, and the two states take opposite work.
         // `candEnds:N` LICENSES THE PATH READING AND NOTHING MORE. It says at least one flow ended short of
         // the read; it does not say all of them did, because a candidate session is a TREE of flows and N ends
         // against N seeds can be one candidate that forked N times — solve.c records that over-reading as a
         // clause it retired, and this card must not re-commit it one consumer over.
         + (item.candEnds === 0
            ? 'NOT ONE FLOW of this search has ENDED, so nothing has been shown to turn anything away and this '
              + 'is a question about the SCHEDULE rather than a gate to find — the runway readings that follow '
              + 'are about flows still LIVE and short of the read, never about a stop: '
            : item.candEnds + ' of its flows have ENDED short of that read, so something in front of the source '
              + 'is turning them away and this IS a question about the PATH — though not that ALL of them are '
              + 'done, since a candidate session forks and these count flow finishes against seeds. The runway '
              + 'says WHICH question: ')
         + (item.runwayPerMille === 0
            ? (item.runwayArms === 0
               ? 'this search was never offered a recorded path at all — the flow that detected the sink '
                 + 'decided no branch, so the frozen re-injection path is empty and there was nothing for any '
                 + 'candidate to replay. The fraction beside it is a TAUTOLOGY and not a measurement, and a '
                 + 'reader who takes it for one hunts a gate that refuses an arm for a search that was never '
                 + 'offered one. The work is at the DETECTION'
               : item.runwayOf === 0
                 ? 'a path of ' + item.runwayArms + ' arm' + (item.runwayArms === 1 ? '' : 's') + ' WAS frozen '
                   + 'for this search and NO REPLAY POSITION WAS EVER SAMPLED — the producer records the pair '
                   + 'only from a candidate that had a denominator to be a fraction of, so this zero is the '
                   + 'absence of an observation rather than an observation of nothing. Nothing here says the '
                   + 'replay was turned back; it says nobody looked'
                 : item.runwayWalked === 0
                   ? 'a path of ' + item.runwayArms + ' arm' + (item.runwayArms === 1 ? '' : 's') + ' WAS '
                     + 'frozen for this search and the best position anybody sampled consumed NONE of it '
                     + '(0 of ' + item.runwayOf + ') — so the path was offered and not walked, which is a '
                     + 'question about what stands in front of the replay\'s first branch. That gate IS the '
                     + 'thing to look at: this card used to say the opposite on a prediction and the first '
                     + 'build to publish these fields refuted it. What is still open is narrower — whether '
                     + 'this was a refusal at the first arm or an interval nobody sampled, since the producer '
                     + 'samples a candidate only at its switch-in and at its finish'
                   : 'the fraction is ROUNDING and not a stop: ' + item.runwayWalked + ' of ' + item.runwayOf
                     + ' arms were consumed, which is below the one part in two thousand this field\'s '
                     + 'conversion can resolve, so it prints 0 for a replay that IS walking its path. Read '
                     + 'the pair and not the fraction here; the frozen path was ' + item.runwayArms + ' arm'
                     + (item.runwayArms === 1 ? '' : 's') + ' long')
            : item.runwayPerMille >= 1000
              ? 'they consumed the WHOLE of their recorded path and the source read is still ahead of them. '
                + 'That rung is SATURATED and is directing nothing further — and it is a fraction of decision '
                + 'ARMS, not of the page\'s program, so this says the ladder has run out of runway to measure '
                + 'and NOT that the read is close'
              : 'they consumed ' + (item.runwayPerMille / 10) + '% of their own recorded path and stopped, so '
                + 'something in front of the source is turning these flows away partway through the replay')
         + '. Nothing here is about the payload, the page\'s own filter or the sink';
  // THE STATE THE OTHER FOUR CANNOT SAY, AND IT IS CHECKED BEFORE THEM BECAUSE THEY ARE WRONG ABOUT IT. When
  // every candidate this search has run is an inert probe, no breakout has been CONSTRUCTED — so `reached:0`
  // is not a distance question and not a filter question, and the two branches below state both of those as
  // if they were the only possibilities. Measured on an `innerHTML` sink fed the RAW fragment: `turns:2,
  // reached:0, survived:14, survivedOf:14`, and the card said the bytes "were cut down by the page's own
  // FILTER" or had "not re-traversed the document yet". Neither happened. The fragment percent-encode set
  // (URL §1.3 "Percent-encoded bytes") holds SPACE, `"`, `<`, `>` and backtick, the delivery probe MEASURED
  // that none of them arrives, and the derivation therefore built nothing to send — which is the search
  // working, not failing, and the one reading that tells the user this page needs a DECODE in it before any
  // markup breakout is possible at all. `probes` is the producer's own count (solve.h); it is never derived
  // here from position, because the marker vocabulary that tells a probe apart is the engine's.
  //
  // …AND THAT BRANCH WAS ITSELF TWO OPPOSITE STATES UNDER ONE SENTENCE, WHICH IS THE DEFECT IT WAS ADDED TO
  // END, COMMITTED ONE LEVEL DOWN. `payloads == probes` says a derivation built nothing; it does NOT say the
  // derivation ever RAN. A derived class reads its breakout off the string a REAL run handed the sink, so
  // with no such string there is nothing to read — solve.c's derive_from_witness asserts exactly that
  // (`nwit > 0`) and is the only route to queue_derived, so `witnessed:0` means NO DERIVATION HAS HAPPENED
  // and `witnessed:N` means N contexts were read and none of them could be left. Those take opposite work:
  // the first is the same distance-through-the-document question `turns` and `survived` are asked for, the
  // second is the joint solve's CORRECT and final answer for a percent-encoded source. The sentence below
  // stated the SECOND for both, so a search whose probe had simply not got there yet was told the page
  // "needs a decode, or another source" — a confident wrong instruction, and the exact tell §@S names: a rung
  // whose ABSENCE and whose ZERO read alike.
  // `witnessed` IS THE ENGINE'S OWN OBSERVATION AND IT HAD NO READER. solve.c counts it (`nwit`, deduped by
  // the witness text so two writes of one template are one context), emits it on every parked entry of a
  // deriving class, and nothing in the shipped path read it — §@S: an observation with a computed writer and
  // no reader is not a mechanism. It is read here, never re-derived: a view cannot tell from `payloads`
  // whether a probe arrived, because arrival is measured on a string the popup never sees.
  // ABSENT IS NOT ZERO AND IS NOT A CASE HERE. solve.c emits `witnessed` only for a class that DERIVES, and
  // only such a class has probes at all (its `nprobe` counts the leading probe entries; a single-context
  // class states its vectors at detection and has `probes:0`), so this branch — which requires `probes > 0` —
  // is reached only where the field is present. The parked block asserts that biconditional rather than
  // letting a `=== 0` here silently answer for a missing field.
  // …AND THE CROSS-SESSION RUN IS ANSWERED BEFORE THE PROBES-ONLY BRANCH, because that branch's whole sentence
  // is false of it. "Every one of them was an inert PROBE, so there is nothing that could arrive" is a claim
  // about the runs and reads them off the LIST, and a candidate rebuilt out of the cold tier carries its
  // payload on the resumed FLOW and is in no row — so the branch below would tell the reader nothing could
  // arrive about a search whose furthest run is a real breakout that did. It is also the strongest thing a
  // parked @S entry can say: this search is older than this session, its bytes were derived and parked
  // somewhere else, and they came back and were re-run against today's page.
  if (item.resumed > 0 && item.payloads.length === item.probes)
    return held + ', and ' + item.resumed + ' of its ' + item.tried + ' run'
         + (item.tried === 1 ? "" : "s") + ' came back from a PREVIOUS SESSION — those candidates were derived '
         + 'and parked before this run, and their bytes ride the resumed flow rather than this session\'s '
         + 'list, which is why nothing below is an attack of this session\'s. '
         + (item.reached > 0
            ? 'They reached this sink ' + item.reached + ' time' + (item.reached === 1 ? "" : "s")
              + ' and did not fire, so this is a question about the BYTES: a breakout an earlier session built '
              + 'arrives at today\'s page and does not break out of it'
            : 'They have not reached this sink yet, so this is a distance question through today\'s document '
              + 'and not one about the payload');
  if (item.payloads.length && item.payloads.length === item.probes) {
    if (item.witnessed === 0)
      return held + ' and every one of them was an inert PROBE whose bytes have NOT yet been seen at this '
           + 'sink — a breakout for this class is READ off the string a real run hands the sink, so with no '
           + 'context read there has been nothing to derive one from and the derivation has never run. That '
           + 'is a distance question, the same one `turns` and `survived` are asked for: the probes have not '
           + 'got this far through the document yet, and nothing here says anything about whether this '
           + 'source can carry an escape';
    // …AND THE PRESCRIPTION AT THE END OF IT RESTED ON THE WRONG INSTRUMENT'S ARRIVAL. This branch is reached
    // on `witnessed > 0`, and solve.c says in as many words that the two counts are one question asked of two
    // instruments — "`witnessed` says the CONTEXT probe reached the sink; this says the DELIVERY probe did".
    // The sentence claimed the probes had measured "which of the source's declared bytes survive delivery"
    // and then instructed the reader to reach for a decode, off a delivery measurement that the CONTEXT
    // probe's arrival says nothing whatever about. With `deliveryProbed:0` that instruction is confident,
    // specific and unsupported — the same failure one rung down as the one this branch was added to end. So
    // the delivery clause is stated only where the delivery probe actually arrived, and the seam arm keeps
    // the context half (which `witnessed` does establish) while declining the delivery half the record on a
    // pre-`deliveryProbed` engine cannot answer.
    var builtNothing = held + ' and every one of them was an inert PROBE — ' + item.witnessed + ' sink context'
         + (item.witnessed === 1 ? ' was' : 's were') + ' READ and the derivation built no escape from '
         + (item.witnessed === 1 ? 'it' : 'any of them') + ', so this search has not constructed a breakout '
         + 'at all and there is nothing that could arrive. ';
    if (item.deliveryProbed > 0)
      return builtNothing + 'The probes measure the context AND, on ' + item.deliveryProbed + ' separate '
           + 'arrival' + (item.deliveryProbed === 1 ? "" : "s") + ', which of the source\'s declared bytes '
           + 'survive delivery — and a derivation that builds nothing from both of those together is the '
           + 'search reporting that the bytes an escape needs cannot reach this sink through this source. '
           + 'That is neither a scheduling nor a filter question: it is answered by a decode, or by another '
           + 'source';
    if (item.deliveryProbed === 0)
      return builtNothing + 'What has been measured is the CONTEXT only: this search\'s delivery probe has '
           + 'not reached a sink even once, so which of the source\'s declared bytes survive the way in is '
           + 'still unmeasured. The context read alone gave the derivation nothing to build from — that is a '
           + 'statement about this sink\'s context, and NOT yet the finding that this source cannot carry an '
           + 'escape';
    return builtNothing + 'The context probes measure where in the parse the bytes land, and this record '
         + 'states no delivery-probe arrival beside them — so whether the source\'s declared bytes survive '
         + 'the way in is not answered here, and a decode is not yet established as what this needs';
  }
  if (item.reached === 0 && item.sinkStrings === 0)
    return held + ', their bytes entered the page\'s own program ' + item.substituted + ' time'
         + (item.substituted === 1 ? "" : "s") + ', and NO code-execution sink has run at all while they were '
         + 'live — so the flows get past the source read and do not get as far as a sink. A distance question, '
         + 'and not one about the payload';
  if (item.reached === 0 && item.survived === 0)
    return held + ', their bytes entered the page\'s own program ' + item.substituted + ' time'
         + (item.substituted === 1 ? "" : "s") + ', and ' + item.sinkStrings + ' string'
         + (item.sinkStrings === 1 ? " was" : "s were") + ' handed to a code-execution sink with NOT ONE BYTE '
         + 'of the candidate in ' + (item.sinkStrings === 1 ? "it" : "any of them") + '. The sinks RAN and the '
         + 'flows got there; what did not is the payload — the page transformed it past recognition or never '
         + 'routes this value to a sink at all. A question about the PAYLOAD, and the opposite of a distance '
         + 'one';
  if (item.reached === 0)
    return held + ' and ' + got + ' survived the page\'s own transforms to a sink' + alsoUnseen
         + ', but no whole breakout has ARRIVED at this sink. A candidate that has never been seen at a sink '
         + 'has not re-traversed the document yet; one whose bytes arrived short of their own length was cut '
         + 'down by the page\'s own FILTER. Those are different questions and this line separates them';
  if (item.escaped === 0)
    return item.reached + ' breakout' + (item.reached === 1 ? "" : "s") + ' arrived at the sink and NONE '
         + 'reached an executable position — the bytes are still inside the literal, comment or text they were '
         + 'written into, so the parse never runs them (' + got + ' survived). A question about the payload';
  if (item.fires === undefined && item.sink === "innerHTML")
    return item.escaped + ' arrival' + (item.escaped === 1 ? "" : "s") + ' put the marker in an event handler of '
         + 'the parsed markup and the browser never dispatched it — the element\'s event does not fire in this '
         + 'context (an svg written after the document loaded, an img whose src loads), so a question about the '
         + 'element the escape ends in';
  if (item.fires === undefined)
    return item.escaped + ' arrival' + (item.escaped === 1 ? "" : "s") + ' reached an executable position and '
         + 'the marker did not call — this sink EVALUATES its own argument, so the escape is out of its §12 '
         + 'state and the Script the page built around it either does not parse or threw before the call';
  return item.fires + ' executable program' + (item.fires === 1 ? "" : "s") + ' queued from ' + item.escaped
       + ' escaped arrival' + (item.escaped === 1 ? "" : "s") + ' and not yet run — the breakout EXISTS; this '
       + 'card becomes a fired PoC when the flow that holds it is scheduled';
}

// WHAT THE SEARCH ACTUALLY RAN, which is the field of the four that is not a count — and the state a parked
// search is most often in (arrived, did not fire) is a question about the BYTES that no quantity answers.
// Returns a node list, empty when the search holds no payload.
//
// AN EMPTY LIST IS A POSITIVE STATEMENT AND NOT A HOLE. solve.c raises `tried` for a COLD-RESUMED candidate
// (solve_resume_candidate) whose payload rides the resumed flow rather than this session's record, and its own
// DCHECK permits `npl == 0 || tried > 0` for exactly that reason. So an empty list beside a non-zero `tried`
// says the candidates came back from the cold tier, never that the search constructed nothing.
//
// WHICH ENTRY IS THE INERT CONTEXT PROBE IS NOT RE-DERIVED HERE. solve.h says the probe is told apart by
// carrying no marker, and the marker vocabulary is the engine's; guessing it from the ORDER ("entry 0") would
// be this view restating a producer fact it cannot check, which is the drift the whole card exists to end.
function _payloadList(item) {
  if (!item.payloads.length) return [];
  return [domElement("div", { class: "card-poc" }, [
    domElement("span", { class: "poc-lbl", title: "the candidates this search has run, as the search built them " +
                         "— never as the browser delivers them; the source's own transform is stated " +
                         "separately, beside this" }, ["candidates run"]),
    item.payloads.map(function (p) { return [" ", domElement("code", { class: "poc-payload" }, [String(p)])]; }),
  ])];
}

// The finding's script: a link when its address is http(s), its label otherwise.
function _secSourceLink(e) {
  return e.sourceUrl && /^https?:\/\//i.test(e.sourceUrl)
    ? domLink(e.sourceUrl, { title: e.sourceUrl }, [e.srcLabel])
    : e.srcLabel;
}

// Stable key for a FIRED finding card within a tab. The engine emits one record per (sink, source); key by
// that + the script the sink lives in.
//
// NOTHING HERE IS DEFAULTED. This runs only from the fired loop, below the DCHECK that sink/source/poc are all
// present, so `|| "?"` / `|| ""` beside them was the release behaviour of a contract already declared — and it
// was not inert: two drifted records both missing a poc collapse onto ONE key, so the second card's verify
// result lands in the first card's row and reports Chrome's answer about the wrong payload. `sourceUrl` is the
// one genuinely optional half — the engine analyses inline script that has no address of its own and bridge.js
// carries that as "" — so the empty case is NAMED rather than filled.
function _findingKey(entry) {
  const it = entry.item;
  return (entry.sourceUrl || "(inline)") + "|" + it.sink + "|" + it.source + "|" + it.poc;
}


function renderSecurityPanel() {
  const container = document.getElementById("security-findings");
  const empty = document.getElementById("security-empty");

  // `tabData` ABSENT and `securityFindings` ABSENT ARE TWO DIFFERENT STATEMENTS, and `tabData?.x || []` said
  // the same thing for both. A null tabData is "GET_STATE has not answered yet, or Clear just emptied the
  // view" — a real state this panel renders as its empty text. A tabData that HAS no securityFindings is
  // serializeTabData broken: `mergedSecurityFindings` returns an array on every path, so there is no run in
  // which the field is missing, and defaulting it to [] renders "nothing has been reported" for a document
  // whose findings were dropped in transit — the "safe" verdict §@S forbids, arrived at by a `||`.
  if (!tabData) { container.replaceChildren(); empty.style.display = "block"; return; }
  DCHECK(Array.isArray(tabData.securityFindings),
         "GET_STATE answered without a securityFindings array — serializeTabData builds one on every path "
         + "(lib/serialize.js -> mergedSecurityFindings), so its absence is that serializer broken and this "
         + "panel is about to report a page with dropped findings as a page with none");
  const findings = tabData.securityFindings;
  // A securitySink is one of TWO records (see the split below): a FIRED PoC — a concrete candidate driven
  // through the real code + branches + filters that BROKE OUT at the sink, self-verifying by replay — or a
  // PARKED search on a sink attacker input demonstrably reaches. Neither carries a verdict to compute: a
  // proven exploit states that it fired and which page policy blocks the vector (see _policyBlockers), and the
  // absence of either record is NOT "safe".
  /* THE FINGERPRINT IS OVER WHAT THE CARDS CLAIM, NOT OVER HOW MANY THERE ARE. It was
     `findings.length + ":" + secCount`, and every event this panel exists to show leaves BOTH numbers
     unchanged:
       - a PARKED search that finally SOLVES replaces one entry with another (`search`:"parked" becomes a
         `poc`), so the array is the same length and the panel kept rendering PARKED over a fire-verified
         working exploit until some unrelated sink appeared;
       - a `cspBlocks` or `trustedTypes` that arrives on a re-analysis (the policy is read from fetched headers
         and a `<meta>`, so it can land after the sink) flips a HIGH badge to POLICY-BLOCKED and moved neither
         count, so the panel went on badging a policy-dead vector HIGH — the same visible consequence as the
         recorded `cspBlocked` defect, reached through the cache in front of the fix instead of through the
         read;
       - `tried` alone is NOT the parked card's whole content, and while this key said it was, the four fields
         that carry the card's actual verdict could each move on their own with the fingerprint unchanged:
         `turns` rising from 0 is the moment "the WFQ has never scheduled this" becomes "it runs and does not
         get there", `reached` rising is "arrived", `fires` rising is "an executable program now exists", and a
         new entry in `payloads` is the one thing a reader can act on. A streamed partial that moves only those
         — which is exactly what a search making progress without seeding a new candidate looks like — landed
         on the early return below and never re-rendered. Same defect as the `cspBlocks` one above: the cache
         in front of the fix.
     SO THE KEY IS THE RECORD, AND IT IS NO LONGER A LIST OF NAMES. Every incident above is the same one — a
     field the card reads and the key does not — and the list was corrected five times, each time by adding
     the one name that had just gone wrong. That is a SECOND COPY of "what a card is computed from", kept by
     hand beside the cards themselves, and CLAUDE.md §Architecture names the failure exactly: a restated rule
     drifts, and the copy that drifts is the one nobody runs against reality. It had drifted again by the time
     this was written — `survived`, `survivedOf`, `survivedAt`, `survivedTo`, `escaped` and `survivedBy` are
     all read by _parkedProgress and NONE of them was in the key, so a search whose ratchet improved (a better
     run of the payload observed at a sink, moving no count) went on rendering the previous sentence, which is
     the sixth instance of the recorded defect standing in the fix for the fifth.
     A record is what the engine emitted, so stringifying it cannot omit a field the card reads: there is
     nothing left to keep in step. It is still not a change detector over rendered HTML — it is the INPUT the
     cards are a pure function of, which is the one thing that can be compared without restating them.
     THE COST IS A CACHE HIT AND NOT A CORRECTNESS PROPERTY. Fields that move on every engine report (`turns`,
     and now `substituted`/`sinkStrings`) were already in the key, so a search making progress already
     re-rendered; what changes is that a search making progress in a field nobody listed does too. A panel
     that re-renders more often is a cost; a panel showing a sentence the record has already refuted is the
     confident wrong instruction these cards exist to end. */
  const fpParts = [];
  for (let i = 0; i < findings.length; i++) {
    // lib/merge.js pushes `securitySinks: secSinks` straight from the analysis it has already DCHECKed is an
    // array, so an entry without one is that merge broken — not a source that reported no sinks (merge.js
    // does not create an entry at all in that case).
    DCHECK(Array.isArray(findings[i].securitySinks),
           "a securityFindings entry reached the popup with no securitySinks array — lib/merge.js only "
           + "creates an entry when it HAS sinks, so an entry without the array is that merge broken "
           + "(sourceUrl=" + findings[i].sourceUrl + ")");
    const sinks = findings[i].securitySinks;
    for (let j = 0; j < sinks.length; j++) {
      const s = sinks[j];
      // THE WHOLE RECORD, and JSON rather than a delimiter-joined string for the reason the field list used
      // to give about `poc` and `payloads`: those are attacker payloads and may hold any byte this file would
      // use as a separator, so a hand-rolled key is one the PAGE picks collisions in.
      // ABSENCE SURVIVES THE KEY, which the list could not manage without a per-field `=== undefined ? null`
      // and got wrong wherever it forgot one. `fires` absent (the eval class queues nothing) and `fires:0`
      // (arrived, nothing executable) are two statements the parked card renders differently, and so are
      // `witnessed` absent (a single-context class) and `witnessed:0`; JSON.stringify keeps an absent key
      // absent and a 0 as 0 with nothing to remember.
      // THE SOURCE URL IS NOT PART OF THE RECORD, so it is carried beside it: the same sink on two pages is
      // two cards, and the engine's record does not name the page it was observed on.
      fpParts.push([findings[i].sourceUrl, s]);
    }
  }
  const fp = JSON.stringify(fpParts);
  if (fp === _lastSecFp) return;
  _lastSecFp = fp;

  // The container is NOT cleared here. A contract DCHECK below throws where the engine's record does not
  // carry what a card claims, and clearing first would leave the panel EMPTY on that throw — an empty Vulns
  // panel reads as "nothing is here", which is the "safe" verdict solve.h forbids, arrived at by a crash
  // instead of by a claim. The clear happens where a replacement is ready (the early return, and the final
  // assignment), so a failed render leaves the LAST honest cards standing beside a loud console @WHY.

  // TWO STATES, NEVER ONE LIST. The engine reports every sink an attacker source REACHES, and a sink whose
  // breakout has not been solved carries "search":"parked" instead of a poc. Rendering both under one fired
  // heading would badge a parked search HIGH with an empty payload — a claim the engine never made. They are
  // separated here for the same reason the engine emits them apart: a fired PoC is proof, a parked search is
  // an open lead, and neither is a statement that the sink is safe.
  var allItems = [], parked = [];
  for (var fi = 0; fi < findings.length; fi++) {
    var f = findings[fi];
    var srcLabel = f.sourceUrl ? _shortUrl(f.sourceUrl) : "(unknown)";
    for (var si = 0; si < f.securitySinks.length; si++) {
      var it = f.securitySinks[si];
      // THE TWO SHAPES ARE ASSERTED ON THE LINE THAT TELLS THEM APART, because this is where the panel decides
      // which CLAIM it makes about a sink: a fired record gets a fact badge and a payload, a parked one gets
      // neither. `it && it.search === "parked"` guarded a null the DCHECK further down says cannot exist, and
      // the guard was not harmless — ANYTHING that is not exactly the string "parked" (a null element, a third
      // state, a record from some other producer) routed into the FIRED list, where a missing `poc` renders as
      // a HIGH XSS badge over an empty breakout input. solve_json_array emits EXACTLY ONE of `poc` and
      // `search`:"parked" per entry (solve.h states both shapes), so that is what is checked, once, here.
      DCHECK(it && typeof it === "object" && !Array.isArray(it),
             "a securitySinks element is not an object — solve_json_array emits one JSON object per detected "
             + "sink, so anything else is that serializer or the relay to this panel broken (sourceUrl="
             + f.sourceUrl + ")");
      DCHECK((typeof it.poc === "string") !== (it.search === "parked"),
             "an @S record is neither a fired PoC nor a parked search, or claims to be both — solve_json_array "
             + "emits exactly one of `poc` and `search`:\"parked\", and this is the line that decides whether "
             + "this sink is badged a working exploit or reported as an open search (sink=" + it.sink
             + " search=" + JSON.stringify(it.search) + ")");
      var e = { item: it, sourceUrl: f.sourceUrl, srcLabel: srcLabel, pageUrl: f.pageUrl };
      (it.search === "parked" ? parked : allItems).push(e);
    }
  }

  if (!allItems.length && !parked.length) { container.replaceChildren(); empty.style.display = "block"; return; }
  empty.style.display = "none";

  // THE HEADING IS A CLAIM TOO. "Working XSS PoCs" was written over a list that includes every breakout the
  // page's own CSP or Trusted-Types policy kills on real Chrome — §@S(a)'s "never a bare XSS", made by the
  // section title rather than by a card. What the engine proved about every entry in this list is exactly one
  // thing: the candidate BROKE OUT AND FIRED in the model. Whether it runs on the real page is the per-card
  // policy verdict, so the heading says the first and counts the second.
  var blockedCount = 0;
  for (var bi = 0; bi < allItems.length; bi++) if (_policyBlockers(allItems[bi].item).length) blockedCount++;
  var cards = [];
  if (allItems.length)
    cards.push(domElement("div", { class: "section-header" }, [
      "Breakouts the engine FIRED ", domElement("span", { class: "badge badge-status" }, [String(allItems.length)]),
      blockedCount
        ? [" ", domElement("span", { class: "badge badge-conditional", title: "the sink is REAL and the breakout fired " +
                                     "in the model, but the page's own policy kills the vector on real Chrome — " +
                                     "each needs a policy-permitted vector" }, [blockedCount + " policy-blocked"])]
        : [],
    ]));

  for (var i = 0; i < allItems.length; i++) {
    var entry = allItems[i];
    var item = entry.item;

    var srcLink = [_secSourceLink(entry)];
    if (entry.pageUrl && entry.pageUrl !== entry.sourceUrl)
      srcLink.push(" ", domElement("span", { class: "page-context", title: entry.pageUrl }, ["in " + _shortUrl(entry.pageUrl)]));

    // The card reads the record `solve_json_array` (engine/host/solver/solve.c) emits, in the two shapes whose
    // grammar engine/host/solver/solve.h states above solve_json_array's declaration: a fired sink carries `poc`
    // and `searched`, a parked search carries `search:"parked"` and its counts. Names solve.h writes unbracketed
    // are emitted unconditionally, so 0 is their load-bearing reading and absence is the relay broken. The
    // grammar is read there rather than copied here, because a copy of another file's contract is the one that
    // drifts. A bridge edge asserts this contract, so drift crashes where it is born instead of rendering less.
    DCHECK(item.sink && item.source && item.poc,
      "an @S record reached the popup without sink/source/poc — solve_json_array emits all three for a fired "
      + "sink, so a card is about to claim a working PoC it cannot show (sink=" + item.sink + " source="
      + item.source + ")");
    // AND WHAT THE SOLVE COST, asserted rather than defaulted for the reason every other field here is: a
    // fired record always has a search behind it (solve.c CHECKs the twin at the moment the PoC is stored), so
    // an absent `searched` is this relay broken and not a cheap solve. It is the only progress number that
    // survives success — the parked shape's four all disappear the instant a search fires.
    DCHECK(typeof item.searched === "number" && item.searched > 0,
      "a fire-verified @S record reached the popup without its search cost — solve_json_array writes "
      + "`searched` on every fired entry and a PoC exists only because at least one candidate ran, so a "
      + "missing or zero count is the relay rather than a solve that cost nothing (sink=" + item.sink
      + " searched=" + JSON.stringify(item.searched) + ")");
    DCHECK(_FIRES_ON[item.firesOn],
      "an @S record reached the popup with a firesOn this view has no sentence for (" + JSON.stringify(item.firesOn)
      + ") — the token vocabulary is solve.h's, one per sink class, and a PoC whose firing semantics cannot be "
      + "stated is a payload the reader cannot reproduce (sink=" + item.sink + ")");

    // NO `|| "?"` BESIDE AN ASSERTED FIELD. The DCHECK above states that sink/source/poc are all present on a
    // fired record; a placeholder beside it is the release-build behaviour of a contract that has already
    // been declared, and it is what lets a drifted record render a card that looks complete.
    var srcRow = domElement("div", { class: "card-value", title: "the attacker-controlled source whose bytes reach this sink" },
                            ["source: ", domElement("code", {}, [item.source])]);
    var pocRow = domElement("div", { class: "card-poc" }, [
      domElement("span", { class: "poc-lbl" }, ["breakout input"]), " ",
      domElement("code", { class: "poc-payload" }, [item.poc]),
    ]);

    // §@S(d): EVERY PoC CARRIES ITS REPRODUCTION ENVELOPE — what makes it fire, whether it is stored, and the
    // CSP/Trusted-Types state it needs — because a payload without those is not reproducible by the person
    // reading it. Every clause below is now a POSITIVE engine statement, and so is every ABSENCE: no
    // `cspBlocks` means policy_allows said yes, no `trustedTypes` means no TT requirement reaches this sink,
    // and no `delivery` means the source declared none (server-injected page state the attacker writes
    // directly) rather than one the engine forgot. The one thing this card must never do is fill a silence
    // with a plausible default — that is how it used to badge every finding HIGH.
    var blockers = _policyBlockers(item);
    var policyClause = blockers.length
      ? [domElement("strong", {}, ["the page's own policy blocks this vector"]), " — ",
         blockers.map(function (b, bj) {
           return [bj === 0 ? "" : " · and ", b.what === "CSP"
             ? ["CSP ", domElement("code", {}, [String(b.detail)])]
             : ["Trusted Types: the document requires a trusted type for the ", domElement("code", {}, [String(b.detail)]),
                " sink group, so the assignment throws before the payload is ever parsed unless a policy " +
                "stringifies it"]];
         })]
      : "the page CSP permits this vector, and no Trusted-Types requirement reaches this sink";
    var encClause = _encodeSentence(item);
    var envRow = domElement("div", { class: "card-dims" }, [
      "reproduction envelope: ",
      domElement("strong", {}, [_FIRES_ON[item.firesOn]
          || ("the engine reports this vector as `" + item.firesOn + "`, which this view has no sentence for")]),
      " · ", policyClause,
      " · " + _deliverySentence(item),
      item.acts ? [" · ", domElement("strong", {}, ["needs the victim's interaction"]), ": " + _actsSentence(item.acts)]
                : [],
      encClause.length ? [" · ", encClause] : [],
      // THE COST, because a reader deciding how much to trust a finding wants to know whether the tool found
      // it or stumbled on it. One candidate run is the first written-down vector firing; a larger number is a
      // context probe, a derivation and that many re-runs of the page — which is the work no other tool does.
      " · " + (item.searched === 1
          ? "solved on the first candidate run"
          : "solved after " + item.searched + " candidate runs of the real page"),
    ]);

    // ENGINE AGREEMENT verify: run the engine's EXACT poc against the REAL page in a sandboxed attacker
    // window; the sink firing the witness post is ground truth. WHETHER the delivery can be PERFORMED is
    // decided by the layer that performs it (startExploitProbe -> buildLiveDelivery), never re-decided
    // here. The old second predicate asked `/\{(hash|search|pm)\}/` of a record whose source reads
    // `location.hash`, so it was false for every finding and the card printed a reason ("needs a
    // client-deliverable source") that was not the real one. One decision, in the layer that owns it; its
    // own `pocWhy` is what the card reports when the mechanism cannot be performed.
    // The probe carries the engine's DECLARATION (`delivery` + `deliveryPrefix`) and no host-side source
    // taxonomy: `srcpath` and `gatefields` used to be sent here and the engine emits neither — they were
    // inputs to the deleted `{pm}` field-path builder, so they were `undefined` on every probe ever sent.
    // THE PROBE CARRIES ABSENCE AS ABSENCE. `item.delivery || ""` turned "the engine declared no delivery for
    // this source" into an empty string, which buildLiveDelivery then re-reads as the same thing through its
    // own `!delivery` — a round trip that works only because both ends happen to agree that "" is falsy. An
    // engine field the record legitimately omits is omitted here too, so the receiver's DCHECKs see the
    // record's real shape rather than this view's normalisation of it.
    var key = _findingKey(entry);
    var verifyRow;
    if (entry.pageUrl) {
      var probeObj = { poc: item.poc, source: item.source, sinkName: item.sink,
                       sourceUrl: entry.sourceUrl, pageUrl: entry.pageUrl, findingId: key };
      if (item.delivery)       probeObj.delivery = item.delivery;
      if (item.deliveryPrefix) probeObj.deliveryPrefix = item.deliveryPrefix;
      if (item.precondition)   probeObj.precondition = item.precondition;
      if (item.cspBlocks)      probeObj.cspBlocks = item.cspBlocks;
      if (item.trustedTypes)   probeObj.trustedTypes = item.trustedTypes;
      /* Whose identity the delivery needs: solve.h's `principalDemand` (`none`/`unforgeable`, with its
         `principalPins`), and for a message act the `origin` the fire composed and who holds it, in `acts`.
         An absent verdict is carried as absent: solve.h says it is never read as `none`, which would deliver
         with an opaque identity to a page that gates on origin. */
      if (item.principalDemand) probeObj.principalDemand = item.principalDemand;
      if (item.principalPins)   probeObj.principalPins = item.principalPins;
      if (item.acts)            probeObj.acts = item.acts;
      // The engine's attack (the address it opens, every address source already placed), and the other sources
      // the fired path pinned, which the delivery refuses where the attack does not state them yet.
      if (item.attack)          probeObj.attack = item.attack;
      if (item.pinnedSources)   probeObj.pinnedSources = item.pinnedSources;
      // The finding's recipe, by its digest: the session fires it under a marker of its own before delivering.
      if (item.recipeDigest)    probeObj.recipeDigest = item.recipeDigest;
      // What proves the fire (solve.c's `firesOn`): a request-class finding's proof is its request leaving.
      probeObj.firesOn = item.firesOn;
      var probe = JSON.stringify(probeObj);
      var verifyBtn = domElement("button", { class: "verify-btn", "data-probe": probe, "data-key": key },
                                 ["Verify in real Chrome"]);
      verifyBtn.addEventListener("click", function (ev) { _handleVerify(ev.currentTarget); });
      verifyRow = domElement("div", { class: "verify-row" }, [
        verifyBtn,
        domElement("span", { class: "verify-hint" }, [
          "opens the real page from an attacker page with the engine’s EXACT payload, under the page’s real " +
          "CSP/Trusted-Types. The payload posts a marker back to the attacker page when it runs; a post from the " +
          "delivered origin means the payload’s code RAN there — what a fired sink produces, and what the model " +
          "predicts. Nothing runs in the page for it, and any steps the PoC needs are yours to perform."]),
        domElement("div", { class: "verify-result", "data-key": key }),
      ]);
    } else {
      verifyRow = domElement("div", { class: "verify-na" }, ["no page url recorded for this finding — live verify " +
                                                              "delivers the payload to the page the sink was observed on"]);
    }

    // The badge states computed facts and never a rank: a precondition, the page policies that block this
    // vector (_policyBlockers reads both the engine emits), or that it fired with neither.
    var factBadge = item.precondition
      ? domElement("span", { class: "badge badge-conditional",
                             title: "fired in the model, but " + _deliverySentence(item) },
                   ["PRECONDITION · " + item.precondition])
      : blockers.length
      ? domElement("span", { class: "badge badge-conditional",
                             title: "broke out and fired in the model, but the page's own policy (" +
                                    _blockerNames(blockers) + ") kills THIS vector on real Chrome — the sink is " +
                                    "REAL and needs a policy-permitted vector" },
                   ["POLICY-BLOCKED · " + _blockerNames(blockers)])
      : domElement("span", { class: "badge badge-fired",
                             title: "broke out and fired in the model with no precondition, and the page's own " +
                                    "policy (CSP, Trusted Types) does not block this vector" },
                   ["FIRED · NO POLICY BLOCK"]);
    cards.push(domElement("div", { class: "card", "data-finding-key": key }, [
      domElement("div", { class: "card-label" }, [
        domElement("span", { class: "badge badge-xss" }, [item.precondition ? "Sink reached" : "XSS PoC"]), " ",
        factBadge, " ", item.sink,
      ]),
      srcRow, pocRow, envRow,
      domElement("div", { class: "card-meta" }, srcLink),
      verifyRow,
    ]));
  }

  // PARKED SEARCHES — reached, searched this far, not broken out of YET. Shown because the alternative is
  // silence, and silence reads as "nothing is here" for a sink attacker input demonstrably reaches. The card
  // states what constrained the search — the bytes the source's own component percent-encodes — which is the
  // fact that tells a reader what would change the answer (an app that decodes its fragment breaks out with a
  // candidate that is parked here). It is deliberately not a severity: there is no verdict to render.
  if (parked.length) {
    cards.push(domElement("div", { class: "section-header" },
                          ["Reached, search parked ", domElement("span", { class: "badge badge-status" }, [String(parked.length)])]));
    for (var pi = 0; pi < parked.length; pi++) {
      var pe = parked[pi], pit = pe.item;
      // THE FOUR PROGRESS FIELDS ARE ASSERTED BESIDE `tried`, BECAUSE THE CARD'S SENTENCE IS COMPUTED FROM ALL
      // FIVE. solve_json_array writes `reached`, `turns` and `payloads` UNCONDITIONALLY on the parked shape, so
      // an absent one is that serializer or the relay broken — and a default there would print a confident
      // "the scheduler has never given this search a turn" about a search that has run 900 of them, which is
      // the opposite instruction to the reader. `fires` is the one that is legitimately absent and is read as
      // the positive statement it is (see _parkedProgress); asserted only for its TYPE, so a name that arrives
      // as something other than a count still crashes here rather than rendering as one.
      DCHECK(pit.sink && pit.source && typeof pit.tried === "number",
        "a parked @S record reached the popup without sink/source/tried — solve_json_array emits all three, "
        + "and without `tried` the card would say '0 breakouts run' about a search that has run (sink="
        + pit.sink + " source=" + pit.source + ")");
      // …AND `resumed` BESIDE IT, BECAUSE IT IS THE OTHER TERM OF `tried` AND WITHOUT IT THE ARITHMETIC solve.h
      // STATES CANNOT BE PERFORMED. `tried` is the entries not marked `withdrawn` PLUS the candidates the
      // engine rebuilt out of the cold tier, whose bytes ride the resumed FLOW and are in no row of `payloads`
      // at all. A reader given only the first term reads `tried:6` beside an empty list identically as a
      // cross-session search whose every run came back from a park document and as a producer that dropped a
      // field — and a `|| 0` here would pick the second, which is the confident wrong direction: it would
      // license every probes-only and every survivedBy implication below over a search whose furthest run has
      // no column at all. Emitted UNCONDITIONALLY and 0 is the load-bearing value (every run is a row here),
      // so there is no absent form to read positively.
      DCHECK(typeof pit.resumed === "number" && pit.resumed >= 0 && pit.resumed <= pit.tried,
        "a parked @S record reached the popup without its cold-resumed run count, or with more resumed runs "
        + "than runs — solve_json_array emits `resumed` on every parked entry and it is a subset of `tried` by "
        + "construction (solve_resume_candidate raises both together), so this card is about to read the "
        + "columns below as a complete account of what this search has run when it is not (sink=" + pit.sink
        + " tried=" + JSON.stringify(pit.tried) + " resumed=" + JSON.stringify(pit.resumed) + ")");
      // …AND `resumedWithdrawn` BESIDE BOTH, WHICH IS THE THIRD TERM AND THE ONE NEITHER OF THEM CAN EXPRESS.
      // solve_resume_candidate refuses a stored record whose payload this build's carrier rules contradict, and
      // solve.h states that NEITHER `tried` NOR `resumed` moves for it — both count candidate RUNS and a
      // withdrawn record has none. So a `|| 0` here is the confident wrong direction exactly as it is one
      // assert up: it would print "seeded and queued and NOTHING has run yet, so this is a scheduling state and
      // not a search that failed" over a search whose every stored candidate this build positively refused,
      // which is the opposite instruction — nothing is queued and no turn is coming.
      // ASSERTED FOR TYPE AND SIGN AND FOR NO RELATION, DELIBERATELY. `resumed <= tried` is asserted above
      // because the producer raises those two together; this one is DISJOINT from both by the producer's own
      // statement, so there is no relation here to check and inventing one — `resumedWithdrawn <= tried` is the
      // one that reads naturally — would abort on a correct record the moment a session's only parked
      // candidates were the refused ones, which is precisely the state the field exists to report. Emitted
      // UNCONDITIONALLY on the parked shape (solve.h's grammar carries it unbracketed), so 0 is the
      // load-bearing value and absence is that serializer or the relay broken rather than a statement.
      DCHECK(typeof pit.resumedWithdrawn === "number" && pit.resumedWithdrawn >= 0,
        "a parked @S record reached the popup without its withdrawn-at-the-door count — solve_json_array emits "
        + "`resumedWithdrawn` on every parked entry, and without it a search whose every stored candidate this "
        + "build refused reports tried:0,resumed:0,turns:0 byte-identically to a search nothing was ever "
        + "parked for, so this card is about to call a narrowed delivery table a scheduling state (sink="
        + pit.sink + " source=" + pit.source + " tried=" + JSON.stringify(pit.tried)
        + " resumedWithdrawn=" + JSON.stringify(pit.resumedWithdrawn) + ")");
      DCHECK(typeof pit.reached === "number" && typeof pit.turns === "number" && Array.isArray(pit.payloads),
        "a parked @S record reached the popup without reached/turns/payloads — solve_json_array emits all "
        + "three on every parked entry, so absence is that serializer or the relay to this panel broken, and "
        + "the card is about to state WHICH question this search is stuck on out of numbers it does not have "
        + "(sink=" + pit.sink + " source=" + pit.source + " reached=" + JSON.stringify(pit.reached)
        + " turns=" + JSON.stringify(pit.turns) + ")");
      // THE TWO OBSERVATION COUNTS ARE ASSERTED BESIDE THEM, AND THE IMPLICATIONS BETWEEN THEM ARE THE POINT.
      // `substituted` and `sinkStrings` are what split `turns:N,reached:0,survived:0` into the three opposite
      // instructions it was giving at once (solve.h), so a DEFAULT here is the worst possible failure of this
      // card: `substituted || 0` would print "a gate in front of the source read is turning these flows away"
      // — a confident, specific, wrong instruction — about a search whose bytes reached a sink four hundred
      // times. Presence is asserted because solve_json_array writes both UNCONDITIONALLY on the parked shape:
      // 0 is the load-bearing reading of each, so neither has an absent form to read positively.
      // THE ORDER IS THE ASSERTION AND NOT ONLY THE TYPES. The three counts are nested observations of one
      // run — bytes enter the program, then a sink is handed a string, then a run of those bytes is found in
      // it — so `sinkStrings > 0` implies `substituted > 0` and `survived > 0` implies `sinkStrings > 0`.
      // solve.c asserts the first at both of its sink entries, at the origin; asserted again here because a
      // relay that drops or reorders a field produces exactly a violated implication, and this card states
      // WHICH question the search is stuck on out of the three numbers together.
      DCHECK(typeof pit.substituted === "number" && typeof pit.sinkStrings === "number"
             && pit.substituted >= 0 && pit.sinkStrings >= 0,
        "a parked @S record reached the popup without substituted/sinkStrings — solve_json_array emits both "
        + "unconditionally on every parked entry and 0 is the load-bearing reading of each, so absence is "
        + "that serializer or the relay broken, and the card is about to name a gate in front of the source "
        + "read out of a number it does not have (sink=" + pit.sink + " source=" + pit.source
        + " substituted=" + JSON.stringify(pit.substituted) + " sinkStrings=" + JSON.stringify(pit.sinkStrings)
        + ")");
      // …AND THE RUNG BENEATH THEM, WHICH IS THE ONE FIELD ON THIS RECORD OBSERVED IN FRONT OF THE SOURCE READ.
      // `runwayPerMille` splits `substituted:0` — itself a positive statement that these runs ended before
      // their own source read — into a replay turned back at its FIRST ARM and a replay that consumed its whole
      // recorded path, which take opposite work. A default here would pick the first and print "the replay is
      // being turned back at its first arm" over a candidate that walked all of it.
      // THE RANGE IS THE PRODUCER'S OWN AND IS NOT RESTATED FROM ANYTHING. solve.c's observe_runway asserts
      // `cand_replay` in [0,1] at its own site and publishes `(int)(cand_replay * 1000.0 + 0.5)`, so [0,1000]
      // is the domain that computation can produce and nothing narrower is this file's to claim. No relation to
      // `turns` is asserted: observe_runway is called from solve_flow_end as well as from the switch-in, so a
      // candidate flow that ended without ever being switched in can legitimately carry a reading over
      // `turns:0`, and an assert tying the two would fire on it.
      DCHECK(typeof pit.runwayPerMille === "number" && pit.runwayPerMille >= 0
             && pit.runwayPerMille <= 1000,
        "a parked @S record reached the popup without its runway reading, or with one outside the fraction "
        + "solve.c can publish — observe_runway asserts cand_replay in [0,1] and emits thousandths of it, so a "
        + "value outside [0,1000] is the ladder's bottom rung carrying something other than a fraction, and "
        + "this card is about to name WHICH question a search is stuck on out of a number that is not one "
        + "(sink=" + pit.sink + " source=" + pit.source + " substituted=" + JSON.stringify(pit.substituted)
        + " runwayPerMille=" + JSON.stringify(pit.runwayPerMille) + ")");
      // …AND THE THREE NAMES THAT MAKE THAT ZERO READABLE, ASSERTED UNCONDITIONALLY BECAUSE THE PRODUCER WRITES
      // THEM UNCONDITIONALLY. solve_json_array emits `runwayArms` immediately beside `runwayPerMille` and
      // `runwayWalked`/`runwayOf` immediately beside that, on every parked entry and never on a fired one, so 0
      // is the load-bearing reading of each and an ABSENCE is the relay broken. That is the opposite of
      // `deliveryProbed` two blocks up, which the producer writes only where the search holds a delivery probe
      // and which is therefore guarded on presence — the difference is the producer's, not this card's caution.
      // NO DEFAULT, AND THE COST OF ONE IS SPECIFIC RATHER THAN STYLISTIC. The branch below reads `runwayArms`
      // to decide between "this search was never offered a path" and "a path was offered and not walked", which
      // take opposite work; `item.runwayArms || 0` would answer the FIRST for a record whose relay dropped the
      // field, and the card would then send a reader to the detection for a search whose gate is the problem.
      // THE RANGES ARE THE PRODUCER'S OWN AND NOTHING NARROWER IS CLAIMED HERE. `runwayArms` is
      // `reinject_len`, which add_pending asserts is a slot count in [0, 0x7fffffff]; `runwayWalked`/`runwayOf`
      // are `replay_arms`/`replay_of`, which observe_runway asserts non-negative, bounded by 0x3fffffff and
      // ordered `arms <= of` at its own site — and which it assigns as a PAIR, so the ordering is an invariant
      // of the record and not of one sample. It is re-asserted here for the reason the `sourceDelivers` pair is:
      // a relay that drops or reorders a field produces precisely a violated implication.
      // NO RELATION TO `runwayPerMille` IS ASSERTED, AND THAT IS THE PRODUCER'S STATEMENT RATHER THAN A GAP.
      // solve.h says the three reconcile BELOW the delivery — `runwayPerMille == round(runwayWalked/runwayOf*
      // 1000)` — and PART past it, because the thousandths carry flow_observe_rung's pin (a policy, "BY
      // DEFINITION AND NOT BY OBSERVATION") and the pair is only ever an observation. An assert tying them
      // would fire on every saturated record. NO RELATION TO `runwayArms` EITHER: solve.h is explicit that
      // `runwayOf` is `dec_total()` at the sample and is NOT the frozen path, which an arm forked off a
      // candidate can exceed by the slots its own fork appended.
      DCHECK(typeof pit.runwayArms === "number" && pit.runwayArms >= 0
             && pit.runwayArms === Math.floor(pit.runwayArms),
        "a parked @S record reached the popup without its recorded-path ARM COUNT, or with one that is not a "
        + "count — add_pending stores `reinject_len` at the freeze and asserts it is a slot count, and this "
        + "card is about to tell the reader whether to hunt the DETECTION or the replay's first gate out of "
        + "that number, which are opposite work (sink=" + pit.sink + " source=" + pit.source
        + " runwayPerMille=" + JSON.stringify(pit.runwayPerMille)
        + " runwayArms=" + JSON.stringify(pit.runwayArms) + ")");
      DCHECK(typeof pit.runwayWalked === "number" && typeof pit.runwayOf === "number"
             && pit.runwayWalked >= 0 && pit.runwayOf >= 0
             && pit.runwayWalked === Math.floor(pit.runwayWalked)
             && pit.runwayOf === Math.floor(pit.runwayOf)
             && pit.runwayWalked <= pit.runwayOf,
        "a parked @S record reached the popup without the two halves of its best replay position, or with a "
        + "position past its own denominator — observe_runway asserts `cand_replay_arms <= cand_replay_of` at "
        + "the sample and adopts the two TOGETHER, so a pair that fails it was assembled from two different "
        + "samples by the relay, and the card is about to separate a rounded reading from a replay that took "
        + "no arm using numbers that are not one measurement (sink=" + pit.sink + " source=" + pit.source
        + " runwayWalked=" + JSON.stringify(pit.runwayWalked)
        + " runwayOf=" + JSON.stringify(pit.runwayOf) + ")");
      DCHECK((pit.sinkStrings === 0 || pit.substituted > 0) && (pit.reached === 0 || pit.substituted > 0),
        "a parked @S record reports a sink observation or an arrival over a search that has never recorded a "
        + "substitution — bytes enter the program before any sink can be handed a string carrying them, and "
        + "solve.c asserts the same at both of its sink entries, so this pair was measured on two different "
        + "searches (sink=" + pit.sink + " substituted=" + pit.substituted + " sinkStrings=" + pit.sinkStrings
        + " reached=" + pit.reached + ")");
      // THE DELIVERY PROBE'S ARRIVAL COUNT IS ASSERTED ON PRESENCE AND NEVER FOR IT, WHICH IS THE OPPOSITE OF
      // THE PAIR ABOVE AND FOR A REASON THAT IS ABOUT THE PRODUCER RATHER THAN ABOUT CAUTION. `substituted`
      // and `sinkStrings` are written UNCONDITIONALLY, so 0 is their load-bearing reading and absence is the
      // relay broken. `deliveryProbed` is written only where the search HOLDS a delivery probe
      // (cand_has_delivery_probe, solve.c) — a single-context class states its vectors at detection and runs
      // none — so its absence is a POSITIVE statement and demanding it would abort on a correct record. That
      // is §A-FIELD-A-CONSUMER-DEFAULTS' other half: a field the producer may legitimately omit gets a
      // presence TEST, and only its TYPE is asserted.
      // IT ALSO CANNOT FIRE AGAINST THE SHIPPED ENGINE, AND THAT IS CHECKED RATHER THAN HOPED. The trusted
      // zone's JS is interpreted from the tree and deploys on WRITE while the engine's C is live only after a
      // build, so an assert added here runs first against a wasm that predates its producer. Measured by
      // CONTENT, not by timestamp: `deliveryProbed` occurs ZERO times in extension/lib/qjs/qjs.wasm and
      // `sourceDelivers` occurs once, so today this field is always absent and every clause below is guarded
      // behind its presence. The assert is therefore inert on the current engine and live on the next one.
      if (typeof pit.deliveryProbed !== "undefined") {
        DCHECK(typeof pit.deliveryProbed === "number" && pit.deliveryProbed >= 0
               && pit.deliveryProbed === Math.floor(pit.deliveryProbed),
          "a parked @S record carries a `deliveryProbed` that is not a non-negative whole count — it is the "
          + "number of times this search's delivery probe REACHED a sink (solve.c increments it at the "
          + "arrival, before a single token is looked for), so a non-count here is the serializer or the "
          + "relay broken and the card is about to tell the reader a page ate an instrument that never ran "
          + "(sink=" + pit.sink + " source=" + pit.source + " deliveryProbed="
          + JSON.stringify(pit.deliveryProbed) + ")");
        // AND THE MONOTONE LINK BETWEEN THE TWO, WHICH IS THE ONLY THING THAT MAKES THE ABSENCE READABLE.
        // `sourceDelivers` is gated on `deliv_seen`, raised per TOKEN FOUND, and a token can only be found in
        // a string whose ARRIVAL was already counted — so a measured delivery set standing over
        // `deliveryProbed:0` is a byte learned with no run behind it. solve.c asserts exactly this at the
        // producer (`!deliv_seen || deliv_runs > 0`); it is asserted again here because a relay that drops or
        // reorders a field produces precisely a violated implication, and this card now reads the two
        // together to decide which of the three facts an absent `sourceDelivers` is.
        DCHECK(typeof pit.sourceDelivers !== "string" || pit.deliveryProbed > 0,
          "a parked @S record reports a MEASURED delivery set over a delivery probe that has never reached a "
          + "sink — `sourceDelivers` is the subset of the declared bytes a RUN saw arrive and its gate is "
          + "raised per token found, so this pair was measured on two different searches or the relay "
          + "reordered them (sink=" + pit.sink + " source=" + pit.source + " sourceDelivers="
          + JSON.stringify(pit.sourceDelivers) + " deliveryProbed=" + pit.deliveryProbed + ")");
      }
      // THE TWO MIDDLE RUNGS ARE ASSERTED LIKE THE OTHERS AND FOR THE SAME REASON. solve_json_array writes
      // `survived`, `survivedOf` and `escaped` unconditionally on the parked shape, and 0 is a real value each
      // of them must be able to say — so an `|| 0` here would turn "this relay dropped the field" into "the
      // page's filter ate everything", which is the confident-wrong-instruction failure this card exists to
      // end. `survivedOf:0` beside `survived:0` is one statement said once (no observation recorded), never a
      // length the engine failed to write, which is why the pair is asserted together rather than separately.
      DCHECK(typeof pit.survived === "number" && typeof pit.survivedOf === "number"
             && typeof pit.escaped === "number" && pit.survived <= pit.survivedOf,
        "a parked @S record reached the popup without survived/survivedOf/escaped, or with a surviving run "
        + "longer than the candidate it survived out of — solve_json_array emits all three on every parked "
        + "entry and the run is a substring of the candidate by construction, so the card is about to state "
        + "WHICH question this search is stuck on out of numbers that are not measurements (sink=" + pit.sink
        + " survived=" + JSON.stringify(pit.survived) + " survivedOf=" + JSON.stringify(pit.survivedOf)
        + " escaped=" + JSON.stringify(pit.escaped) + ")");
      // …AND THE LAST LEG OF THE NESTING, ASKED HERE BECAUSE `survived` IS ONLY NOW KNOWN TO BE A NUMBER. A
      // surviving run is found IN a string a code-execution sink was handed, so a run recorded over
      // `sinkStrings:0` is the ratchet and its observation counter having been measured on different searches
      // — and it is the one direction that would make the card read the page's own text as the candidate's.
      DCHECK(pit.survived === 0 || pit.sinkStrings > 0,
        "a parked @S record reports a surviving run for a search no code-execution sink has ever been "
        + "observed to run under — the run is measured IN the string a sink was handed and the counter is "
        + "raised at the same entry, above the improvement test, so a run without one means the ratchet and "
        + "its observation count came apart (sink=" + pit.sink + " survived=" + pit.survived
        + " sinkStrings=" + pit.sinkStrings + ")");
      // …AND WHERE THAT RUN IS, WHICH IS THE HALF THE PAIR ABOVE CANNOT STATE. solve.c emits `survivedAt` and
      // `survivedTo` exactly when a run has been recorded and omits BOTH when it has not, because 0 is a real
      // and common offset — so their presence is the biconditional asserted here rather than a `!== undefined`
      // read per field, which would let a relay that dropped one of them render a segment out of the other.
      // `survivedAt` is the offset into the CANDIDATE, so it plus the run is bounded by `survivedOf` for the
      // same reason `survived <= survivedOf` is: the run is a substring of its own candidate by construction,
      // and a card that states WHICH segment died out of numbers that do not fit inside the candidate states
      // it about bytes no candidate ever carried.
      DCHECK((pit.survived > 0) === (typeof pit.survivedAt === "number")
             && (typeof pit.survivedAt === "number") === (typeof pit.survivedTo === "number")
             && (pit.survived === 0 || (pit.survivedAt >= 0 && pit.survivedTo >= 0
                                        && pit.survivedAt + pit.survived <= pit.survivedOf)),
        "a parked @S record carries a surviving run without the offsets that say WHERE it is, carries offsets "
        + "for a run it never recorded, or names a segment that does not fit inside the candidate it measured "
        + "— solve.c writes the pair in the same ratchet branch as the run and omits both when there is none, "
        + "so any of those means the card is about to state which segment the page ate out of a position "
        + "measured against some other string (sink=" + pit.sink + " survived=" + JSON.stringify(pit.survived)
        + " survivedOf=" + JSON.stringify(pit.survivedOf) + " survivedAt=" + JSON.stringify(pit.survivedAt)
        + " survivedTo=" + JSON.stringify(pit.survivedTo) + ")");
      // AND THE IMPLICATIONS BETWEEN THE FOUR RUNGS, which are the only thing that can say the four numbers
      // are about the same search rather than four counters that happen to travel together. An escape is
      // observed on a string a breakout ARRIVED in (solve.c asserts the same at its origin); and for a class
      // that queues a fire, every escape is recorded in the same block that queues one, so an escape with no
      // queued program is those two blocks having come apart.
      DCHECK(pit.escaped === 0 || pit.reached > 0,
        "a parked @S record claims a breakout reached an executable position at a sink its bytes never "
        + "arrived at — arrival and escape are read off the SAME string, so this pair was measured on two "
        + "(sink=" + pit.sink + " reached=" + pit.reached + " escaped=" + pit.escaped + ")");
      DCHECK(pit.escaped === 0 || pit.fires === undefined || pit.fires > 0,
        "a parked @S record claims an escape for a sink class that queues its fire, while nothing was ever "
        + "queued — for those classes the escape is observed in the same block that queues the program, so "
        + "one without the other means solve.c's fire oracle and its escape rung came apart (sink=" + pit.sink
        + " escaped=" + pit.escaped + " fires=" + JSON.stringify(pit.fires) + ")");
      // `survivedBy` IS ASSERTED AGAINST `payloads`, BECAUSE THE TWO ARE ONE FACT READ BY INDEX. A card that
      // lines up a run with the wrong payload states that the page ate a candidate it never ran, which is a
      // confident wrong instruction rather than a missing one — so the LENGTHS are the assertion, not the
      // presence. Each entry is bounded by the byte length of the payload it belongs to for the same reason
      // `survived <= survivedOf` is asserted above: a run is a substring of its own candidate by construction.
      DCHECK(Array.isArray(pit.survivedBy) && pit.survivedBy.length === pit.payloads.length,
        "a parked @S record's per-candidate survival does not line up with its payload list — solve_json_array "
        + "writes the two in one order and the card reads them by index, so a mismatch would attribute a "
        + "surviving run to a candidate that did not produce it (sink=" + pit.sink + " payloads="
        + pit.payloads.length + " survivedBy=" + JSON.stringify(pit.survivedBy) + ")");
      DCHECK(pit.survivedBy.every(function (n, i) {
               return typeof n === "number" && n >= 0 && n <= pit.payloads[i].length;
             }),
        "a parked @S record reports a candidate surviving more bytes than that candidate has — the run is a "
        + "substring of its own payload, so this column was measured against a different string (sink="
        + pit.sink + " survivedBy=" + JSON.stringify(pit.survivedBy) + ")");
      // AND `withdrawn` IS THE THIRD COLUMN OF THAT SAME TABLE, asserted for the reason the second one is: it
      // is read by index beside the other two, and a zero in `survivedBy` means opposite things depending on
      // it. A candidate marked here was never SENT — the search's measured delivery table contradicted its
      // bytes after it was constructed — so reporting it as one that ran and was never seen tells the reader
      // to wait for a traversal that is never going to happen. Presence is asserted rather than defaulted:
      // solve_json_array writes the column unconditionally on every parked entry, so an absent one is the
      // relay dropping a field and not an engine that had nothing to say.
      DCHECK(Array.isArray(pit.withdrawn) && pit.withdrawn.length === pit.payloads.length,
        "a parked @S record's per-candidate withdrawal column does not line up with its payload list — "
        + "solve_json_array writes payloads, survivedBy and withdrawn in one order and the card reads all "
        + "three by index, so a mismatch reports a candidate the search declined to send as one that ran and "
        + "travelled nowhere (sink=" + pit.sink + " payloads=" + pit.payloads.length + " withdrawn="
        + JSON.stringify(pit.withdrawn) + ")");
      // `probes` IS ASSERTED AGAINST `payloads` FOR THE SAME REASON `survivedBy` IS: the two are one fact, and
      // the card's FIRST sentence is now computed from the pair. solve_json_array writes it unconditionally
      // and 0 is a real value (a single-context class has no probe), so a `|| 0` here would turn "the relay
      // dropped the field" into "every entry is an attack" — which is precisely the confident wrong
      // instruction this card exists to end, in the direction that manufactures a search that never happened.
      // A count above the list length is the producer's own cursor and the list having come apart.
      DCHECK(typeof pit.probes === "number" && pit.probes >= 0 && pit.probes <= pit.payloads.length,
        "a parked @S record reached the popup without its probe count, or with more probes than payloads — "
        + "solve_json_array emits `probes` on every parked entry and the probes are the LEADING entries of the "
        + "list, so the card is about to state whether this search ever constructed an escape out of a number "
        + "it does not have (sink=" + pit.sink + " probes=" + JSON.stringify(pit.probes)
        + " payloads=" + pit.payloads.length + ")");
      // AND THE IMPLICATION THAT TIES IT TO THE ARRIVAL RUNG. A probe carries no marker by construction, so a
      // search holding nothing but probes cannot have had a breakout ARRIVE — `reached` is raised only where
      // a marker-carrying candidate is seen at the sink. The pair disagreeing means the probe cursor and the
      // arrival counter were measured on different searches.
      // …AND THE IMPLICATION IS ABOUT THE RUNS, NOT ABOUT THE LIST, WHICH IS THE QUANTIFIER IT WAS MISSING. It
      // holds exactly while every run this search has had is a ROW in `payloads`, and §@S has one run that is
      // legitimately not: a candidate rebuilt out of the cold tier carries its payload on the resumed FLOW, so
      // its marker-carrying bytes really can arrive at a sink whose whole visible list is probes. The engine's
      // own arrival assert made the same unquantified claim and ABORTED the process on it — the first time a
      // parked candidate ever came back and reached its sink, which is the one run the whole cross-session
      // machinery exists to produce. `resumed` is the producer stating the excuse; inferring it here from
      // `tried` against `payloads` and `withdrawn` would be this view re-deriving a producer fact it cannot
      // check, which is the drift these cards exist to end.
      DCHECK(!(pit.payloads.length && pit.payloads.length === pit.probes)
             || pit.reached === 0 || pit.resumed > 0,
        "a parked @S record reports a breakout ARRIVING at a sink while every candidate it has run is an inert "
        + "probe and none of its runs came back from a previous session — a probe carries no marker by "
        + "construction and a resumed candidate's payload is the only marker-carrying bytes with no row in "
        + "`payloads`, so with neither of those nothing this search ran could have raised `reached` (sink="
        + pit.sink + " reached=" + pit.reached + " probes=" + pit.probes
        + " payloads=" + pit.payloads.length + " resumed=" + pit.resumed + ")");
      // `witnessed` IS ASSERTED AS A BICONDITIONAL WITH `probes`, BECAUSE ITS ABSENCE AND ITS ZERO ARE THE TWO
      // FACTS THE CARD NOW SPLITS ON AND A `=== 0` CANNOT TELL THEM APART. solve_json_array emits the field
      // only for a class whose `derive` column is set, and solve_init asserts the exclusive-or that makes that
      // the same classes as the ones with probes (a class either states written-down vectors or derives, never
      // both), while add_pending always pushes the context probe for a deriving class — so `probes > 0` and
      // `witnessed` present are one fact stated twice, and a record where they disagree is a report about two
      // different sink classes. WITHOUT THIS the `item.witnessed === 0` branch would be FALSE for a dropped
      // field and the card would fall through to "answered by a decode, or by another source" about a search
      // whose probe has not arrived — the confident wrong instruction, reached through a missing field
      // instead of through a `||`.
      DCHECK((pit.probes > 0) === (typeof pit.witnessed === "number") && !(pit.witnessed < 0),
        "a parked @S record's probe count and its context-witness count disagree about whether this sink class "
        + "DERIVES its breakouts — solve.c emits `witnessed` for exactly the classes that have probes, so one "
        + "without the other is the relay dropping a field or two classes' records crossed, and the card is "
        + "about to state whether a derivation ever RAN out of a number it does not have (sink=" + pit.sink
        + " probes=" + pit.probes + " witnessed=" + JSON.stringify(pit.witnessed) + ")");
      // AND THE IMPLICATION THAT MAKES THE SPLIT SOUND. queue_derived is reached only from derive_from_witness,
      // which asserts it holds a witness — so a search with no witness cannot have constructed an escape, and
      // `witnessed:0` beside a payload list LONGER than its probes means an escape was built from a context
      // nothing recorded reading. One direction only: a witness that yielded no escape is the search's correct
      // final answer and is exactly what the branch below reports.
      DCHECK(pit.witnessed === undefined || pit.witnessed > 0 || pit.payloads.length === pit.probes,
        "a parked @S record holds a constructed escape for a search that has read no sink context — a derived "
        + "breakout is read off a witness (solve.c: derive_from_witness is the only route to queue_derived and "
        + "asserts `nwit > 0`), so these bytes were built by something that is not this search (sink="
        + pit.sink + " witnessed=" + pit.witnessed + " probes=" + pit.probes + " payloads="
        + pit.payloads.length + ")");
      DCHECK(pit.fires === undefined || typeof pit.fires === "number",
        "a parked @S record carries a `fires` that is not a count — the field is emitted only for a sink class "
        + "whose breakout becomes a QUEUED program, and its absence is the statement that this class evaluates "
        + "its own argument; anything else is a third meaning this card has no sentence for (sink=" + pit.sink
        + " fires=" + JSON.stringify(pit.fires) + ")");
      var pEnc = _encodeSentence(pit);
      cards.push(domElement("div", { class: "card" }, [
        domElement("div", { class: "card-label" }, [
          domElement("span", { class: "badge badge-status", title: "an attacker source reaches this sink; no " +
                               "breakout has fired yet — this is NOT a finding that the sink is safe" }, ["PARKED"]),
          " " + pit.sink + " \u2190 ", domElement("code", {}, [pit.source]),
        ]),
        // No `|| 0` beside `tried`: the DCHECK above states it is a number, and 0 is a real value this card
        // must be able to say (a sink reached but not yet searched) rather than one a default manufactures.
        //
        // "N breakouts run, none fired" STOOD HERE AND WAS TWO WRONG CLAIMS IN ONE LINE. `tried` is raised at
        // SEED time, so "run" was false of every search the WFQ had not yet scheduled; and "none fired" is the
        // only thing every parked entry has in common, so the sentence said nothing that the PARKED badge one
        // line above had not already said. What the reader needs is WHICH of the four states this is, because
        // they take opposite work — that is _parkedProgress, computed from the fields the engine has been
        // emitting all along.
        domElement("div", { class: "card-dims" }, [
          String(pit.tried) + " candidate" + (pit.tried === 1 ? "" : "s") + " seeded \u00b7 " + _parkedProgress(pit),
          pEnc.length ? [" — ", pEnc] : [],
        ]),
        // THE BYTES, because the state this search is most often in is a question about them — see
        // _payloadList for why an empty list is a statement rather than a gap.
        _payloadList(pit),
        // The parked entry carries the SOURCE DECLARATION, not an envelope: there is no PoC yet, so there is
        // no firing vector or policy verdict to state about one. What it can say is how the attacker would
        // have to reach the victim if a candidate ever fires — which is the same declared fact the fired card
        // renders, from the same field.
        domElement("div", { class: "card-dims" }, [_deliverySentence(pit)]),
        // A search waiting on a sender: the reason its candidates are not running is an exact origin check,
        // and what would unblock it is a gadget at the named origin, not more scheduling.
        pit.senderDemand
          ? domElement("div", { class: "card-dims" }, [
              "needs a gadget: " + _senderPinSentence(pit.senderDemand) + " — a document at that origin "
              + "which itself posts attacker-influenced data to this window. A post from an origin the attacker "
              + "owns cannot pass the check."])
          : [],
        domElement("div", { class: "card-meta" }, [_secSourceLink(pe)]),
      ]));
    }
  }

  domReplaceChildren(container, cards);
}

// ── ENGINE-AGREEMENT live verify ─────────────────────────────────────────────
// The offscreen builds pocJs = the engine's EXACT poc, whose witness posts the zone's marker to the window that
// opened or embeds the page, delivered to the REAL page via its source. It then opens the ATTACKER PAGE as an
// ordinary tab at a real registrable origin, and the service worker's named injectors arm a Run button and a
// witness there; the user clicks Run (a real user gesture for window.open). When the real sink fires, the
// payload posts the marker to the attacker page and its witness relays it. Nothing runs in the delivered page:
// the PoC's acts are the person's own steps, listed here, and the panel waits for the fire.
//
// IT USED TO BE A SANDBOXED IFRAME INSIDE THIS POPUP, and the reason that went is not tidiness: a
// `manifest.sandbox.pages` document has an OPAQUE origin, so every cross-document delivery it performed
// arrived at the victim with `event.origin === "null"` — an identity no real handler's origin check accepts.
// A no-hit through that channel could not be told apart from the engine-fidelity divergence §LIVE-VERIFY reads
// a no-hit as, which is the one signal this whole path exists to produce.
//
// WHAT A HIT PROVES, STATED ONCE HERE BECAUSE EVERY SENTENCE BELOW IS BOUNDED BY IT. The marker rides INSIDE
// the payload, so the delivered page holds it. A post from any other origin, or a relay from any document but
// the attacker page this session armed, is REFUSED as evidence (offscreen-brain.js `_recordProbeHit`). A post
// from the delivered origin is the payload's code running there or any script of that origin holding the
// marker, so the verdict says "the payload's code ran", never "the sink produced it".
// That is the strongest claim the evidence supports, and it is still the claim worth having: the payload only
// executes if the page's real CSP and Trusted-Types let it, which is exactly what the model predicted.
/* WHAT THE ATTACKER DOCUMENT SAID ABOUT ITS OWN RUN, AS A SENTENCE AND NEVER AS A VERDICT.
   THE SANDBOXED IFRAME AND ITS postMessage PAIRING ARE GONE, AND WHAT STOOD HERE IS SUMMARISED RATHER THAN
   QUOTED WHOLE BECAUSE ITS MECHANISM NO LONGER EXISTS TO BE RE-DERIVED: a `_verifySandboxes` map keyed by a
   per-card iframe id, a `window` message listener pairing POC_READY/POC_RAN against `ifr.contentWindow`, a
   `_SANDBOX_HANDLE` Map of handle shapes, `_sandboxSaid` and `_reportDelivery`. Two of its decisions survive
   here for the reasons it gave, and both were right: the handle is read by IDENTITY only and is CONTEXT that
   gates nothing, and nothing the attacker document says is ASSERTED — it evaluates the payload, so a payload
   could state this vocabulary itself, and a DCHECK would hand an analysed page an abort of the popup.
   WHY THE IFRAME WENT. It was a `manifest.sandbox.pages` document, so its origin was OPAQUE, and every
   cross-document delivery it performed arrived at the victim with `event.origin === "null"` — an identity no
   real handler's origin check accepts. A no-hit through that channel was therefore indistinguishable from the
   engine-fidelity divergence §LIVE-VERIFY reads a no-hit as, which is the one signal this whole path exists to
   produce. The attacker document is now a REAL REGISTRABLE ORIGIN that the trusted zone opens as an ordinary
   tab, and the payload is EVALUATED there rather than served from there.
   AND THE PAYLOAD NO LONGER PASSES THROUGH THIS VIEW AT ALL. The offscreen holds `ses.pocJs` and hands it
   straight to the service worker's NAMED injector, so the one artifact the engine fire-verified is the one that
   runs and it crosses one boundary fewer than it used to.
   THE COST, STATED BECAUSE IT IS REAL: the person has to LEAVE this popup to click the button in that tab, and
   a popup that loses focus closes. So the record lives in the offscreen session (`ran`) and is read back on
   every poll rather than held in a variable here — which is what the iframe got for free by keeping the click
   inside the popup. */
function _attackerSaid(ran) {
  if (ran === null) {
    return "No attacker document has reported evaluating the payload yet — if the tab that opened is still "
      + "showing a Run PoC button, that click is what starts the delivery.";
  }
  var whose = ran.browserStatedOrigin
    ? "at " + ran.browserStatedOrigin + " (the browser's own statement of where that message came from)"
    : "at an origin the browser did not state, which is this relay broken rather than a page's claim";
  if (typeof ran.error === "string" && ran.error) {
    /* AN `EvalError` IS ITS OWN STATE AND NOT A DELIVERY THAT FAILED TO FIRE. The injected half runs in the
       attacker document's MAIN world, where the PAGE's CSP governs, so an attacker origin shipping `script-src`
       without `'unsafe-eval'` cannot evaluate the payload at all. Folding that into "it ran and nothing
       happened" would report a policy on the ATTACKER's side as a divergence on the engine's. */
    if (ran.errorName === "EvalError") {
      return "The attacker document " + whose + " could not EVALUATE the payload: its own Content Security "
        + "Policy refuses `eval` (" + ran.error + "). That is a property of the attacker origin and not of the "
        + "engine's model — the delivery never began.";
    }
    return "The attacker document " + whose + " reported that the delivery THREW before it completed ("
      + ran.error + ").";
  }
  if (ran.ran !== true) {
    return "The attacker document " + whose + " did not state that the delivery ran (ran="
      + JSON.stringify(ran.ran) + "), so this is background.js's `pocAttackerButton` contract broken — or a "
      + "script on that page dispatching the relay's own event.";
  }
  var h = _ATTACKER_HANDLE.get(ran.handle);
  if (!h) {
    return "The attacker document " + whose + " stated a handle shape this view does not know (handle="
      + JSON.stringify(ran.handle) + "); `pocAttackerButton` answers \"window\" / \"null\" / \"none\" for "
      + "every run, so this is that contract broken — or a script on that page dispatching the event.";
  }
  return "The attacker document " + whose + " ran the delivery and " + h + " \u2014 CONTEXT only: the handle's "
    + "identity is not what decides whether a document received the payload.";
}
/* A `Map` AND NOT AN OBJECT LITERAL, for the reason the retired table gave and which is unchanged: `ran.handle`
   crosses from a document that EVALUATES the payload, so `handle:"constructor"` would index an object literal
   straight onto Object.prototype and answer a FUNCTION. A Map has no prototype chain to reach.
   `window` is the usual answer: HTML §7.3.1.7 "Navigable target names"' rules for choosing a navigable set
   windowType to "new with no opener" only when the OPENING document's own opener policy is `same-origin` or
   `same-origin-plus-COEP`, and the attacker page's response states no opener policy, so its policy is
   `unsafe-none` (HTML §7.1.3 "Cross-origin opener policies"' initial value) and step 19 hands back the
   openee's WindowProxy. */
/* A message act's sender, for the reader: the origin the fire composed (solve.h's act `origin`) and who holds it
   (`originOwned`). No live run posts a message, so every message act is engine-fired and live-unverified. */
function messageOriginClause(a) {
  DCHECK(a.kind === "message" && ("origin" in a) === ("originOwned" in a),
         "a message act's origin and its holder disagree — bridge.js docSinkAct admits them only together");
  if (!("origin" in a)) return "with no sender origin stated (engine-fired, live-unverified)";
  DCHECK(a.originOwned === "attacker-site" || a.originOwned === "registered-domain",
         "a message act names a holder bridge.js SINK_ORIGIN_OWNERS does not admit: " + a.originOwned);
  return "from " + a.origin + (a.originOwned === "registered-domain"
    ? " (engine-fired, live-unverified: needs a registered domain ending in the constant the page compared the "
      + "origin with)"
    : " (engine-fired, live-unverified: a document on the attacker's own site)");
}
/* The acts a PoC was verified under (solve.c's `acts`, validated by bridge.js docSinkAct), as the reader's
   steps after the delivery: the finding needs that interaction. */
function _actsSentence(acts) {
  return acts.map(function (a) {
    if (a.kind === "message") return "a message posted to `" + a.target + "` " + messageOriginClause(a);
    return (a.kind === "click" ? "click " : a.kind === "input" ? "type into "
            : a.kind === "drop" ? "drop a file on " : a.kind === "scroll" ? "scroll into view "
            : a.kind === "close-request" ? "send a close request (Escape) to "
            : a.kind === "open" ? "click on the attacker page, which opens again "
            : "a `" + a.type + "` event on ")
         + "`" + a.target + "`";
  }).join(", then ");
}
/* The PoC's acts as the numbered steps a person performs in the delivered tab, described as a person sees
   them, with the element each names by its selector. Nothing performs them but the person. `typed` is the
   session's {act, text} for a `user-input` delivery, whose typing step types the payload. */
var _DISPATCH_STEP = new Map([
  ["mousedown", "Press the mouse button on"], ["mouseup", "Press and release the mouse button on"],
  ["pointerdown", "Press the mouse button on"], ["pointerup", "Press and release the mouse button on"],
  ["dblclick", "Double-click"], ["contextmenu", "Right-click"], ["auxclick", "Middle-click"],
  ["mouseover", "Move the pointer over"], ["mouseenter", "Move the pointer over"], ["pointerover", "Move the pointer over"],
  ["mouseout", "Move the pointer over and then off"], ["mouseleave", "Move the pointer over and then off"],
  ["pointerout", "Move the pointer over and then off"], ["focus", "Click into"], ["focusin", "Click into"],
  ["blur", "Click into and then out of"], ["focusout", "Click into and then out of"],
  ["keydown", "Press a key in"], ["keyup", "Press a key in"], ["keypress", "Press a key in"],
  ["input", "Change the value of"], ["change", "Change the value of"], ["submit", "Submit the form"],
]);
function _actSteps(acts, typed) {
  return acts.map(function (a, i) {
    var el = a.target === "window" || a.target === "document" ? "the page" : "the element `" + a.target + "`";
    if (a.kind === "click") return "Click " + el + ".";
    if (a.kind === "close-request") return "Press Escape (a close request) in the page.";
    if (a.kind === "scroll") return "Scroll until " + el + " is in view.";
    if (a.kind === "drop") return "Drag a file from your desktop and drop it on " + el + ".";
    if (a.kind === "open") return "On the attacker page, click “Open the page again”; the steps after this one are in "
                                  + "the page it opens.";
    if (a.kind === "input")
      return typed !== null && typed.act === i
        ? "Click into " + el + " and type exactly: " + typed.text
        : "Type into " + el + " (the PoC states no text for this step).";
    if (a.kind === "dispatch" && _DISPATCH_STEP.has(a.type)) return _DISPATCH_STEP.get(a.type) + " " + el + ".";
    return "Cause a `" + a.type + "` event on " + el + ".";
  }).map(function (t, i) { return (i + 1) + ". " + t; });
}
/* The steps a PoC needs, stated beside every verdict about it. Empty for a PoC with no acts. */
function _stepsSentence(snap) {
  DCHECK("acts" in snap && "typed" in snap,
         "EXPLOIT_PROBE_STATUS answered without `acts`/`typed` — startExploitProbe declares both on every session");
  if (!snap.acts) return "";
  return " The PoC's steps, yours to perform in the page it opened: " + _actSteps(snap.acts, snap.typed).join(" ");
}
var _ATTACKER_HANDLE = new Map([
  ["window", "its window.open answered a WindowProxy"],
  ["null", "its window.open answered null \u2014 HTML \u00A77.2.2.1 \u201COpening and closing windows\u201D "
         + "returns null at four of its nineteen top-level steps (1, 14, 17, 18) and navigates at step 15, so "
         + "this is consistent with a popup the browser never created (step 14) AND with a document that was "
         + "navigated and whose opener was severed (steps 17 and 18)"],
  ["none", "the delivery produced no value at all, which is not a shape the window open steps return \u2014 it "
         + "is offscreen-brain.js\u2019s buildLiveDelivery having grown a second statement, so that function is "
         + "the whole of what to read. A CONTRACT GAP in the harness, stated as one on purpose"],
]);
/* The person's click on "Open the attacker page": the open, asked for with the activation that click carried,
   then the poll of the session it armed. */
async function _armVerify(openBtn, resultEl, sessionId, probe, activation) {
  openBtn.disabled = true;
  try {
    resultEl.textContent = "opening the attacker page…";
    var armed = await new Promise(function (res) { chrome.runtime.sendMessage({ type: "EXPLOIT_PROBE_ARM",
      sessionId: sessionId, initiator: "user-initiated", activation: activation }, function (r) { res(r); }); });
    if (!armed || armed.error || !armed.success) {
      resultEl.textContent = "the attacker page could not be armed: "
        + ((armed && armed.error) || "the offscreen answered neither a success nor a reason — an engine↔host contract gap");
      return;
    }
    /* THE PERSON IS TOLD WHERE THE BUTTON IS, BECAUSE IT IS NOT IN THIS DOCUMENT: the click has to happen in
       another tab, and this popup closes when it loses focus. The poll below reads the session's own `ran`
       record rather than waiting for a message, and reopening the popup re-reads it. */
    resultEl.textContent = "a tab has opened at " + armed.attackerPageUrl
      + " — click Run PoC there (your click is the user gesture window.open needs). This panel reads the result "
      + "back from the session, so it survives this popup closing.";
    // The probe carries the engine's policy facts (present only when the engine stated them), so the ONE
    // _policyBlockers reading serves the card and the verify verdict alike.
    _pollVerify(resultEl, sessionId, _policyBlockers(probe));
  } catch (err) {
    RETHROW_FATAL(err);   // an invariant abort is never reported as a verify that went wrong
    resultEl.textContent = "verify error: " + (err && err.message || err);
  }
}
async function _handleVerify(btn) {
  // THE PROBE IS THIS VIEW'S OWN JSON, so a parse failure here is this file disagreeing with itself — never a
  // page state. `probe = {}` on the catch built a probe with no poc and no pageUrl and sent it anyway, and
  // startExploitProbe's "need the engine's poc" throw came back as a build error about the finding rather
  // than about the attribute that failed to round-trip.
  DCHECK(typeof btn.dataset.probe === "string" && btn.dataset.probe.length > 0,
         "a verify button carries no data-probe — renderSecurityPanel writes one on every button it creates, "
         + "so an empty one is that write missing");
  var probe = JSON.parse(btn.dataset.probe);
  var card = btn.closest(".card");
  var resultEl = card ? card.querySelector(".verify-result") : null;
  if (!resultEl) return;
  btn.disabled = true; var prev = btn.textContent; btn.textContent = "Building…"; resultEl.textContent = "Building the delivery from the engine’s poc…";
  try {
    var start = await new Promise(function (res) { chrome.runtime.sendMessage(Object.assign({ type: "EXPLOIT_PROBE_START", waitMs: 6000 }, probe), function (r) { res(r); }); });
    // NO pocJs IS AN ANSWER, AND `pocWhy` IS THAT ANSWER. The delivery layer states which engine-declared
    // mechanism it cannot perform (a planted cookie, an attacker-served referrer, a user-supplied file); the
    // finding itself stands — the engine fire-verified the breakout. Reporting only "no pocJs" read as a
    // broken build, which is a different claim from "this vector is not deliverable from a sandbox".
    if (!start || start.error || !start.pocJs) {
      resultEl.textContent = "not deliverable by this harness: "
        + ((start && (start.error || start.pocWhy)) || "the offscreen returned no PoC and no reason — an engine↔host contract gap");
      btn.disabled = false; btn.textContent = prev; return;
    }
    // THE MARKER IS THE WHOLE CORRELATION, so it is asserted and never allowed to arrive as `undefined`. It
    // rides INSIDE the payload, which posts it back to the attacker page, and is the only thing that ties a real Chrome hit back
    // to this session, so an absent one polls a session id the offscreen has never held — every live verify
    // would report NOT REPRODUCED whatever Chrome actually did, which is the exact consequence the deleted
    // `snap.executed` read used to have. `pocJs` above was already checked; the id it is useless without was
    // not. (It used to key a `_verifySandboxes` map under `undefined`; the map is gone with the iframe, and the
    // id is now the only thing tying this card to the offscreen session it polls.)
    DCHECK(typeof start.sessionId === "string" && start.sessionId.length > 0,
           "EXPLOIT_PROBE_START answered with a pocJs but no sessionId — startExploitProbe mints a "
           + "crypto.randomUUID marker on every session and popup-handlers answers it as `sessionId`, so its "
           + "absence is that reply broken and this verify could never be correlated to a real Chrome hit");
    /* ARMING IS A SECOND COMMAND AND IT OPENS A TAB, which is why it is not folded into START: a session whose
       delivery could not be built refuses above without a tab ever appearing. It is the person's own act, so
       it is a second CLICK: START answers where the open will go (the attacker page this zone names and the
       victim address it delivers to), shown here before anything opens, and the open is asked for from that
       click's handler with the activation it carries (offscreen personVerifyAct). The payload does not travel
       with the message; the offscreen hands its own copy to the service worker's named injector. */
    if (typeof start.attackerPageUrl !== "string") {
      DCHECK(typeof start.attackerPageWhy === "string",
             "EXPLOIT_PROBE_START answered a PoC with neither an attacker page nor the reason there is none");
      resultEl.textContent = "the attacker page cannot be opened: " + start.attackerPageWhy;
      btn.disabled = false; btn.textContent = prev; return;
    }
    var openBtn = domElement("button", { class: "verify-open-btn" }, ["Open the attacker page"]);
    domReplaceChildren(resultEl, ["Opens " + start.attackerPageUrl + " in a new tab; its Run PoC button delivers "
      + "the engine’s PoC to " + start.targetUrl + "."
      + (start.acts ? " Then perform the PoC's steps in the page it opens; nothing performs them for you: "
                      + _actSteps(start.acts, null).join(" ") : "")
      + start.postsAfter.map(function (k) { return " After step " + k + ", click the attacker page's button that "
                                                   + "posts the message due then."; }).join("") + " ", openBtn]);
    openBtn.addEventListener("click", function () {
      _armVerify(openBtn, resultEl, start.sessionId, probe, navigator.userActivation.isActive);
    }, { once: true });
    btn.textContent = prev; btn.disabled = false;
  } catch (err) {
    RETHROW_FATAL(err);   // an invariant abort is never reported as a verify that went wrong
    resultEl.textContent = "verify error: " + (err && err.message || err); btn.disabled = false; btn.textContent = prev;
  }
}
/* Who posted the attributed marker, as the browser stamps a message's origin, and which document relayed it; or,
   for a request-class finding, the request webRequest observed leaving the delivered document. */
function _hitOrigin(h) {
  DCHECK(typeof h.postedOrigin === "string" && !!h.relayedBy,
         "a probe hit reached the panel without its posted origin or relaying document — _recordProbeHit and " +
         "_recordProbeRequest write both");
  if (h.request)
    return " The browser's webRequest record shows the delivered document (" + h.postedOrigin + ") sending " +
           h.request.method + " " + h.request.url + ", a host on the attacker site.";
  return " The marker was posted from " + h.postedOrigin + " (the origin the browser stamps on a message) to the "
    + "attacker page, whose witness relayed it.";
}
function _refusedReasons(refused) {
  var seen = [];
  refused.forEach(function (h) { if (h.mismatch && seen.indexOf(h.mismatch) < 0) seen.push(h.mismatch); });
  return seen.join("; ");
}
async function _pollVerify(resultEl, marker, blockers) {
  var refused = [];
  /* THE PREMISE, AND IT IS READ ON EVERY POLL RATHER THAN ONCE BEFORE THE LOOP. A document cannot announce
     itself until it has loaded, so the witness for "a document received the payload" arrives AFTER the
     delivery ran — which is why this function is entered as soon as the attacker page is armed rather than
     after any message, and why the last arm's premise is established here. (It used to be established by a
     `_reportDelivery` that ran on the retired iframe's POC_RAN message; there is no such message now, because
     the click is in another tab and this popup may be closed when it happens.) */
  var delivered = null, nearMiss = null, ran = null, last = null;
  /* A PoC with steps waits on the person for as long as this panel is open once the payload is delivered;
     one without steps is read for the delivery window. */
  for (var i = 0; i < 20 || (delivered !== null && last !== null && last.acts); i++) {
    await new Promise(function (r) { setTimeout(r, 400); });
    var snap = await new Promise(function (res) { chrome.runtime.sendMessage({ type: "EXPLOIT_PROBE_STATUS", sessionId: marker }, function (r) { res(r); }); });
    // A session that has expired out of the offscreen's LRU answers {error}; that is a real state and the
    // loop keeps polling the remaining attempts rather than claiming anything about the sink.
    if (!snap || snap.error) continue;
    // `hits` IS THE ONLY EVIDENCE, and `executed` NEVER EXISTED. This line read a second vocabulary —
    // `snap.executed`, an object of per-payload booleans — as a fallback source of "did it fire". Nothing in
    // this extension has ever WRITTEN it: startExploitProbe builds the session with {marker, status, pageUrl,
    // findingId, sourceUrl, sinkName, waitMs, hits, createdAt, finishedAt, error} and PROBE_HIT only ever
    // pushes onto `hits`, so the reply's own producer wrote `executed: ses.executed || null` — a default over
    // a field with no writer, which is what kept a dead vocabulary looking live. It is the `canVerify`/`shape`
    // defect exactly: a reader whose writer does not exist, hidden by a default. Deleted on both sides, and
    // `hits` is asserted rather than defaulted so the day EXPLOIT_PROBE_STATUS stops carrying it this crashes
    // instead of reporting NOT REPRODUCED for every finding forever.
    DCHECK(Array.isArray(snap.hits),
           "EXPLOIT_PROBE_STATUS answered without a hits array — the probe session is created with hits:[] "
           + "and PROBE_HIT only appends to it, so its absence is that reply broken and every live verify "
           + "would report NOT REPRODUCED no matter what real Chrome did");
    /* ASSERTED, NOT DEFAULTED, and `null` is its POSITIVE value: this reply is built by OUR trusted zone, so
       an absent field is that producer having stopped rather than a state to substitute for. `null` MEANS no
       document has yet announced itself at the delivered address — which is exactly the reading the last arm
       needs, and a `||` here would make a producer that stopped writing it indistinguishable from a delivery
       that never landed, printing "the engine's model diverges from Chrome" for every finding for ever. */
    DCHECK("delivered" in snap && (snap.delivered === null || typeof snap.delivered === "object"),
           "EXPLOIT_PROBE_STATUS answered without a `delivered` field — _recordProbeDelivery latches it and "
           + "the reply carries it on every session, so its absence is the premise of this panel's strongest "
           + "verdict being unreadable");
    DCHECK("deliveredNearMiss" in snap
           && (snap.deliveredNearMiss === null || typeof snap.deliveredNearMiss === "object"),
           "EXPLOIT_PROBE_STATUS answered without a `deliveredNearMiss` field — it is what separates a run "
           + "in which no document arrived from one in which a top-level document of that origin arrived at "
           + "another address, and without it the second state renders as the first");
    /* THE ATTACKER DOCUMENT'S ACCOUNT IS READ HERE AND NOT HANDED IN, which is the change the retired iframe
       forced: the click happens in another tab, so there is no message this document receives and no variable
       it can hold. ASSERTED AND NOT DEFAULTED, with `null` as its POSITIVE value — startExploitProbe declares
       the field on every session and the POC_RAN relay is its only writer, so `null` MEANS nobody has clicked
       Run yet, and a `||` here would make that indistinguishable from the relay having stopped. */
    DCHECK("ran" in snap && (snap.ran === null || typeof snap.ran === "object"),
           "EXPLOIT_PROBE_STATUS answered without a `ran` field — the session declares it as null and the "
           + "POC_RAN relay is its only writer, so its absence is that reply broken and every non-delivery "
           + "would be explained by nothing at all");
    last = snap;
    if (snap.delivered) delivered = snap.delivered;
    if (snap.deliveredNearMiss) nearMiss = snap.deliveredNearMiss;
    ran = snap.ran;
    /* A HIT IS EVIDENCE ONLY IF IT CAME FROM THE DELIVERED DOCUMENT, so the array is PARTITIONED before it is
       read as an outcome. `snap.hits.length` alone was the whole test, which is why any document in any tab
       that knew the marker could print the strongest verdict this panel has. Attribution is decided in the
       trusted zone against browser-stated facts (offscreen `_recordProbeHit`); this view only reports it. */
    var fired = null;
    refused = [];
    for (var h of snap.hits) {
      DCHECK(typeof h.attributed === "boolean",
             "a probe hit reached the panel with no attribution verdict — _recordProbeHit decides `attributed` "
             + "on every hit it pushes, so an absent one is this view counting a call it has not established "
             + "came from the document the payload was delivered to");
      if (h.attributed) { if (!fired) fired = h; } else refused.push(h);
    }
    if (fired) {
      resultEl.className = "verify-result verify-hit";
      // TWO CLAIMS, KEPT APART. (1) The MODEL: a fire the engine predicted would be blocked is a DIVERGENCE,
      // not an agreement — saying it agreed would hide a wrong policy read behind the best-looking result the
      // panel can print. (2) The EVIDENCE: what a hit establishes is that the payload's CODE RAN in the
      // delivered document, which is what a fired sink produces and is not the same statement as "the sink
      // produced it" — see the section comment above for why no evidence the hook can carry closes that gap.
      resultEl.textContent =
        (fired.request
          ? "FIRED IN THE DELIVERED DOCUMENT — the delivered document sent a request to the attacker's host, "
            + "observed by the browser as it left, so the page chose that host from the delivered bytes in real "
            + "Chrome. "
          : "FIRED IN THE DELIVERED DOCUMENT — the payload posted this session's marker back from the delivered "
            + "origin to the attacker page that opened it, so the payload’s code RAN in real Chrome under the page’s "
            + "own CSP and Trusted-Types. ")
        + (blockers.length
            ? "But the engine predicted this vector was dead (" + _blockerNames(blockers) + "), so its policy "
              + "read DIVERGES from Chrome here: the model that called it blocked is wrong (an engine-fidelity "
              + "bug to investigate). "
            : "That is what a fired sink produces, and the engine’s model agrees with Chrome. ")
        + (fired.request ? ""
           : "NOT proof the SINK produced the post: any script of the delivered origin that holds the marker can "
             + "post it. A post from another origin is refused; one from the delivered origin is irreducible by "
             + "this mechanism.")
        + (snap.acts ? " This panel does not see the PoC's steps performed: the fire is the PoC verified when it "
                       + "came after you performed them." : "")
        + _stepsSentence(snap)
        + _hitOrigin(fired)
        + (refused.length ? " Also refused: " + refused.length + " post(s) with this marker from elsewhere ("
                            + _refusedReasons(refused) + ")." : "");
      return;
    }
    if (delivered !== null && snap.acts) {
      resultEl.className = "verify-result verify-wait";
      resultEl.textContent = "WAITING ON THE PoC'S STEPS — the payload was delivered (the browser committed the "
        + "page at the delivered address in the tab the attacker page opened) and no marker has been posted back "
        + "yet. The fire this PoC predicts needs the person's acts, and nothing performs them for you. Not "
        + "verified until it fires; NOT a statement that the sink is safe." + _stepsSentence(snap);
    }
  }
  /* NO DOCUMENT ANNOUNCED ITSELF AT THE DELIVERED ADDRESS — the arm the handle used to answer, now answered
     by the browser. It is placed BEFORE the refused arm's siblings and AFTER it deliberately: a marker that
     surfaced somewhere it was never delivered is the more specific statement and keeps its own arm, and this
     one explains the silence when nothing surfaced at all. The sandbox's own sentence is the EXPLANATION here
     and nowhere else, because a non-delivery is the one state it can shed light on. */
  if (!delivered && !refused.length) {
    resultEl.className = "verify-result verify-miss";
    resultEl.textContent =
      "NOT DELIVERED — the browser committed no document at the delivered address in a tab or frame the "
      + "attacker page made, so nothing this panel can see was ever handed the payload (offscreen-brain.js "
      + "_recordProbeDelivery, from webNavigation's commit). "
      + _attackerSaid(ran) + " "
      + (nearMiss
          ? "A document of that origin WAS committed " + nearMiss.count + " time(s) at the "
            + "delivered address APART FROM the component the payload was placed in — the fragment for a `#` "
            + "delivery, the query for a `?` one — so the payload's own component did not compare. That is the "
            + "reading to open first: it is a delivery that landed at the page and not at the payload, or an "
            + "address field that does not carry the component the delivery placed it in. "
          : "If the delivery's window.open answered null, a popup the browser refused to create is the first "
            + "thing to rule out: allow popups for this extension and run it again. ")
      + "This is a result about the HARNESS — NOT an engine-fidelity divergence, and NOT a statement that the "
      + "sink is safe. The finding stands: the engine fire-verified this breakout.";
    return;
  }
  if (refused.length) {
    // §@S: absence of a PoC is never a "safe" verdict, and a marker surfacing where it was never delivered is
    // itself a fact about the page — so this is REFUSED (not evidence for this sink), never dropped and never
    // counted as a fire.
    resultEl.className = "verify-result verify-miss";
    resultEl.textContent =
      "REFUSED — this session’s marker was posted back " + refused.length + " time(s), and every post "
      + "came from somewhere the payload was not delivered to (" + _refusedReasons(refused) + "). The marker "
      + "rides inside the payload, so any document that can read the delivered address holds it; a post from "
      + "elsewhere is another document’s claim about this sink, not evidence for it. It IS a fact about the "
      + "page — the marker reached a document that was never handed one. The sink stays REAL and this vector "
      + "stays unverified; NOT a statement that the sink is safe."
      + (blockers.length
          ? " No post came from the delivered origin, which is consistent with the engine’s prediction that "
            + "the page’s own policy kills this vector (" + _blockerNames(blockers) + ")."
          : "");
    return;
  }
  resultEl.className = "verify-result verify-miss";
  var _premise = "The delivered address is the browser's own record of the document's commit. ";
  // POLICY-RELATIVE no-fire: when the engine already flagged the page's own policy — a CSP, a Trusted-Types
  // requirement, or both — as killing THIS vector, a non-fire is the EXPECTED, confirmed outcome (real sink,
  // dead vector), not an engine-fidelity divergence to chase. The last arm does not OFFER "CSP/Trusted-Types"
  // as a possibility: the engine answered both questions on the record, so an empty blocker list means both
  // are a No and the remaining explanation is a divergence. A no-fire is NEVER "safe" either — the sink stays
  // REAL and the search stays open.
  resultEl.textContent = blockers.length
    ? "BLOCKED AS PREDICTED (" + _blockerNames(blockers) + ") — no marker was posted back, and the engine said "
      + "this vector is dead on the real page: "
      + blockers.map(function (b) {
          return b.what === "CSP"
            ? "the page CSP blocks it (" + b.detail + ")"
            : "the document requires a trusted type for the '" + b.detail + "' sink group, so the assignment "
              + "throws before the payload is parsed";
        }).join("; and ")
      + ". The sink is REAL; it needs a policy-permitted vector. A policy-relative result, NOT an "
      + "engine-fidelity bug — and NOT a statement that the sink is safe."
    // The divergence claim rests on `delivered`, latched from a document announcing itself at the delivered
    // address, never on the window open steps' handle: HTML §7.2.2.1 returns null at steps 1, 14, 17 and 18
    // and navigates at step 15, so a null handle is also a delivery whose opener was severed. The poll is
    // unconditional so that `delivered` can be read; removing the `delivered` read is removing the premise.
    : "NOT REPRODUCED — a document DID receive the payload (the browser committed it at the delivered origin "
      + "and address) and no marker was posted back, and the engine reported "
      + "neither a blocking CSP nor a Trusted-Types requirement for this vector, so the engine’s model diverges "
      + "from Chrome here (an engine-fidelity bug to investigate). " + _premise
      + "Not a statement that the sink is safe.";
}
