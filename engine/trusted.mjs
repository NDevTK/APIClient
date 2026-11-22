/* THE NATIVE HOST'S TRUSTED ZONE — the party that answers a parked request, for the host that is a PROCESS
 * rather than a browser extension.
 *
 * `node engine/trusted.mjs <url> [path-to-binary]`, after `node engine/build.mjs native`.
 *
 * WHY THIS IS JAVASCRIPT AND NOT C, WHICH IS THE ONLY QUESTION THIS FILE'S EXISTENCE ANSWERS. SECURITY.md gives
 * the extension exactly one network chokepoint — `extension/lib/safe-fetch.js` — and CLAUDE.md's §Architecture
 * has no carve-out for a host being native. So the native zone had two possible shapes, and three facts chose
 * this one:
 *   · THERE IS NO TLS IN THIS TREE AND NONE MAY BE GROWN. §Bind-before-build ends "hand-roll last (never
 *     crypto/parsers from scratch)". The only native network anywhere here is `engine/host/wpt_runner.c`'s
 *     plaintext HTTP/1.1 over an AF_INET socket to a loopback wptserve — a corpus transport, not a web client.
 *     A C chokepoint could therefore not reach an `https:` origin at all, which is the scheme of essentially
 *     the whole surface this tool exists to learn. The POLICY is the easy half of `safe-fetch.js`; the CLIENT
 *     is the hard one, and Node already has it.
 *   · THE ZONE MUST BE THE PARENT. A trusted process forked BY the untrusted one has its argv, its
 *     environment, its file descriptors and its lifetime chosen by the process it is supposed to police, and
 *     at one uid it can be ptraced by it. SECURITY.md's shape is the reverse — the trusted zone PROVISIONS
 *     the untrusted one — and it is also the shape the ABI arm already had: `document<TAB>…` on its stdin was
 *     always a record somebody else writes.
 *   · A SECOND COPY OF THE RULES WOULD DRIFT. `safe-fetch.js` is 600 lines of stated reasoning that moved
 *     twice in the last two commits alone (every post-fetch gate now judges `resp.url`; nosniff is Fetch's
 *     split-and-match rather than a substring). A C twin's drift would be a hole that exists on one host only,
 *     which is the worst shape a security difference can have. This file LOADS THAT FILE VERBATIM.
 *
 * AND WHAT THE BOUNDARY HERE IS NOT, STATED RATHER THAN IMPLIED. In the extension the engine runs in another
 * PROCESS, in a sandboxed frame at a unique opaque origin, reachable only over a validated mojom interface.
 * Here it is LINKED INTO the child (`main.c`'s ABI and `test_forced.c`'s `--abi` arm are one program), so the
 * child is untrusted AS A WHOLE and what separates it from this zone is a pipe and a process. That is weaker
 * than the extension's boundary and it is the honest description of it: what this zone still owns absolutely
 * is the NETWORK — the child opens no socket — and that is the invariant `safe-fetch.js` exists for.
 *
 * THERE IS NO COOKIE JAR HERE, WHICH IS AN ANSWER AND NOT AN OMISSION. `opts.credentialed` attaches the
 * PERSON'S cookies, and it does so because the extension's `fetch` runs in a browser profile that has some.
 * Node's `fetch` has no cookie store at all, so `credentials:"include"` would attach nothing: the mode would
 * spend no session, would gate the reply against a CORS grant nothing needs, and would name a person who is
 * not present. SECURITY.md's "a session-less tab models nothing" is about a host where a session EXISTS to be
 * spent; this host is a CLEAN CLIENT, which is a coherent thing to be and is precisely the surface CLAUDE.md
 * §What-the-tool-produces aims at ("learn the LOGGED-IN API surface WHILE LOGGED OUT"). So `credentialed` is
 * passed FALSE as a positive statement with its reason, never left off — and the destructive-path deny list,
 * which `safe-fetch.js` scopes to a request that is credentialed AND NOT `observed`, is correctly inert here
 * for the same reason it is armed there: the harm it prevents needs the session, and this process has none.
 *
 * WHAT THIS ZONE WILL FIRE, AND WHAT IT REFUSES — AND IT IS NO LONGER THIS ZONE THAT DECIDES.
 * CLAUDE.md §A-REQUEST-CARRIES-THE-PROVENANCE: every outbound request states whether it is OBSERVED, DERIVED
 * or FORCED, and a reply to a FORCED request is evidence about what a server says to a request no client
 * makes. Every request this process makes now STATES that word to the chokepoint, and `safe-fetch.js`'s
 * `_firingRefusal` answers — one function, one per-origin widening table, read by this host and by the
 * offscreen alike, because it is the same file loaded in both. What this zone contributes is the two facts
 * only it can state:
 *   · THE SEED IS `observed`. This zone originated it, from an address a person typed. Nothing derived it.
 *   · `--explore <origin>` IS A PERSON'S SENTENCE and it writes into that shared table, so one widening
 *     covers every act at that host — a navigation, a park, an XHR — instead of the navigations alone that a
 *     Set held in this file could ever have covered.
 * WHAT THAT MEANS IN PRACTICE: `observed` and `derived` are FIRED, `forced` waits on a widening. The previous
 * state of this file declined every DERIVED park, and its own decline text named this diff as the fix ("firing
 * it is the ACTIVE DISCOVERY CLAUDE.md §Attacker-sources calls REQUIRED. What is missing is the authorisation
 * … Saying it about fetches is the next diff here"). A refusal still travels with its reason: `workFetch`
 * declines in the CHOKEPOINT's words and the child prints them at the stall, because the party that refused is
 * the party that knows why. And the divergence this paragraph used to record — that this zone was stricter
 * than `bridge.js`, which fired every pending line — is gone by CONSTRUCTION rather than by agreement: there
 * is one policy and neither host holds a copy of it.
 *
 * THE CHANNEL IS HALF-DUPLEX, WHICH IS WHAT KEEPS IT FROM DEADLOCKING. The child announces its bill whenever
 * the bill CHANGES and never reads back unprompted; it reads only after writing a line that ASKS TO READ, and
 * this zone QUEUES its answers and writes them only in reply to one. Two processes each filling the other's
 * pipe while neither drains is a hang with no symptom, and that one rule makes it impossible rather than
 * unlikely.
 * There are two such lines, and each states the instance's engine work at the read. `stalled` says the
 * frontier is out of work, so blocking denies nobody the thread and a round that pays nothing is this zone
 * refusing, the one thing that ends a live session. `poll` says the frontier is running, at every slice.
 * A send's answer is written at the first read after the wire produced it; the engine lands it at its due point
 * on the asking flow's path (solver/engine.h's engine_reply_clock), and a post at its due point on the receiver's
 * (replyPeerDue). Any other record a peer's read causes is due a latency after the read that follows it, on the
 * cluster's one timeline; a read pays those due at its clock once no peer can still cause one, and a stalled
 * instance's clock first moves to its earliest such due point.
 *
 * AND IT ROUTES, WHICH IS THE ZONE'S ONE OTHER FACT: which instance holds which document. An instance is an
 * ORIGIN-KEYED AGENT CLUSTER (SECURITY.md), so a CROSS-ORIGIN child is a second PROCESS of the same binary and
 * everything that crosses between them crosses this zone — a posted message with the sender's origin STAMPED
 * here (the untrusted engine may not name its own sender), a synchronous cross-origin read handed to the
 * instance that HOLDS the document and answered by it BY RUNNING A PROGRAM, and the completion relayed back to
 * the flow that suspended at the read. This zone reads none of those payloads: it routes TEXT, and only an
 * engine knows what a world vector or an object name means. `engine/route.mjs` is the same protocol against
 * wasm instances and is where its reasoning is written at length.
 *
 * AND THE ROUTING ABOVE IS EXERCISED BY DEFAULT NOW, WHICH IT WAS NOT. Provisioning a peer means LOADING a
 * document at an address the PAGE'S OWN CODE chose, and this paragraph used to say this zone could not
 * establish that address's provenance — so, CLAUDE.md §Attacker-sources being explicit that a navigation whose
 * provenance is not established CRASHES at the decision, it refused every one of them and the whole
 * cross-instance surface below was a design that had never run. The three provisioning records now STATE what
 * the navigation is evidence of (the `navigable.create` and `navigable.swap` provenance fields, and the load job's own
 * `document.fetch`), composed in the engine from the one fact only the engine can see: whether the flow that
 * built the address had stood on an arm its own concrete example contradicts. An OBSERVED or DERIVED address
 * is navigated; a FORCED one waits on the PER-ORIGIN WIDENING (`--explore <origin>`), which is a person saying
 * "at this host, navigate what the bundle reaches past a forced gate" and is the zone's to own; and a record
 * that states nothing now THROWS rather than declining, which is the crash that bullet asks for.
 * WHAT REMAINS OPEN IS THE CREDENTIAL HALF AND THE REPLY'S GRADE, NOT THE FIRING DECISION. This process has
 * no cookie jar, so nothing here can act as a person; the offscreen can, and a learned GET there is
 * uncredentialed BY A STATED LITERAL and not by an absence — `fetched` passes `credentialed: false`, which
 * is what `navigate` and `workFetch` below write at every one of this host's own call sites, for the reason
 * `navigate` gives: a request answered from fewer facts than it states is a question about a different one.
 * THIS CLAUSE READ "`bridge.js` still leaves `msg.credentialed` unwritten for a learned GET" AND WAS FALSE
 * IN BOTH ITS READINGS — rewritten rather than deleted, because a reader re-derives it from the true
 * sentence beside it (this host has no cookie jar, that one does) and re-adds it. The FIELD is written: the
 * seed's `AST_ANALYZE` states it from `navigationCarriesSession`, and the child-navigable, swap and
 * cold-rehydration messages inherit it. The DECISION is stated too, as that literal. THE PROOF OF BOTH IS
 * THE INCIDENT THAT PRODUCED THEM, which is what makes this checkable rather than another assertion:
 * `fetched` USED to read `!!(msg && msg.credentialed)` and cookies WERE attached on this exact population,
 * which an unwritten field cannot do — and every such reply was then refused `blocked-cors-credentialed:`
 * unread, because that call states no `pageOrigin`. One field was answering two questions (did the DOCUMENT
 * LOAD carry the session, should the REPLAY) and it is a literal now so the two cannot re-converge.
 * WHY THIS SITE OUTLIVED A SWEEP THAT NAMED ITS OWN COMPLETENESS IS THE DURABLE HALF. That retirement
 * enumerated FOUR sites and corrected all four, and it derived the population from
 * `git grep -n 'credentialed:' extension/bridge.js` — a ONE-FILE grep, which could not see this host at any
 * revision. A sweep's "all four" is a claim about its SEARCH and is read as a claim about the TREE, and
 * nobody re-sweeps a cluster somebody has just repaired: the survivor is not merely missed, it is CERTIFIED.
 * WHAT IS GENUINELY OPEN IS THE `pageOrigin` HALF: the flag and the browser-stated principal are two halves
 * of one decision, so turning a learned GET credentialed needs `msg.origin` beside it and never
 * `originOf(msg.sourceUrl)`, which is the URL-derivation that principal exists to forbid. And a FORCED
 * reply, once a widening lets one be fetched, must be carried as FORCED by the engine and never merged into
 * the observed pool (§@H) — that carrying is the subproblem AFTER this one and it is named at the widening
 * rather than assumed away.
 * RETIREMENT: this record goes when a claim one host's prose makes about another host's field is CHECKED by
 * something that reads both — `fieldgate.mjs` already walks `engine/*.mjs` and `extension` and already
 * answers who writes `credentialed`; what is missing is the join from a field NAME IN PROSE to that answer.
 * A CONSTANT NAMED `UNSTATED_PROVENANCE` ONCE STOOD AT A CROSS-REFERENCE HERE, dead and unreferenced,
 * describing a zone that could not tell a page `fetch()` from a forced arm's. `PROVENANCE_DECLINE`,
 * `NAVIGATION_WIDENING` and `FORCED_NAVIGATION` have now followed it out for the mirror-image reason: not
 * that they described an absence that had been filled, but that they described a DECISION this file no longer
 * makes. A rule that outlives the place it belongs reads as authoritative from the wrong zone, which is the
 * stale-`DFAIL` failure with a network policy on it. */
import { spawn } from 'node:child_process';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { existsSync, mkdirSync, realpathSync } from 'node:fs';
import { createContext, runInContext } from 'node:vm';
import { topLevelFactFields as topLevelFacts, TOP_LEVEL_FACT_NAMES } from './top_level_facts.mjs';
import { NAVIGABLE_NOTICE, navigableNoticeField } from './noticegen.mjs';
import { siteRegistrableDomains } from './psl.mjs';
import { abortRecord } from './abort_record.mjs';
import { loadZone } from './zone.mjs';

const ENGINE = dirname(fileURLToPath(import.meta.url));

/* A page request speaks as its document (extension/lib/speak-as.js): the extension sets the identity's
   headers with declarativeNetRequest rules scoped to the document's sends, which a process has no
   equivalent of. This host's own fetch (unlike a browser's) sends any header it is given, so it sets a
   send's headers (`init.speakAs`, checked by the same `speakAsCheckedHeaders`) on that send itself. `swRpc`
   answers lib/site.js's site question, which a process with no browser answers from the engine's own list
   (engine/psl.mjs), and nothing else. */
function speakAsHost(sandbox) {
  sandbox.swRpc = async (api, arg) => {
    if (api === 'site.registrableDomains') return siteRegistrableDomains(arg);
    throw new Error('engine/trusted.mjs serves no rpc ' + JSON.stringify(api) + ' — only sites');
  };
  sandbox.fetch = (input, init) => {
    const u = new URL(String(input));
    u.hash = '';
    const headers = new Headers(init && init.headers ? init.headers : undefined);
    const speak = init && init.speakAs ? init.speakAs : null;
    if (speak !== null)
      for (const h of sandbox.speakAsCheckedHeaders(Object.assign({ url: u.href, method: init.method }, speak)))
        if (h.operation === 'remove') headers.delete(h.header); else headers.set(h.header, h.value);
    const rest = Object.assign({}, init, { headers });
    delete rest.speakAs;
    return wireAgent().then((dispatcher) => fetch(u.href, dispatcher === null ? rest
                                                                             : Object.assign(rest, { dispatcher })));
  };
}
/* Node's fetch ends a send by itself after 300 s with no head or no body bytes (undici's headersTimeout and
   bodyTimeout). Chrome has no such timer, and when to stop waiting on a silent wire is the zone's own decision
   (safe-fetch.js's WIRE_IDLE_TIMEOUT_MS), so this host's sends go through an agent with neither; otherwise the
   two clocks race and a silent wire ends as either answer. The agent's class is the one Node's fetch installs as
   its global dispatcher on its first use. A `fetch` that is not Node's own (testing/bench/wire.mjs's stand-in)
   answers on its own terms and is given none. */
let wireAgentMade = null;
function wireAgent() {
  if (wireAgentMade === null) wireAgentMade = (async () => {
    if (fetch.name !== 'fetch') return null;
    await (await fetch('data:,')).arrayBuffer();
    const installed = globalThis[Symbol.for('undici.globalDispatcher.1')];
    if (!installed || typeof installed.constructor !== 'function')
      throw new Error("Node's fetch installed no global dispatcher on its first use, so this host cannot send " +
                      'through an agent without its own 300 s timers');
    return new installed.constructor({ headersTimeout: 0, bodyTimeout: 0 });
  })();
  return wireAgentMade;
}

/* THE CHOKEPOINT, LOADED VERBATIM INTO A REALM OF ITS OWN. The isolated context is `engine/route.mjs`'s
   reasoning applied one file over: evaluating `check.js` over THIS realm would install `DCHECK`/`CHECK` into a
   driver whose own code does not expect them, and a zone silently gaining assert machinery is a difference
   between what it runs and what production runs. The load order is `ast-worker.html`'s, because safe-fetch
   asserts through check.js.
   ONLY THE HOST OBJECTS ARE INJECTED. A fresh vm context has the ECMAScript intrinsics and nothing else, so
   `URL`, `TextDecoder`, `TextEncoder` and the `fetch` speakAsHost wraps come from this realm — which is also
   why nothing below may `instanceof` a value that came back out of it: a Uint8Array minted in that realm is
   not this realm's Uint8Array, and `ArrayBuffer.isView` is the cross-realm question. */
export function trustedZone() {
  /* `Response` is what lib/http-cache.js answers a hit with, as the wire's own fetch answers a send;
     `ReadableStream` and `AbortController` are what lib/send-coalesce.js replays a recorded reply with and ends
     a document's sends with; the timers are the wire's idle end (safe-fetch.js's _wireWatched); `btoa` is what
     its send key spells a request body's bytes with (_b64OfBytes). */
  const sandbox = { console, URL, TextDecoder, TextEncoder, Response, ReadableStream, AbortController, atob, btoa,
                    setTimeout, clearTimeout };
  sandbox.self = sandbox;
  sandbox.globalThis = sandbox;
  createContext(sandbox);
  speakAsHost(sandbox);
  loadZone(sandbox);
  if (typeof sandbox.safeFetch !== 'function')
    throw new Error('extension/lib/safe-fetch.js did not install `safeFetch` — this zone loads that file ' +
                    'verbatim rather than restating its rules, so a load that installs nothing leaves this ' +
                    'process with no chokepoint and therefore no permission to reach the network at all');
  /* AND THE FIRING POLICY BESIDE IT, ASSERTED AT THE SAME DOOR AND FOR A SHARPER REASON. The chokepoint's
     absence is a process with no network; the POLICY's absence is a process that reaches the network with the
     one decision CLAUDE.md puts at that chokepoint silently missing — `--explore` would widen nothing while
     reading as though it had, and `navigate`/`workFetch` would take an `undefined` refusal as permission.
     That is the defaulted-read defect standing on a security decision, so it is a load-time abort rather than
     a TypeError three calls into a request. */
  /* `safeFetchEgressStated` IS ON THIS LIST AND ITS ABSENCE IS THE SHARPEST OF THEM. Without it this
     host cannot SPEAK its (empty) table at all, so `_firingRefusal` would assert on the first request of
     every run the default arms do not admit — and in a release build, where that assert is compiled out, it
     would answer from a table nobody had stated. A zone holding the chokepoint without the ability to state
     its own policy is a zone whose `--explore` writes into a table the chokepoint has not agreed exists.
     THE NAME MOVED WITH THE MODEL AND THAT IS THE POINT OF CHECKING IT HERE. The table is per-SIGNAL now and
     `safeFetchWidenStated` took a list of origin strings, which this model reads as the shape the previous
     control persisted and refuses outright — so a zone assembled from a stale copy of that file fails on THIS
     line, loudly, rather than by silently stating nothing. */
  /* lib/document-record.js's writers are on this list for the reason the policy is: this host records every
     document it provisions, and a zone assembled without them would hand the chokepoint no record, which
     `_docOf` refuses on the first request rather than here at assembly. */
  for (const n of ['safeFetchWiden', 'safeFetchPermit', 'safeFetchWidenable', 'safeFetchSignalUsable',
                   'safeFetchEgressStated', 'safeFetchFiringRefusal', 'safeFetchCrossDocumentRefusal',
                   'safeFetchWidenedOrigins', 'safeFetchHeaderListIs', 'docRecord',
                   'docRecordJoin',
                   'docRecordAuxiliary', 'docRecordArrival', 'docRecordSandbox', 'docRecordOpaque',
                   'docRecordMeet', 'docRecordOfAsker', 'docRecordNameParent', 'docRecordWorldDocument', 'docRecordAskerRefusal',
                   'docRecordNavigableIdentity', 'docRecordOpenerOf', 'docRecordOpenerClaim',
                   'docRecordAddressSpace', 'docRecordWithAddressSpace', 'safeFetchSchemeData',
                   'safeFetchDocumentAddressSpace', 'noveltyAbsorb', 'noveltyOwed', 'sendCoalesceCensus',
                   'sendCoalesceDocumentEnded', 'safeFetchEgressCensus'])
    if (typeof sandbox[n] !== 'function')
      throw new Error(`extension/lib/safe-fetch.js did not install \`${n}\` — the firing decision and its ` +
                      'per-origin widening are that file\'s, read by this host and by the offscreen from the ' +
                      'same table, and a zone that obtained the chokepoint without them would fire every ' +
                      'grade while `--explore` authorized nothing');
  return sandbox;
}
/* This process keeps no store between sessions, so its HTTP cache restores nothing and writes nothing back. */
export const ZONE = trustedZone();
ZONE.httpCacheStated(null, null);
/* The zone realm's own Uint8Array: safe-fetch.js asks `instanceof` of a request body, so the bytes this host
   hands it are minted in its realm. */
const ZONE_BYTES = runInContext('Uint8Array', ZONE);
/* The record of a document a person named at `url`: the seed and the root it becomes. Nothing created it, so
   its policy container is a new one with its response's IP address space (Local Network Access §3.5). */
const observedDoc = (url) => ZONE.docRecord('observed', 'undriven', 'unpinned', NAVIGABLE_NOTICE.sandbox.none,
                                            ZONE.safeFetchDocumentAddressSpace(url, null));

/* EVERY FIELD OF EVERY REPLY, ASSERTED AND NEVER DEFAULTED — the same list `bridge.js` asserts at the same
   seam, because it is the same producer answering the same question and a second reader that checked less
   would be the one a drift slips past. `status === 0` is the one status no HTTP response has and is exactly
   what the chokepoint answers when the request never went on the wire (bad URL, blocked scheme, blocked
   private target, CORB, a refused credentialed read); the engine's delivery turns the JSON `null` into Fetch
   §5.6's TypeError, which is what a request that failed IS — a status-0 record would instead resolve the
   page's promise with a status no server returns. */
/* The fired-send record of one request (safe-fetch.js's `egress` list), one stderr line per entry as the
   request settles, so a run a backstop cuts still has every send it made: the address judged, the signal vector,
   what admitted it and whether the wire was reached. `who` names the instance or the zone's own act. */
/* A document load's request as HTML §7.4.5 step 6 states it: a GET with no body, or a POST resource's `POST`
   with its request content-type in the header list and its request body. */
const DOCUMENT_GET = Object.freeze({ method: 'GET', body: null, bodyClass: 'none', headers: null });
/* The `<method>`, `<content-type>` and `<body>` fields of a document.fetch record (`GET`, "" and `-`, or
   `POST`, a content-type and RFC 4648 §4 base64), as safeFetch's facts, or the clause that refuses them. The
   body's bytes are the engine's computation over the page's entry list, so their class is `concrete`. */
function documentRequestOf(method, contentType, body) {
  if (method === 'GET') return contentType === '' && body === '-' ? DOCUMENT_GET : 'a GET with a content-type or body';
  if (method !== 'POST' || contentType === '' || body === '-' ||
      !/^(?:[A-Za-z0-9+/]{4})*(?:[A-Za-z0-9+/]{2}==|[A-Za-z0-9+/]{3}=)?$/.test(body))
    return 'a method, content-type and body that are no POST resource';
  return { method: 'POST', body: new ZONE_BYTES(Buffer.from(body, 'base64')), bodyClass: 'concrete',
           headers: [['Content-Type', contentType, 'concrete']] };
}

function sayEgress(who, method, r) {
  if (!r || !Array.isArray(r.egress))
    throw new Error(`safeFetch answered ${method} for ${who} with no egress list — it states one on every record`);
  for (const s of r.egress) console.error(`[trusted] [${who}] @EGRESS ` + JSON.stringify({ method, ...s }));
}

function replyRecord(r, where) {
  if (!r || typeof r !== 'object' || typeof r.status !== 'number' || !ArrayBuffer.isView(r.body))
    throw new Error(`safeFetch answered ${where} with something other than its reply record — Fetch §2.2.4 ` +
                    "\"Bodies\" makes a body's source a BYTE SEQUENCE and every path of that function returns " +
                    'one, so a string or a missing field here is the chokepoint itself having changed shape');
  if (!Array.isArray(r.urlList) || r.urlList.length < 1)
    throw new Error(`safeFetch answered ${where} with no URL list — Fetch §2.2.6 "Responses"' response.url ` +
                    'and response.redirected are read off nothing else, so the engine would report every ' +
                    'redirect as none. The chokepoint reports [requested] even for a blocked read, because ' +
                    'the request URL is a fact even when the reply is not');
  if (!r.headers || typeof r.headers !== 'object')
    throw new Error(`safeFetch answered ${where} with no header map`);
  if (typeof r.computedType !== 'string')
    throw new Error(`safeFetch answered ${where} with no computed content type — solver/reply_decode.c reads ` +
                    'this field instead of re-deriving a type, so an absent stamp is a producer that failed ' +
                    'and never a resource whose type is unknown');
  if (typeof r.statusText !== 'string')
    throw new Error(`safeFetch answered ${where} with no statusText — it is written on every path (the ` +
                    'blocked arms carry their REFUSAL REASON in it) and the empty string is what any HTTP/2 ' +
                    'response says, so the two cannot be collapsed by a default');
  /* AND THE GRADE OF THE REFUSAL, WHICH IS THE ONE THING ABOUT A STATUS-0 RECORD A HOST MAY NOT WORK OUT FOR
     ITSELF. `status === 0` says a request produced no reply; it does not say whether a BROWSER would have
     refused it too, and that is the whole of the decision. `safe-fetch.js` applied the rule, so it states the
     answer on the record — `network` where Fetch §5.6 "Fetch methods"' network error is the FAITHFUL outcome
     (a `file:` scheme is Fetch §4.3 "Scheme fetch"'s own "Return a network error"; a §4.10 "CORS check"
     failure is §4.4 "HTTP fetch"'s), `decline` where only this tool refuses and there is no fact to relay. */
  if (r.refusal !== null &&
      (typeof r.refusal !== 'object' || (r.refusal.kind !== 'network' && r.refusal.kind !== 'decline') ||
       r.refusal.reason !== r.statusText))
    throw new Error(`safeFetch answered ${where} with a refusal it did not grade — the record carries ` +
                    '`refusal: null` for a reply and `{kind, reason}` for a refusal, with `kind` one of ' +
                    '`network` (a real browser refuses this same request, so §5.6\'s network error is the ' +
                    'faithful answer) and `decline` (only this tool refuses, so the flow parks). A host that ' +
                    'cannot read the grade re-derives it, which is how a second copy of a policy gets written');
  if ((r.status === 0) !== (r.refusal !== null))
    throw new Error(`safeFetch answered ${where} with a status and a refusal that disagree — ` +
                    'status 0 is the one status no HTTP response has and every refusal answers with it, so a ' +
                    'record carrying one without the other is a decline arriving as a reply');
  if (r.status === 0) return null;
  /* Which Fetch §2.2.6 "Responses" filtered response this is, chosen by the chokepoint from the request's mode
     and origin; the engine builds a `fetch()`'s Response from it. */
  if (r.type !== 'basic' && r.type !== 'cors' && r.type !== 'opaque')
    throw new Error(`safeFetch answered ${where} with no filtered-response type — it states one on every reply`);
  return { meta: { status: r.status, statusText: r.statusText, headers: Object.entries(r.headers),
                   urlList: r.urlList, computedType: r.computedType, type: r.type },
           bytes: Buffer.from(r.body.buffer, r.body.byteOffset, r.body.byteLength) };
}

/* THE RESPONSE'S HTTP FIELD LINES, WHICH IS THE ONE FORM A HEADER LIST CROSSES THIS ABI IN
   (core/fetch/headers.h). The empty string is the positive statement "this response carried no headers" —
   `header_list_parse_field_lines` reads it as exactly that — so there is nothing here to default.
   THE MAP HAS ALREADY JOINED REPEATED FIELDS with ", ", which is Fetch §2.2.2 "Headers"' `get` and is what
   `safe-fetch.js` builds from `resp.headers.forEach`. That is the value CSP §2.2's policy-list serialization
   is defined over and what `policy_container.c` splits apart again, so the join is the form the engine wants
   rather than a loss this line is papering over. */
function fieldLines(entries) {
  return entries.map(([n, v]) => `${n}: ${v}`).join('\n');
}

/* THE ONE FIELD ENCODING. Bytes and any text that is not a bare token cross base64: the channel is
   line-oriented and tab-separated, a document may legally contain a 0x00 and a newline, and a JSON serializer
   that escapes control characters today is a property of the ENCODER rather than of the channel — a grammar
   that leans on it is a coupling nothing asserts and the next producer would not know it had.
   `-` IS ABSENCE, WHICH IS A DIFFERENT FACT FROM EMPTINESS, and main.c holds the two apart at both entries
   this feeds: a NETWORK ERROR has no body at all, a 204 has one that is zero bytes long, an answer that is a
   number has none while an answer that is a document has bytes. */
/* THE FIVE MARKERS solver/engine.c's `engine_census_emit` writes, in the order it writes them — @SWAP then
   @COLD then @HEAP then @WFQ then @FORKAT, one printf each so that each is a RECORD a reader can match on.
   THE LIST IS HELD HERE AND NOT DERIVED, AND THE REASON IS THAT ITS FAILURE IS LOUD AND IN THE RIGHT
   DIRECTION. A sixth census added to that function and not to this line reaches `onLine`'s final `throw` —
   "the host wrote a record under the verb … which this zone does not carry" — which is exactly what this
   file's `@QUANTUM` arm records as the CORRECT behaviour and the repair as the reader rather than a case
   that swallows the line. A list that went silently stale would be the other direction, and there is nothing
   here to derive from in any case: the emitter is C and this is Node.
   THE ORDER IS COPIED FROM THE EMITTER AND NOTHING HERE DEPENDS ON IT — every arm below is keyed on the
   MARKER — but engine/build.mjs's @FORKAT reader pairs that census with the @COLD of the same block BY
   INDEX, so the order is a contract of the stream and is written down where a reader of this file can see
   which stream it is reading. */
const CENSUS_MARKERS = ['@SWAP', '@COLD', '@HEAP', '@WFQ', '@FORKAT'];
const b64 = (x) => Buffer.from(x === undefined ? '' : x).toString('base64');
const ABSENT = '-';
/* What instance `e` is owed of its cluster's known identities, as a `novelty` record (test_forced.c's
   `abi_novelty`), written only into a round or a provisioning this zone is already writing: the record pays
   nothing, so it must never be the whole of a round a stalled child reads. */
function noveltyHand(e) {
  for (const text of ZONE.noveltyOwed(e.origin, e.novelty, e.noveltyCounted)) e.say(`novelty\t${b64(text)}`);
}
/* Referrer Policy §3 "Referrer Policies", the empty string included. */
const REFERRER_POLICIES = ['', 'no-referrer', 'no-referrer-when-downgrade', 'same-origin', 'origin',
                           'strict-origin', 'origin-when-cross-origin', 'strict-origin-when-cross-origin',
                           'unsafe-url'];

/* WHY THIS ZONE WOULD NOT PERFORM A REQUEST, IN ITS OWN WORDS. It crosses to the child because the party that
   refused is the party that knows why: a stall whose reason is guessed by the process that did not make the
   decision is the stale-`DFAIL` failure with a process boundary in the middle. */
function decline(reason) { return `decline\t${b64(reason)}`; }

/* …AND THE SAME WORDS ADDRESSED TO THE PARK THEY REFUSE, WHICH IS A DIFFERENT RECORD BECAUSE IT IS A DIFFERENT
   ACT. The one above owes nothing: it explains a NOTICE this zone would not provision, or states that nothing
   more is coming for an instance. This one ANSWERS one of the requests `qjs_pending` listed, and it names the
   pending line this zone judged, verbatim (base64, since it holds TABs): its identity is the one a `provide` is
   keyed on, and its folded fields say which parks the judgment covers, since a park that joined while the
   answer was owed may state a vector the line did not (solver/engine.h's engine_decline). The engine acts on
   it: the record carries the refusal, the flow parked on it keeps its snapshot, and the engine forks the arm
   that runs the page's failure path.
   The line is the join's own, which is why it carries `url` and never `abs`. The engine parked on the address it
   wrote on the pending line; `abs` is this zone resolving that address against the document in order to apply
   a policy to it, and a refusal that named the resolved form would refuse a request no register holds.
   The reason is the refusing party's own token, whole and unprefixed (`blocked-signal:<name>=<value>`,
   `blocked-asker:<role>-<reason>`): the engine counts refusals by the rule the token
   names (solver/pending_index.h's PEND_DECLINE_RULES) and aborts on a reason that names none. The method and
   address are the record's own key, so the reason repeats neither. It travels base64 as `provide`'s does. */
/* A fetch record's content field: base64 of the engine's `{headers, body, bodyClass}` text (qjs_request), or
   `-` for a line whose header list and body digest words are both `-`. Answers `{headers: [[name, value,
   class], …], body: Uint8Array | null, bodyClass}`; a record that contradicts its line throws, as every other field of the
   bill does. */
const DIGEST_WORD = /^(?:-|[0-9a-f]{64})$/;
const BODY_CLASSES = ['none', 'concrete', 'example', 'unknown'];
function fetchContent(headersKey, bodyKey, field, line) {
  const bad = (why) => new Error(`the host announced a fetch whose ${why}: ${line}`);
  if (!DIGEST_WORD.test(headersKey) || !DIGEST_WORD.test(bodyKey))
    throw bad('header list or body digest word is neither - nor a SHA-256 in hex');
  if (headersKey === '-' && bodyKey === '-') {
    if (field !== '-') throw bad('content is stated though its digest words name none');
    return { headers: [], body: null, bodyClass: 'none' };
  }
  let q;
  try { q = JSON.parse(Buffer.from(field, 'base64').toString('utf8')); } catch (_) { q = undefined; }
  if (!q || typeof q !== 'object' || !ZONE.safeFetchHeaderListIs(q.headers))
    throw bad('content holds no header list of [name, value, class] entries');
  if ((q.headers.length === 0) !== (headersKey === '-')) throw bad('header list contradicts its digest word');
  if ((q.body === null) !== (bodyKey === '-')) throw bad('body contradicts its digest word');
  const body = requestBodyOf(q);
  if (typeof body === 'string') throw bad(body);
  return { headers: q.headers, body: body.body, bodyClass: body.bodyClass };
}
/* A request record's body as the engine states it (`body`: base64 or null, `bodyClass`: one of the four words,
   `none` exactly for a null body), the encoding a fetch's content and an xhr.send record share: answers
   `{body, bodyClass}` or the clause that refuses it. */
function requestBodyOf(q) {
  if (!BODY_CLASSES.includes(q.bodyClass)) return `body class is \`${q.bodyClass}\``;
  if ((q.body === null) !== (q.bodyClass === 'none')) return 'body contradicts its own class';
  if (q.body === null) return { body: null, bodyClass: 'none' };
  if (typeof q.body !== 'string' || !/^(?:[A-Za-z0-9+/]{4})*(?:[A-Za-z0-9+/]{2}==|[A-Za-z0-9+/]{3}=)?$/.test(q.body))
    return 'body is not base64 text';
  return { body: new ZONE_BYTES(Buffer.from(q.body, 'base64')), bodyClass: q.bodyClass };
}

function declineRequest(judged, reason) {
  return `decline-request\t${b64(judged)}\t${b64(reason)}`;
}

/* …AND THE SAME ACT ADDRESSED BY REQUEST ID, WHICH IS A THIRD RECORD BECAUSE A THIRD INDEX ANSWERS IT. The pair
   verb above is keyed on `(method, url)` because a fetch is, and solver/pending.h's `pending_push` deliberately
   keeps a HOSTREQ out of that index: a request `qjs_host_requests` announced BY ID is answered by id, since the
   id is the only thing that names the one flow's register holding it. So a §7.4.5 document load the chokepoint
   refuses is unreachable from `declineRequest` at any spelling.
   THIS ARM USED TO PUSH `decline`, AND THAT IS THE DEFECT IT REPLACES RATHER THAN A STYLE CHOICE. `decline`
   owes nothing — it explains a notice this zone would not provision — so a refused document load SAID its
   reason and marked nothing: the asking flow kept its park for the rest of the session, no arm was forked to
   run the page's own failure path, and `paid` did not move, so the very next `stalled` read the zone as
   refusing EVERYTHING and ended the session. One sentence, three losses, and from outside indistinguishable
   from a page that merely never finished loading a frame. */
function declineAnswer(id, reason) { return `decline-answer\t${id}\t${b64(reason)}`; }

/* THE FIRING DECISION IS NOT HERE ANY MORE, AND ITS ABSENCE IS THE DIFF RATHER THAN A DELETION.
 * Three constants stood in this space: `PROVENANCE_DECLINE`, a per-class refusal for every DERIVED and FORCED
 * park; `NAVIGATION_WIDENING`, a Set this file held; and `FORCED_NAVIGATION`, the sentence it refused a
 * navigation with. Every one of them was the RIGHT POLICY IN THE WRONG PLACE, and the proof is what the other
 * host was doing meanwhile: `bridge.js` fired every DERIVED and FORCED park uncredentialed while this file
 * declined all of them, and each zone's text explained itself perfectly. One question, two answers, neither of
 * them the policy — and the ONE thing that could not happen while it stayed that way is the thing this seam is
 * for: an origin a person widens is widened for the whole tool, not for whichever host they widened it in.
 * IT LIVES AT THE CHOKEPOINT NOW, WHICH IS WHERE CLAUDE.md PUTS IT: "the engine holds no network policy by
 * construction, so `safeFetch` decides, from the provenance the request declares beside its method and
 * credential state". This file loads `extension/lib/safe-fetch.js` VERBATIM into a realm of its own rather
 * than restating its rules, so the policy arrives here the same way the SOP, the CORS gate, the PNA guard and
 * the destructive-path deny list already do — `_firingRefusal` and its widening table, read by both hosts
 * because it is one table. `--explore <origin>` still exists and is still a person's sentence; it now writes
 * into that table (`ZONE.safeFetchWiden`) rather than into a Set this process alone could see.
 * AND IT NO LONGER COVERS NAVIGATIONS ALONE. The old comment gave a reason for that narrowness — "a
 * running-code FETCH has a second question this flag cannot answer (which CORB class the body is)" — and the
 * reason had already stopped being true: Fetch §2.2.5 "Requests"' DESTINATION rides every pending line and
 * `_destinationOf` answers the CORB question from it, for a park this zone has never seen. A rule kept alive
 * by a reason that has stopped being true is the stale-comment failure with a network policy attached, so it
 * goes out with the reason.
 * WHAT A REFUSAL STILL OWES THIS CHANNEL IS ITS WORDS, and it still gets them — `workFetch` declines with the
 * chokepoint's own `statusText`, which is the party that refused saying why, one zone further in than before.
 * AND THE SENTENCE THAT STOOD HERE IS RETIRED RATHER THAN DELETED, BECAUSE ITS REASONING IS WHAT A READER
 * RE-DERIVES. It read: "THE ONE COMBINATION THAT IS NEVER A SETTING REMAINS UNREACHABLE FROM THIS PROCESS BY
 * CONSTRUCTION — credentialed AND state-mutating AND forced … Both other conjuncts are false at every setting
 * of the widening, including its widest." The project owner has RETIRED that absolute (CLAUDE.md
 * §AND-THAT-ABSOLUTE-IS-RETIRED-BY-THE-PROJECT-OWNER): stripping the cookie does not make a request
 * uncorrelated with the person, because the authority can be in the ADDRESS — a presigned URL, a reset or
 * invite token, a signed webhook — and the address can have been DERIVED from a credentialed read. Nothing is
 * refused at every setting now; what replaces the rule is a per-signal, per-origin control a person decides.
 * TWO FACTS ABOUT THIS PROCESS SURVIVE THE RETIREMENT AND ARE WORTH KEEPING FOR WHAT THEY ACTUALLY SAY. It
 * has NO COOKIE JAR (Node's `fetch` has no cookie store, so `credentials:"include"` would attach nothing and
 * name a person who is not present), so the `cookies` signal reads `no` for every request it makes; and
 * `safe-fetch.js` is GET-only, so the `method` signal reads `GET`. Those are two ROWS of the control with
 * one value each here, which is a smaller and true claim — and it is the honest one, because it says nothing
 * whatever about the address-borne authority or the lineage rows, which this process cannot see either. */


async function main() {
  /* THE FLAGS ARE TAKEN OUT BEFORE THE POSITIONALS ARE COUNTED, so `--explore` may appear anywhere and the
     two addresses this command line carries cannot be confused for each other. An `--explore` with no value
     is REFUSED rather than ignored: the flag is a person authorizing a navigation, and one that authorized
     nothing while reading as though it had is the shape of permission this zone must never grant by accident.
     THE VALUE IS NORMALIZED TO AN ORIGIN through the URL parser, because that is what the comparison is
     against — a person who types `https://b.test/some/path` means the host, and a string compare against a
     serialized origin would silently authorize nothing. */
  /* THIS HOST STATES ITS WIDENING TABLE BEFORE IT READS A FLAG, AND IT STATES THE EMPTY LIST. The chokepoint
     holds "stated empty", "not yet stated" and "a read is coming" in three different fields, because the
     OTHER host genuinely passes through the third — its grants are in IndexedDB and come back
     asynchronously, so it hands the chokepoint that READ (`safeFetchEgressStating`) and every request awaits
     it, since a request answered inside that window would be refused with the policy's own word for "you did
     not permit this", said to somebody who did. This process has no such window and no such store: a command
     line is a sentence for ONE RUN, so "nobody has widened anything" is true here until `--explore` says
     otherwise, and saying it SYNCHRONOUSLY is what makes the third field `null` here and the wait a
     no-op — this host registers nothing because it has nothing to wait for. Saying it at all is also what
     makes every `--explore` below an ADDITION to a table that exists rather than the first write to one
     that does not.
     IT IS BEFORE THE LOOP AND NOT INSIDE IT, because a run with no `--explore` reaches the network exactly as
     one with three does, and a table stated only on the arm that carries a flag would leave the commonest
     invocation of this tool asserting at the chokepoint. */
  /* `{}` AND NOT `[]`, AND THE DIFFERENCE IS THE WHOLE MODEL: the table is keyed by ORIGIN and each entry
     is a per-SIGNAL map of permitted values, so an empty OBJECT is "nobody has permitted anything" while an
     empty ARRAY is the shape the previous single-switch control persisted — which the chokepoint refuses by
     name, because a bare origin in it meant "permit everything" including signals that did not exist when it
     was written. */
  ZONE.safeFetchEgressStated({});
  const positional = [];
  let paintDir = null;
  let ramShare = null;
  let attackerSite = null;
  for (let i = 2; i < process.argv.length; i++) {
    /* `--ram-share <permille>`: RAM pressure's share of each instance's limit (solver/engine.h's
       engine_set_ram_share), forwarded to every child as `--paint` is. Absent, the engine's default stands. */
    if (process.argv[i] === '--ram-share') {
      const v = process.argv[++i];
      if (v === undefined || !/^[0-9]+$/.test(v) || +v < 1 || +v > 1000) {
        console.error('[trusted] `--ram-share` takes RAM pressure\'s share of an instance\'s limit, a whole ' +
                      'number of permille from 1 to 1000.');
        process.exit(2);
      }
      ramShare = v;
      continue;
    }
    /* `--attacker-site <host>`: the site the person verifying controls, forwarded to every child: the host a
       request breakout reaches and a composed message origin sits under, so a live verify can serve it. Absent,
       the engine's `attacker.test` stands. It is refused by the extension's own parse (lib/attacker-site.js). */
    if (process.argv[i] === '--attacker-site') {
      const v = process.argv[++i];
      const refusal = ZONE.attackerSiteRefusal(v === undefined ? '' : v);
      if (refusal !== null) {
        console.error('[trusted] `--attacker-site` takes a lowercase domain of two or more labels the person ' +
                      'controls, such as attacker.example.org; ' + JSON.stringify(v) + ' is refused: ' + refusal);
        process.exit(2);
      }
      attackerSite = v;
      continue;
    }
    /* WHERE EACH INSTANCE WRITES AN IMAGE OF ITS OWN DOCUMENT. It is forwarded to every child rather than
       resolved per document HERE, because the thing that knows which document an instance holds is that
       instance: `test_forced.c`'s `--paint-dir` arm names the file after the document id this zone gave it,
       so one sentence from a person covers a session that provisions any number of them. The DIRECTORY is
       this zone's to name and not the child's to pick — SECURITY.md's shape is that the trusted zone
       provisions the untrusted one, and a path arriving on argv is stated where a path read out of the
       environment would be ambient. */
    if (process.argv[i] === '--paint') {
      const d = process.argv[++i];
      if (d === undefined) {
        console.error('[trusted] `--paint` was given no directory. The flag says WHERE an image of each ' +
                      'document this session drives is written, and one that names nowhere would have this ' +
                      'zone invent a path — a file nobody asked for, in a place nobody named.');
        process.exit(2);
      }
      paintDir = d;
      continue;
    }
    /* `--explore-signal <origin> <signal>=<value>`: one row of the table, the per-signal sentence the popup's
       rows say, written through `safeFetchPermit`. Both halves are a person's words, so each is asked of the
       chokepoint's own tests first and refused with its reason. */
    if (process.argv[i] === '--explore-signal') {
      const o = process.argv[++i], row = process.argv[++i];
      const eq = row === undefined ? -1 : row.indexOf('=');
      const origin = o === undefined ? null : URL.canParse(o) ? new URL(o).origin : o;
      const why = origin === null || eq < 0 ? 'it takes an origin and one `signal=value`'
        : ZONE.safeFetchWidenable(origin) ?? ZONE.safeFetchSignalUsable(row.slice(0, eq), row.slice(eq + 1));
      if (why !== null) {
        console.error(`[trusted] \`--explore-signal ${o ?? ''} ${row ?? ''}\` permits nothing: ${why}.`);
        process.exit(2);
      }
      ZONE.safeFetchPermit(origin, row.slice(0, eq), row.slice(eq + 1), true);
      continue;
    }
    if (process.argv[i] !== '--explore') { positional.push(process.argv[i]); continue; }
    const v = process.argv[++i];
    if (v === undefined) {
      console.error('[trusted] `--explore` was given no origin. The flag is a person authorizing this tool to ' +
                    'fire what a bundle only reaches past a FORCED gate at a host; one that names none ' +
                    'authorizes nothing, and accepting it would leave this zone reading as though a ' +
                    'permission had been granted.');
      process.exit(2);
    }
    /* AND IT IS WRITTEN INTO THE CHOKEPOINT'S OWN TABLE, WHICH IS THE WHOLE OF WHAT THE FLAG NOW DOES. It used
       to add to a Set this file held, so a widening said something about NAVIGATIONS made by this process and
       nothing about anything else — while the same word arriving on a pending line was refused by a second
       rule beside it. `ZONE.safeFetchWiden` is `safe-fetch.js`'s `_EXPLORED`, the table `_firingRefusal`
       reads, so one sentence from a person now covers every request this tool makes at that host: a
       navigation, a park, an XHR. The chokepoint validates the value (a tuple origin, never a URL and never
       an opaque `null`) and aborts on anything else, which is why nothing is checked here. */
    ZONE.safeFetchWiden(new URL(v).origin);
  }
  const target = positional[0];
  const bin = positional[1] || join(ENGINE, 'host', 'out', 'qjs-native-none');

  /* CREATED BY THE ZONE, BEFORE ANY CHILD EXISTS. The child `fopen`s a file inside it and says so if it
     cannot; making the DIRECTORY is this process's because this process is the one that named it, and a
     child that created directories would be the untrusted party choosing where this session's output lands.
     `recursive` also makes an existing directory a state rather than a failure, which is what a second run
     into the same place is. */
  if (paintDir !== null) mkdirSync(paintDir, { recursive: true });

  if (!target) {
    console.error('usage: node engine/trusted.mjs <url> [path-to-native-binary] ' +
                  '[--explore <origin>]... [--explore-signal <origin> <signal>=<value>]... [--paint <dir>]');
    process.exit(2);
  }
  if (!existsSync(bin)) {
    console.error(`[trusted] no native host at ${bin} — build it with \`node engine/build.mjs native\`. This ` +
                  'zone drives the SHIPPED ABI (main.c) through test_forced.c\'s `--abi` arm; there is no ' +
                  'second engine here to fall back to.');
    process.exit(2);
  }

  /* THE SEED, WHICH IS THE ONE REQUEST THIS ZONE ORIGINATES. It is OBSERVED by construction: a person named
     the address and nothing in any bundle derived it. Its record's address space is that same address's,
     because a top-level document a person names is its own private-network principal — which is what lets
     `http://localhost/…` reach the person's own loopback (normal web rules) while a public page may not, and
     it is `safe-fetch.js`'s rule rather than a decision taken here.
     UNCREDENTIALED, STATED — see this file's header: there is no cookie jar in this process, so the mode
     would name a person who is not present.
     AND `observed` IS STATED RATHER THAN LEFT OFF, which is the same sentence the first line of this comment
     already makes: a person typed this address. The chokepoint refuses a request whose grade it was not told
     (`_provenanceOf` is a CHECK), so there is no arm here that could take a default — but the word is also
     what the deny list is scoped by, and a seed is exactly the population that scoping is for. */
  /* AND `observed` FOR THE REACH GRADE TOO, WHICH IS THE SAME SENTENCE ABOUT A DIFFERENT ACT AND IS NOT A
     RESTATEMENT. No document issued this request — a person typed the address on this process's command
     line — so the context it is made from is the person's own act, which is the strongest grade there is and
     is what every document this run reaches is composed against. */
  /* The act is this zone's and no page's: a person named this address on a command line, and no analysed
     document exists yet when a seed is fetched. `actor: 'tool'` with `observed` for the request and for the
     document is what safe-fetch.js's seed arm admits; the page rule requires `page`. */
  const seed = await ZONE.safeFetch(target, { method: 'GET', body: null, destination: 'document', mode: 'navigate',
                                              provenance: 'observed', pinned: 'unpinned',
                                              actor: 'tool', driven: 'unstated', address: 'concrete',
                                              doc: observedDoc(target), credentialed: false });
  sayEgress('seed', 'GET', seed);
  const seeded = replyRecord(seed, 'the seed document');
  if (!seeded)
    throw new Error(`the chokepoint refused the seed: ${seed.statusText} — the document a session is rooted ` +
                    'at is the whole of this process\'s input, and there is no tree to build from nothing. ' +
                    'The refusal names its own ground (`blocked-scheme:`, `blocked-local-network:`, ' +
                    '`blocked-corb:<rule>:<type>`), which is the answer rather than a symptom of one');

  /* HTML §7.4.5 "Populating a session history entry" determines the loaded Document's ORIGIN over the
     RESPONSE'S URL — "set responseOrigin to the result of determining the origin given response's URL" — and
     Fetch §2.2.5 "Requests" makes that the LAST item of the URL list, not the address that was asked for. So
     the document is seated where its bytes came from, and every relative reference the page builds, every
     later SSRF principal and CORB comparison, is taken from that and never from `target`. Following the
     redirect chain happened inside the chokepoint, which is the only zone that can see it. */
  const docUrl = String(seeded.meta.urlList[seeded.meta.urlList.length - 1]);
  const docId = 'd1';

  /* ── THE ROUTING TABLE ────────────────────────────────────────────────────────────────────────────────────
     "Which instance holds which document" is the one fact only this zone has, and every line below is that
     fact being asked. It is a LIST scanned for an EXACT name and never a prefix match: a child document's name
     is prefixed by its creator's (`<creator>.<k>`) and the creator is precisely the instance that does NOT
     hold it — that is why the notice exists at all — so a prefix match routes a post straight back to its
     sender, which the engine catches at its arrival entry rather than silently performing. */
  const instances = [];
  const holderOf = (doc) => instances.find((i) => i.live && i.docs.includes(doc)) ?? null;
  /* The instance of one origin-keyed agent cluster, keyed as SECURITY.md keys it: (browsing context group,
     origin). A group is minted where a top-level traversable with no opener is, so a child, an auxiliary
     navigable with an opener and a top-level navigation stay in their creator's group, and a `noopener`
     popup, a swap and a seed each start one. */
  const clusterOf = (group, origin) =>
    instances.find((i) => i.live && i.group === group && i.origin === origin) ?? null;
  let groupSerial = 0;
  const newGroup = () => `g${++groupSerial}`;
  const loops = [];
  let serial = 0;
  /* THE ADDRESSES THIS SESSION HAS ALREADY PROVISIONED AN INSTANCE FOR OUT OF A ROUTE DECLARATION, and the
     serial that names them. Every flow that reaches a `pushState` declares, so one route arrives many times;
     a second PROCESS for one address would run one page twice under two heaps, which is the state
     SECURITY.md's one-instance-per-cluster rule exists to prevent. It is not §NO BOUNDS' visited-set: this
     driver is ONE PASS over one document, with no frontier, no value order and no re-visit — the extension's
     zone is where an address is ranked and legitimately fetched again, and it holds no set at all. */
  const seededRoutes = new Set();
  let seedSerial = 0;
  let heldSerial = 0;
  /* A document's principal: HTML §7.3.2.1 "Creating browsing contexts"' determine the origin returns a new opaque
     origin when its record carries the sandboxed origin browsing context flag, and the URL's origin otherwise,
     which is itself a new opaque origin, serialized "null", for a data: URL (URL §4.7 "Origin"). Either opaque
     one is this zone's "null:<n>" token (extension/lib/safe-fetch.js reads it as same-origin with nothing), unique per
     document, so clusterOf never joins it to an instance and it holds no session; the engine computes "null"
     from the same flag set (main.c's qjs_init). */
  let opaqueSerial = 0;
  const principalOf = (doc, url) =>
    ZONE.docRecordOpaque(doc) || new URL(url).origin === 'null' ? `null:opaque${++opaqueSerial}`
                                                                : new URL(url).origin;
  /* An origin as HTML serializes it to a page: an opaque one is "null" (§7.1.1), never this zone's token. */
  const stampOrigin = (o) => (o.includes('://') ? o : 'null');

  /* A FAILED PIECE OF WORK IS RAISED WHERE IT CAN BE READ AND NOT SWALLOWED WHERE IT HAPPENS. The work is
     started when the bill is announced and awaited a round or more later, so a rejection would otherwise sit
     unhandled for exactly as long as the engine keeps running — which is the window in which Node decides an
     unhandled rejection is a process-level event. */
  let fatal = null;
  const raise = (e) => { fatal = fatal || e; };
  /* HOW MUCH WORK THIS ZONE HAS STARTED AND NOT FINISHED. It is the difference between "nobody can be paid"
     and "nobody has been paid YET", and those take opposite actions: the first ends the session with the
     zone's reason, the second waits. Without it a fetch in flight for one instance would be read as a refusal
     by another that happened to stall while it was outstanding. */
  let busy = 0;

  /* WORK THIS ZONE COULD NOT ROUTE YET — a post or an operation naming a document no instance holds. HELD and
     retried rather than failed at first sighting, and the reason is a property of the CHANNEL rather than
     caution: the child announces its bill only when the bill CHANGES (test_forced.c's abi_announce), so a
     record this zone drops is never offered again, and a `windowproxy.post` legitimately outruns the
     `navigable.create` that names its target — the create is a notice and the load it needs is a network
     round trip. `route.mjs` learned the same thing the other way round and recorded it: a permanent verdict on
     a transient condition, measured before the thing it is about has happened. What IS a failure is a record
     still held when every instance has ended, and that is reported at the bottom where it is decidable. */
  const held = [];
  /* THE DOCUMENTS THIS ZONE REFUSED TO MAKE, by name, with the refusal. A refused `navigable.create` leaves the
     creator holding a WindowProxy for a document no instance will hold this session (a command line is a
     sentence for one run, so the refusal is final), and an operation or post naming it is declined with that
     reason rather than held: held, it parks its asker on a question no instance can be asked, and the stall
     reads as this zone refusing in silence (test_forced.c's abi_stalled). */
  const unmade = new Map();
  const refuseCreate = (e, name, reason) => {
    unmade.set(name, reason);
    e.ready.push(decline(reason));
    retryHeld();
  };
  const retryHeld = () => { for (let i = held.length - 1; i >= 0; i--) if (held[i].go()) held.splice(i, 1); };

  /* EVERY CROSS-AGENT OPERATION IN FLIGHT, BY THE TOKEN THIS ZONE MINTED. The token is the ZONE's rendezvous
     and never the asking flow's own request id, because an id is unique only inside the instance that minted
     it and two peers may hold the same number — which is exactly the fact only the routing zone has. */
  const reads = new Map();

  /* HTML §7.5.1 "Shared document creation infrastructure"'s TWELVE REMAINING FACTS FOR A TOP-LEVEL
     TRAVERSABLE ARE `engine/top_level_facts.mjs`'s, IMPORTED AT THE TOP OF THIS FILE. They are still written
     by the ZONE and not assumed by the child — the party that knows a document is at the top of its tree is
     the party that seated it — and what has changed is only that the zone reads them from one statement
     instead of holding one of five.
     THE ARGUMENT FOR EACH OF THE TWELVE MOVED WITH THEM RATHER THAN BEING COPIED, which is the point: this
     paragraph was the fullest statement of the set in the tree, and leaving it where ONE of five consumers
     could read it is the same defect as leaving the values here. The module states each section's own
     sentence, why every answer is POSITIVE rather than a blank, and — which no consumer could — why the
     ORDER is walked off `content.mojom.Renderer.Init` rather than written down. */

  /* …AND THE SAME FACTS FOR A PEER, TAKEN OFF THE CREATE NOTICE. Not one of them is derivable in the
     instance that will host the child — they are items of the CREATOR's §7.1.7 container plus three separate
     statements about the navigable's place in the creator's frame tree — which is the whole reason the notice
     carries them. The two POLICY texts are BASE64 fields because a raw CSP header field value may contain HTAB
     (RFC 9110 §5.5 "Field Values"), and they cross this channel base64'd for the same reason; every other
     field is an origin serialization, a §7.1.4 token, remote_object.c's tag-and-base64 identity, §4.1's
     feature tokens or a SPACE-joined origin list, none of which can contain a tab and each of which the
     engine asserts as much at the writer. §7.1.5's flag set is the one whose members are joined by COMMA
     rather than by SPACE, because that section's flag names CONTAIN spaces.
     Every index is navigable_notice.h's, through noticegen.mjs, and the two CSP texts are its BASE64 fields,
     read through its reader and re-encoded for this channel's own base64. The referrer policy and the
     opener are in this list in qjs_init's order. The provenance, the group and the two marks are not: they
     decide the load and which instance hosts it. */
  const C = NAVIGABLE_NOTICE.create, P = NAVIGABLE_NOTICE.provision;
  /* The flag set is the record's, not the notice's: the engine is handed the set this zone computed, so a
     notice that dropped a flag its creator's sandbox carries is not believed. */
  const createFacts = (f, doc) =>
    [f[C.topLevelUrl], b64(navigableNoticeField(C, f, 'policy')),
     b64(navigableNoticeField(C, f, 'policyReportOnly')), f[C.cspSelfOrigin], f[C.coep], f[C.coepEndpoint],
     f[C.coepReportOnly], f[C.coepReportOnlyEndpoint], f[C.referrerPolicy], f[C.parent], f[C.opener],
     f[C.containerPolicy], f[C.ancestorOrigins], f[C.frameOwner], ZONE.docRecordSandbox(doc)];

  /* PROVISION AN INSTANCE — one PROCESS per ORIGIN-KEYED AGENT CLUSTER, which is SECURITY.md's key and not
     "per document": a SAME-ORIGIN child is a second REALM in the creator's own heap and never reaches this
     zone at all (navigable.c's `child_in_this_agent` emits no notice for one), so everything that arrives
     here is a cluster this process does not host.
     THE SHAPE IS `wpt_runner.c`'s, WHICH IS WHY THERE IS NO SECOND ONE: that host already provisions a child
     with the child's NAME, ADDRESS, ORIGIN and POLICY over a pipe and stamps the child's origin from the
     parent. What differs is only which process is trusted — there the runner owns the network, here the
     parent does — and the record on the wire is this channel's `document` line rather than an argv. */
  /* …AND `referenced` IS THE ONE FACT OF THAT PROVISIONING THAT IS NOT ABOUT THE DOCUMENT. A document a peer
     holds a WindowProxy for may not run its timelines out: its last flow reports host-owed instead of
     finishing, so there is still somewhere for a `windowproxy.get` or a delivery to arrive
     (solver/engine.h's engine_set_referenced, reached through `qjs_set_referenced`). Without it a peer this
     zone provisioned ran its scripts, drained, closed — and the first cross-origin read its creator made
     arrived at a document with no timeline to answer in. The engine crashes there, at the far end, which is
     the right place for the crash and the wrong place for the fix: an instance exists because SOME OTHER
     AGENT created its navigable, and the party that knows that is the one holding the routing table.
     THE QUESTION IS "DOES ANOTHER INSTANCE HOLD A WINDOWPROXY FOR *THIS* DOCUMENT", AND IT IS ASKED PER ARM
     BECAUSE THE ANSWER IS NOT THE SAME FOR ALL FOUR. "The engine minted the name" is the tempting shortcut and
     it is WRONG for one of them: §7.1.3.2's swap mints a name too, and its step 10 note ("browsingContext will
     not be used by the new Document that we are about to create") DISCARDS the browsing context the creator's
     handle names — core/frame/browsing_context_group.c performs that discard and says in as many words that a
     read through the handle afterwards answers about the OLD document. So nothing holds a proxy for the
     swapped-TO document, and holding its frontier open would be waiting for a question that cannot be asked.
     BOTH ERRORS ARE SILENT AND THEY ARE NOT SYMMETRIC. Understating it drains a peer that was about to be
     read, and the crash lands in the ASKING instance's engine, one process away from the zone that decided
     it. Overstating it keeps a frontier alive until the session ends, which costs a process and truncates
     nothing. That is not a licence to guess high: it is why the rule is stated per arm with its reason, so
     the next arm has to answer the question rather than inherit an answer. */
  /* This zone's record of each document it provisioned (extension/lib/document-record.js): how the
     navigation reached it, its drive mark and its witness mark, joined with the creating document's record so
     a document inherits every mark above it. Written once per document, here and nowhere else; a second
     write is a refusal, because the record is the floor the chokepoint holds the engine's words to. */
  const docRecords = new Map();
  const recordDocument = (docId, doc) => {
    if (docRecords.has(docId))
      throw new Error(`the zone's record of ${docId} was written twice — it is written once, when the document ` +
                      'is provisioned, and every request it makes is judged against it');
    docRecords.set(docId, doc);
  };
  /* A top-level document provisioned by a navigation (a swap, a navigation into a peer, a declared route): the
     record `from` (issuedRecords) joined with the navigation's own words and no flags of its own, so it keeps
     the navigable's flags and can never be stronger than the documents that issued it. */
  const childDoc = (from, provenance, driven, pinned) =>
    ZONE.docRecordJoin(from, ZONE.docRecord(provenance, driven, pinned, NAVIGABLE_NOTICE.sandbox.none,
                                            ZONE.docRecordAddressSpace(from)));
  /* The record a request or notice from instance `e` is judged against, given the documents the engine names
     in `role` (lib/document-record.js's docRecordAskerRefusal): the meet of their records (docRecordOfAsker,
     docRecordMeet) as `{doc, refusal: null}`, or `{doc: null, refusal}` naming the first that is not a
     document of `e`, which refuses it. */
  /* The record of each auxiliary navigable an instance holds without this zone having provisioned it, composed
     at its `navigable.open` (docRecordAuxiliary), under the instance root it was recorded for. */
  const heldRecords = new Map();
  const askerRecord = (e, names, role) => {
    const lookup = (n) => {
      if (docRecords.has(n)) return e.docs.includes(n) ? docRecords.get(n) : false;
      const h = heldRecords.get(n);
      return h === undefined ? undefined : (e.docs.includes(h.root) ? h.doc : false);
    };
    const recs = [];
    for (const n of names) {
      const r = ZONE.docRecordOfAsker(n, lookup);
      if (r.refusal) return { doc: null, refusal: ZONE.docRecordAskerRefusal(role, r.refusal, n) };
      recs.push(r.doc);
    }
    return { doc: ZONE.docRecordMeet(recs), refusal: null };
  };
  /* The records a provisioning notice of instance `e` is judged by. `issuer` is the issuing document (HTML
     §7.4.2.2's sourceDocument, or the declaring document of a route), whose record the load is decided under.
     `minted` is the new document's name for a navigation, which the engine mints from the navigable's current
     document; that document's record joins the issuer's in `from`, so the new document keeps every flag and
     mark its navigable carries. A refusal names whichever of the two failed. */
  const issuedRecords = (e, issuer, minted) => {
    const iss = askerRecord(e, [issuer], 'issuer');
    if (iss.refusal) return { refusal: iss.refusal };
    if (minted === null) return { issuerDoc: iss.doc, from: iss.doc, refusal: null };
    const outgoing = ZONE.docRecordNameParent(minted);
    if (outgoing === null) return { refusal: ZONE.docRecordAskerRefusal('document', 'not-minted', minted) };
    const nav = askerRecord(e, [outgoing], 'navigable');
    if (nav.refusal) return { refusal: nav.refusal };
    return { issuerDoc: iss.doc, from: ZONE.docRecordJoin(iss.doc, nav.doc), refusal: null };
  };
  /* A refusal's words for this zone's decline records: the closed token's sentence, and the instance. */
  const askerRefusal = (e, refusal) => `${refusal.text}, as named by the engine of [${e.tag}]`;
  /* The address each provisioned document was created or navigated at, by name: what a later announcement under
     that name is checked against. */
  const createdAddress = new Map();
  /* A create, swap or navigation announcing a name this zone already holds an instance for. solver/world.c's
     world_mint_doc names a document by the history that created it, so every timeline replaying that history
     announces the same name and the instance holding it serves them all; a second instance would give one
     document two heaps, which SECURITY.md's one-instance-per-cluster rule forbids. At another address it is two
     documents claiming one identity, and is refused. A name whose instance has ended is still this zone's
     document: provisioning it again would give it a second heap and load it again, so the notice is declined.
     Answers whether the notice is settled here. */
  const noticeNameHeld = (e, kind, role, name, address) => {
    if (!holderOf(name)) {
      if (!docRecords.has(name)) return false;
      const was = instances.filter((i) => i.docs.includes(name)).map((i) => `[${i.tag}]`);
      e.ready.push(decline(`${kind} ${name} at ${address} — the instance this zone provisioned for that ` +
                           `document (${was.join(', ')}) is no longer live, and a document is provisioned once`));
      return true;
    }
    if (createdAddress.get(name) !== address)
      e.ready.push(decline(`${kind} ${name} at ${address} — ${askerRefusal(e,
        ZONE.docRecordAskerRefusal(role, 'readdressed', name))} (${createdAddress.get(name)})`));
    return true;
  };
  /* HTML §7.2.2.4's opener each navigable may carry, by this zone's own record: written where the navigable's
     creation reaches this zone (a provisioned or joined document, or `navigable.open` for one the engine holds)
     as the creator or null, keyed by document name with the instance root it was recorded under. An engine's
     opener claim is compared against it (docRecordOpenerClaim) and never provisioned beyond it. */
  const openerRecords = new Map();
  const recordOpener = (name, root, opener, refused = false) => openerRecords.set(name, { root, opener, refused });
  const openerLookup = (e) => (n) => {
    const r = openerRecords.get(n);
    return r === undefined ? undefined : (e.docs.includes(r.root) ? r : false);
  };
  /* The native facts with §7.2.2.4's opener replaced by a claim this zone has allowed. */
  const OPENER_FACT = TOP_LEVEL_FACT_NAMES.indexOf('openerNavigable');
  if (OPENER_FACT < 0) throw new Error('content.mojom.Renderer.Init declares no `openerNavigable` fact');
  const withOpener = (facts, token) => facts.map((v, i) => (i === OPENER_FACT ? token : v));
  /* The record of the document created at `url` from the navigable record `doc`: its policy container's IP
     address space is its response's, or `creator`'s (null for none) for a local-scheme one (Local Network
     Access §3.5), which bridge.js states on the analyze record. */
  const createdDoc = (doc, url, creator) =>
    ZONE.docRecordWithAddressSpace(doc, ZONE.safeFetchDocumentAddressSpace(url, creator));
  async function provision({ docId, url, origin, headers, bytes, facts, referenced, doc, creator, group, opener,
                             at, pathOrigin }) {
    if (!Number.isSafeInteger(pathOrigin) || pathOrigin < 0)
      throw new Error(`an instance was provisioned for ${url} with the path origin ${pathOrigin} — every caller ` +
                      'states where its reply clocks start on the cluster\'s line (extension/lib/reply-schedule.js)');
    /* The document's record, against which every request it asks is judged (askerRecord). Composed by the
       caller and recorded here, so an instance is never provisioned without one. */
    recordDocument(docId, createdDoc(doc, url, creator));
    if (opener !== null && (typeof opener !== 'object' || typeof opener.doc !== 'string' ||
                            typeof opener.origin !== 'string'))
      throw new Error(`an instance was provisioned for ${url} without this zone's record of its §7.2.2.4 ` +
                      'opener — null or the creating document and its origin — so a later navigation of it ' +
                      'would have nothing to bound its engine\'s opener claim by');
    recordOpener(docId, docId, opener);
    if (referenced !== 0 && referenced !== 1)
      throw new Error(`an instance was provisioned for ${url} without stating whether a peer holds a ` +
                      'reference into its document — the flag decides whether its timelines may finish, so ' +
                      'an unstated one is a peer that either drains before it is asked anything or waits ' +
                      'for a question nobody can ask, and neither is visible from here');
    if (typeof group !== 'string' || clusterOf(group, origin))
      throw new Error(`an instance was provisioned for ${url} ${typeof group !== 'string' ? 'naming no ' +
                      'browsing context group' : `in group ${group}, whose ${origin} cluster already has one`} ` +
                      '— an instance IS its (group, origin) agent cluster, so a second one splits one heap in ' +
                      'two and a missing group would merge every group of that origin into one');
    const args = ['--abi'];
    if (paintDir !== null) args.push('--paint-dir', paintDir);
    if (ramShare !== null) args.push('--ram-share', ramShare);
    if (attackerSite !== null) args.push('--attacker-site', attackerSite);
    const child = spawn(bin, args, { stdio: ['pipe', 'pipe', 'pipe'] });
    const e = {
      docId, docUrl: url, origin, child, group, referenced,
      /* Where this instance's reply clocks start on the cluster's line, which a message posted to it is placed by. */
      pathOrigin,
      /* Every document this instance holds: its root and each one joined into it (`join`). */
      docs: [docId],
      /* THE INSTANCE'S OWN NAME IN THIS ZONE'S NAMESPACE. A document NAME is stable by requirement (the
         routing depends on it) while an instance is one session of it, and a rendezvous token has to name the
         second: without the serial a resumed instance's request 1 would land on the rendezvous of the ended
         instance's request 1 and this zone would answer a question nobody asked. */
      tag: `${docId}/s${++serial}`,
      say: (rec) => child.stdin.write(rec + '\n'),
      ready: [], answered: new Map(), sends: new Map(),
      /* The answers this instance's sends are owed, by key (`owe`), the peer records it caused not yet given a
         due point (`crossSend`), and its clock on the cluster's timeline (extension/lib/reply-schedule.js), read
         at every `poll` and `stalled`. */
      owed: new Map(), unstamped: [], clock: ZONE.replyClock(at), streams: 0,
      /* The records other instances' reads owe this one (`crossSend`), delivered on the cluster's timeline. */
      inbox: [],
      /* How the answers were delivered, and the one wall-time fact this zone reports: how long polls waited for
         a peer to pass their clock (`sayDelivery`). */
      delivery: { polls: 0, stalls: 0, delivered: 0, streamed: 0, pollWaits: 0, pollWaitMs: 0,
                  skipped: 0 },
      /* The responses this zone fetched for this instance's navigations and holds for a destination instance,
         by the token its `peer` answer named; taken by the `navigable.navigate` that names it. */
      held: new Map(),
      stalled: false, live: true, result: null, results: 0, quantum: null,
      /* How much of this cluster's partition of the product's known identities the child has been handed
         (extension/lib/novelty-set.js's noveltyOwed advances it). */
      novelty: new Map(), noveltyCounted: new Map(),
      /* WHAT THE FRONTIER LOOKED LIKE WHILE THIS INSTANCE WAS STILL RUNNING — see `onLine`'s census arm. The
         COUNT is the load-bearing member and not the numbers: a killed run's result document does not exist,
         so the only thing that separates a run that explored thousands of worlds from one wedged on a single
         member is the SERIES this instance wrote before it died. `firstLive`/`lastLive` are @COLD's `live`,
         which solver/cold.h declares as "live members of the frontier" — a GAUGE, so it states what was true
         at one instant and the two are never differenced into a rate. */
      census: { n: 0, byMarker: new Map(), firstLive: null, lastLive: null },
      /* BOTH HALVES OF HOW A CHILD ENDED, BECAUSE ONE OF THEM IS THE ONLY WAY AN ABORT IS VISIBLE FROM HERE.
         Node's `close` carries `(code, signal)` and a process killed by a signal has code `null`; taking the
         first argument alone therefore reported a `SIGABRT` — which is what every DCHECK in the engine ends
         as — as the string "null", indistinguishable from an ordinary exit this zone could not read. The
         engine's whole verification story is that its asserts fire loudly, and the party relaying that was
         erasing the one field that says one fired. */
      closed: new Promise((res) => child.on('close', (code, signal) => res({ code, signal }))),
      /* The first check.h record (`@WHY` for a DCHECK, `@E` for a CHECK) the child wrote on stderr, which is
         forwarded unchanged: `ended` names it, so an abort from a CHECK is not read as one that printed
         nothing. */
      abort: null,
    };
    {
      let tail = '';
      child.stderr.setEncoding('utf8');
      child.stderr.on('data', (chunk) => {
        process.stderr.write(chunk);
        if (e.abort !== null) return;
        tail += chunk;
        let nl;
        while (e.abort === null && (nl = tail.indexOf('\n')) >= 0) {
          e.abort = abortRecord(tail.slice(0, nl));
          tail = tail.slice(nl + 1);
        }
        if (e.abort !== null) tail = '';
      });
    }
    child.stdout.setEncoding('utf8');   /* a StringDecoder, so a multi-byte character split across two chunk
                                           boundaries is not two replacement characters — the @RESULT line is
                                           the engine's own JSON and carries whatever a page put in it */
    /* A CHILD THAT ABORTS CLOSES THIS PIPE UNDER A ROUND THAT IS ALREADY BEING WRITTEN, and an unhandled
       `error` on a Node stream is a PROCESS-LEVEL throw — so the zone died of `write EPIPE` with a Node stack
       standing exactly where the child's own `@WHY` had just explained itself. That is the worst possible
       ordering: the engine names the invariant it broke, and the party whose job is to report it replaces the
       naming with an IO symptom of the naming. The race is not orderable away either — `live` goes false when
       the child's STDOUT ends, and a round queued before that arrives after it — so it is handled rather than
       avoided. The instance is marked dead and the reason RECORDED, never swallowed: the per-instance report
       at the bottom is what says an instance produced no `@RESULT`, and this is why. */
    child.stdin.on('error', (err) => {
      e.live = false;
      e.channelError = err;
      console.error(`[trusted] the channel to instance [${e.tag}] at ${e.docUrl} failed while this zone was ` +
                    `writing a round to it: ${err.code || err.message}. The instance's own words are above ` +
                    'this line — its stderr is this process\'s — and they are the diagnosis; this is the ' +
                    'pipe noticing afterwards.');
    });
    /* What every earlier instance of this cluster emitted, ahead of the document so its parse is judged too. */
    noveltyHand(e);
    /* The arrival rides last (solver/engine.h's engine_set_arrival) and is the record itself, so the marks every
       timeline starts with and the floor this zone holds its requests to are one statement. */
    e.say(['document', url, docId, b64(fieldLines(headers)), b64(bytes), ...facts,
           String(referenced), ZONE.docRecordArrival(doc)].join('\t'));
    instances.push(e);
    loops.push(drive(e));
    retryHeld();
    flush();
    return e;
  }

  /* ONE ANSWER PER OWED REQUEST — keyed on what the request IS, and per INSTANCE because two instances
     legitimately park on the same address. Membership means AN ANSWER IS OWED AND HAS NOT BEEN WRITTEN, which
     is what makes a re-announcement while the work is in flight cost nothing; a key is released by the write
     that pays it (`flush`), never by the work completing, because the child re-announces the moment it is let
     go and an early release would have this zone fetch the same address twice for one park.
     A pair returns to the bill only as a FRESH park: the join lists only unanswered records, and engine_provide
     fills every record of the pair, so none survives its answer. A key must not be a permanent memo either, or a
     fresh park would never be worked. A park dropped unanswered (its flow sold at the RAM floor, retired or
     released) is withdrawn with `fetch.cancel`, which takes the key and its owed answer back, so an answer is
     written only while a park awaits it; engine_provide asserts that. */
  const track = (e, key, work) => {
    busy++;
    const done = work.then((v) => v, raise).then(() => { busy--; retryHeld(); flush(); });
    e.answered.set(key, done);
    return done;
  };

  /* The answer a send is owed, created when the send is first worked: its key, its announcement ordinal (the
     order a round writes landed answers in) and its record (null until the work produces one). A read writes it
     once it has landed (`landedOwed`); the engine decides where on the asking flow's path it arrives. */
  const owe = (e, key) => {
    if (e.owed.has(key))
      throw new Error(`instance [${e.tag}] is owed a second answer for \`${key}\` while the first is unwritten — ` +
                      'a send is worked once per park (`answered`), so this is that dedup broken');
    const entry = ZONE.replyStreamOpen({ key, ordinal: ZONE.replyClockOrdinal(e.clock), rec: null,
                                         stream: null, head: null, chunks: null, end: null });
    e.owed.set(key, entry);
    return entry;
  };
  const answerOwed = (entry, rec) => {
    if (entry.rec !== null)
      throw new Error(`the send \`${entry.key}\` was answered twice — each work function settles once`);
    entry.rec = rec;
    ZONE.replyStreamSettle(entry);
  };
  /* A piece of a streamed send's body (safeFetch's `onChunk`): kept for the record it belongs to, and the read
     may land a record a stalled instance waits for. */
  const bodyChunk = (e, entry) => (chunk) => {
    if (e.owed.get(entry.key) !== entry) return;
    ZONE.replyStreamChunk(entry, Buffer.from(chunk));
    flush();
  };
  /* A streamed send's record now owed, as the lines that write it (solver/reply_body.h). Record 1 is the head
     with the first record's bytes: a `provide` whose reply carries the `stream` token, or the whole answer when
     it is also the last and the body ended normally (or no head arrived). Each later record is a `body` line
     with that record's bytes (ZONE.replyStreamPiece), the last stating how the body ended. */
  const streamLines = (x) => {
    const last = ZONE.replyStreamLast(x), k = x.record;
    const bytes = ZONE.replyStreamPiece(x);
    const piece = b64(Buffer.from(bytes.buffer, bytes.byteOffset, bytes.byteLength));
    const endMeta = () => b64(x.end.state === 'end' ? x.end.computedType : x.end.reason);
    if (last && x.end === null)
      throw new Error(`the streamed send \`${x.key}\` settled with no end state — workFetch states one with ` +
                      'every answer it settles a streamed send with');
    if (k === 1) {
      if (last && (x.end.state === 'end' || x.head === null)) return [x.rec];
      const head = { status: x.head.status, statusText: x.head.statusText,
                     headers: Object.entries(x.head.headers), urlList: x.head.urlList, type: x.head.type,
                     stream: x.stream };
      /* A head is a send's (`how`), and `reach` is the asking documents' record's, kept from the issue. */
      const lines = [['provide', ...x.pair, 'sent', x.reach, b64(JSON.stringify(head)), piece].join('\t')];
      if (last) lines.push(['body', x.stream, x.end.state, '', endMeta()].join('\t'));
      return lines;
    }
    return [['body', x.stream, last ? x.end.state : 'more', piece, last ? endMeta() : ''].join('\t')];
  };
  /* A read's stated work: a decimal that never decreases (test_forced.c's `abi_read_work`). It stamps every peer
     record caused since the last read, since nothing runs between a notice and the read that follows it. */
  const readAt = (e, verb, field) => {
    if (!/^(0|[1-9][0-9]*)$/.test(field) || !Number.isSafeInteger(Number(field)))
      throw new Error(`instance [${e.tag}] wrote \`${verb}\` with the work \`${field}\`, which is not a ` +
                      'decimal count — every read states the engine work it was written at');
    const refusal = ZONE.replyClockRead(e.clock, Number(field));
    if (refusal !== null) throw new Error(`instance [${e.tag}]'s \`${verb}\` ${refusal}`);
    for (const entry of e.unstamped.splice(0)) entry.due = ZONE.replyClockDue(e.clock);
    clockMoved();
  };
  /* The owed answers the wire has produced (a streamed one's record now owed), in the order a read writes them. */
  const landedOwed = (e) => [...e.owed.values()].filter((x) => ZONE.replyStreamLanded(x))
                                                .sort((a, b) => a.ordinal - b.ordinal);

  /* The cluster's timeline. Every instance's clock is a point on it (its origin is where it was provisioned), so
     a record one instance's read causes in another is due a latency after the causing read, on that one line.
     An instance at time T may be written the records due at or before T only once no instance can still cause
     one: every other instance's next read is at or after its floor (`clusterFloors`), and what it causes there
     is due a latency later. */
  /* The origin of an instance provisioned by `e`'s notice: a latency after `e`'s last read, which precedes the
     read that follows the notice, so no record of the new instance can be due before what that read allowed. */
  const spawnedAt = (e) => ZONE.replyClockFloor(e.clock) + ZONE.PEER_RECORD_LATENCY_WORK;
  /* A record `from`'s notice causes in instance `to`: written at `to`'s first read at or after `from`'s next
     read plus the latency. A record for `from` itself goes out at that next read (`ready`). */
  const crossSend = (from, to, rec) => {
    if (from === to) { to.ready.push(rec); return; }
    const x = { key: `x:${from.docId}`, from: from.docId, ordinal: ZONE.replyClockOrdinal(from.clock), due: null,
                rec };
    /* An instance that has ended reads no more, so what it causes is due a latency after its last read. */
    if (from.live) from.unstamped.push(x);
    else x.due = ZONE.replyClockFloor(from.clock) + ZONE.PEER_RECORD_LATENCY_WORK;
    to.inbox.push(x);
  };
  const stampedDues = (i) => i.inbox.filter((x) => x.due !== null).map((x) => x.due);
  /* The earliest time each live instance's next read can state. A running instance reads at or after its
     clock. A stalled one runs again only when written something: at its earliest stamped due point, or when a
     peer's record reaches it a latency after that peer's own floor, whichever is first; and never before its
     clock. An owed answer the wire produces later wakes it at no point of this timeline: `flush` first moves its
     clock to the latest point a live peer stands at, which no floor here is above. Relaxed to the fixed point,
     which a positive latency reaches in at most one pass per instance. */
  const clusterFloors = () => {
    const live = instances.filter((i) => i.live);
    const top = Math.max(0, ...live.filter((i) => i.clock.work !== null).map((i) => ZONE.replyClockNow(i.clock)));
    const lb = new Map(live.map((i) => [i, !i.stalled || i.ready.some(pays) ? ZONE.replyClockFloor(i.clock)
                                         : landedOwed(i).length ? Math.max(top, ZONE.replyClockFloor(i.clock))
                                         : Infinity]));
    for (let pass = 0; pass <= live.length; pass++) {
      let moved = false;
      for (const s of live) {
        if (lb.get(s) !== Infinity && !s.stalled) continue;
        let v = Math.min(Infinity, ...stampedDues(s));
        for (const j of live) if (j !== s) v = Math.min(v, lb.get(j) + ZONE.PEER_RECORD_LATENCY_WORK);
        v = Math.max(v, ZONE.replyClockFloor(s.clock));
        if (v < lb.get(s)) { lb.set(s, v); moved = true; }
      }
      if (!moved) break;
    }
    return lb;
  };
  /* Whether instance `t` may be written every record due at or before `at`: no other instance can still cause
     one. */
  const clusterSafe = (t, at) => {
    for (const [i, v] of clusterFloors()) if (i !== t && !(v + ZONE.PEER_RECORD_LATENCY_WORK > at)) return false;
    return true;
  };
  /* Reads waiting for `clusterSafe` at their own clock, re-asked whenever a clock or a stall moves; a stalled
     instance is re-asked by `flush`. */
  const clusterWaiters = [];
  const clusterWait = (t) => new Promise((res) => {
    if (clusterSafe(t, ZONE.replyClockNow(t.clock))) res(); else clusterWaiters.push({ t, res });
  });
  const clockMoved = () => {
    for (let k = clusterWaiters.length - 1; k >= 0; k--) {
      const w = clusterWaiters[k];
      if (!w.t.live || clusterSafe(w.t, ZONE.replyClockNow(w.t.clock))) { clusterWaiters.splice(k, 1); w.res(); }
    }
  };
  /* The inbox records due at `t`'s clock. */
  const dueInbox = (t) => t.inbox.filter((x) => x.due !== null && x.due <= ZONE.replyClockNow(t.clock));

  /* WHICH KEYS NAME A REQUEST AND WHICH NAME A RECORD, STATED ONCE — the two have different lifetimes and the
     difference is the whole of the correction above. A `req:<id>` names ONE record (the id is the rendezvous
     inside that instance, minted per request), so it can never be re-announced after it is answered; a
     `<method><TAB><url>` names a REQUEST that any number of records may park on, so it can. They are told
     apart by a TAB rather than by a convention that could drift: RFC 9110 §5.6.2 "Tokens" excludes it from a
     method and URL Standard §4.4 "URL parsing" removes every ASCII tab from an address, so a fetch key always
     holds exactly one and a request key can hold none. */
  /* `id` is a park's identity in the order the engine's entries take it: method, mode, referrer policy,
     referrer, header list digest word, body digest word, address. */
  const fetchKey = (id) => id.join('\t');
  const isFetchKey = (key) => key.includes('\t');

  /* A DOCUMENT LOAD, WHICH IS A DIFFERENT DECISION FROM A FETCH AND IS MADE HERE FOR BOTH OF ITS CALLERS —
     §7.4.5's load for a navigable this instance holds, and the load that roots a PEER. Both are HTML §7.4.5
     "Populating a session history entry"'s create-navigation-params-by-fetching, both are GETs, and the whole
     of what separates them is which instance the bytes end up in.
     THE DECISION IS READ OFF THE RECORD. Every record that reaches this function states what the navigation
     is evidence of, whose act it is and whether its path chose a witness — the create notice, §7.1.3.2's
     swap, the load job's own `document.fetch` and a route declaration — and the chokepoint answers each
     grade for itself: its default fires the page's own `unpinned` navigation by the rule it applies to the
     page's `fetch()`, and every other grade waits on the per-origin widening.
     A LOAD THAT DID NOT LOAD IS A DOCUMENT TOO. `replyRecord` answers null for the chokepoint's status 0 — a
     blocked scheme, a private target, a refused read — and HTML still gives that navigable a Document: the
     empty byte sequence is the `about:blank`-shaped one the engine's own child_document builds. The ADDRESS
     is then the one that was asked for, because a refusal has no response URL to have been redirected to, and
     saying so is a fact about this zone's own network rather than a field filled to satisfy a reader. */
  /* `driven` is the engine's drive mark for this navigation (`driven`/`undriven`, off the same record as
     `provenance`): the chokepoint's `actor` row reads it, so a drive's navigation is this tool's act. `pinned`
     is the witness mark off that record, which the navigation default reads.
     `fromDoc` is this zone's record of the document issuing this navigation, a different fact from
     `provenance`: the engine's words describe this navigation act, and the record describes a load this zone
     performed before the issuing document existed. The chokepoint reads both, and the record is the floor.
     The document this produces is recorded under neither alone but under their join (childDoc), composed by
     the caller at `provision`. */
  /* The response a provision record (`navigable.swap`, `navigable.navigate`) loads its document from: the one
     this zone holds for the record's token, taken once and only by the instance it was fetched for and at an
     end of its redirect chain (the address asked for, or the response's URL), or for `-` a load of the address
     under the record's own words. */
  async function provisionLoad(e, f, what, fromDoc) {
    const P = NAVIGABLE_NOTICE.provision;
    /* The record's request for `-` (HTML §7.4.5 step 6's POST resource included); `-` for a held one. */
    const request = f[P.held] === '-' ? documentRequestOf(f[P.method], f[P.contentType], f[P.body])
      : f[P.method] === '-' && f[P.contentType] === '' && f[P.body] === '-' ? null
      : 'a request restated for a held response';
    if (typeof request === 'string')
      throw new Error(`${what} states ${request}: \`${f[P.method]}\` for the held response \`${f[P.held]}\``);
    if (f[P.held] === '-')
      return navigate(f[P.address], e.docUrl, what, f[P.provenance], f[P.driven], f[P.pinned], fromDoc, request);
    const h = e.held.get(f[P.held]);
    if (!h || (h.address !== f[P.address] && h.loaded.url !== f[P.address]))
      return { declined: `${what} — it names the held response \`${f[P.held]}\`, which this zone holds for ` +
                         `no navigation of instance [${e.tag}] to ${f[P.address]}` };
    e.held.delete(f[P.held]);
    return h.loaded;
  }
  async function navigate(url, fromDocUrl, what, provenance, driven, pinned, fromDoc, request) {
    const abs = new URL(url, fromDocUrl).href;
    /* Fetch §4.3 "Scheme fetch"'s "data" arm, as bridge.js's navigationLoad takes it: the bytes are in the URL
       and the load reaches no other party, so neither the egress question below nor safeFetch is asked. */
    if (new URL(abs).protocol === 'data:') {
      const data = replyRecord(await ZONE.safeFetchSchemeData(abs), `${what} ${abs}`);
      if (!data) return { url: abs, headers: [], bytes: Buffer.alloc(0), reply: null, how: 'answered-locally' };
      return { url: abs, headers: data.meta.headers, bytes: data.bytes, reply: data.meta, how: 'answered-locally' };
    }

    /* THE PROVENANCE IS THE WHOLE DECISION AND IT IS STATED BY THE CALLER, never derived here, and one whose
       provenance is NOT ESTABLISHED crashes at the decision rather than proceeding.
       THIS CARRIED A QUOTATION AND IT WAS A PARAPHRASE INSIDE QUOTATION MARKS, WHICH IS THE ONE FORM THAT
       BORROWS AUTHORITY THE WORDS NEVER EARNED — kept here rather than deleted because the paragraph above
       is what a reader re-derives it from. It read §Attacker-sources: "an OBSERVED or DERIVED address is
       navigated freely, a FORCED one is the deliberate per-origin widening". The SECTION is right and the
       STRING is in no revision of that file — `git show origin/main:CLAUDE.md | grep -c` answers 0 for it
       against 1 for `deliberate per-origin widening` as a control — the real sentence being "An OBSERVED or
       DERIVED address is one the app's own code computed from real inputs and a person could have reached,
       and it is navigated freely". And the SUBSTANCE is false of this host's own table: see the paragraph
       above for the measurement and for which of CLAUDE.md's two sentences the arms implement.
       `null` WAS A FOURTH ANSWER HERE — "the record does not state it" — AND IT IS GONE WITH THE RECORDS THAT
       COULD NOT STATE IT. It was an honest description of a gap and it had exactly the failure mode a
       tolerated absence has: `navigable.create`, `navigable.swap` and `document.fetch` all passed it, so the
       arm below refused every child navigable and every peer this zone was ever told about, at every origin
       nobody had widened, which is every origin by default — and the refusal read as a policy working rather
       than as a capability missing. All three records carry the word now (core/frame/navigable.c and
       core/frame/browsing_context_group.c).
       BOTH THE ENUMERATION AND THE WIDENING ARE THE CHOKEPOINT'S NOW, AND THE CRASH IS STRICTLY STRONGER FOR
       IT. This function held a `throw` over the vocabulary and an arm over the widening; both are gone into
       `safe-fetch.js`, where `_provenanceOf` is a `CHECK` — fatal in dev AND release, because the arm an
       unstated grade falls to is the one that spends the network — and `_firingRefusal` reads the one
       widening table both hosts share. So the crash §Attacker-sources asks for still happens, at the line
       that opens the socket, for BOTH hosts, and this file no longer has a copy of it to drift.
       WHAT IS ASKED HERE IS NOT THE POLICY BUT THE SHAPE OF THIS CHANNEL'S ANSWER, and the two are different
       questions. A refusal the NETWORK made — a blocked scheme, a private target, a refused read — leaves a
       navigable that EXISTS and shows an error page: `replyRecord` answers null and the empty byte sequence
       below is HTML's own Document for it. A refusal this ZONE made is not that; nothing is provisioned at
       all, and the creating engine is told so with the reason, because `abi_report_declines` is the only
       thing that will ever print why a peer does not exist. `safeFetchFiringRefusal` is `_firingRefusal`
       itself, asked by a caller that needs the GRADE in order to say which — never a second copy of the rule,
       and never a string match on the `statusText` the same refusal would arrive in one call later. */
    /* `document` and the record's witness mark: the same facts the load below states. */
    /* A FACTS OBJECT AND NOT A POSITIONAL LIST, for the reason the chokepoint states at its own door: the
       signal set GROWS, and a positional call is where adding one shifts every operand after it silently —
       which this project has paid for once, at that file's own post-redirect gate. `credentialed: false` is
       what this host's navigate actually performs and is stated rather than omitted, because a hypothetical
       answered from fewer facts than the real request states is a permission question about a different
       request. */
    /* `page` — THE NAVIGATION WAS INITIATED BY THE ANALYSED DOCUMENT'S OWN CODE, which is the question this
       row asks; the grade beside it says what that code's PATH is evidence of, and the two are independent.
       Stated on the hypothetical as well as on the load below, because a permission question answered from
       fewer facts than the real request states is a question about a different request. */
    const refusal = ZONE.safeFetchFiringRefusal({ url: abs, destination: 'document', provenance,
                                                  pinned, doc: fromDoc, actor: 'page', address: 'unstated',
                                                  bodyClass: request.bodyClass, method: request.method, driven,
                                                  credentialed: false, headers: request.headers });
    if (refusal)
      return { declined: `${what} ${abs} — a DOCUMENT LOAD this origin's egress policy refuses on ` +
                         `\`${refusal}\`, which names the SIGNAL and the VALUE that held it rather than a ` +
                         'score. CLAUDE.md §AND-THAT-ABSOLUTE-IS-RETIRED makes the control per-signal and ' +
                         'per-origin ("the person decides which combinations their origin allows"), so this ' +
                         'is the policy\'s ANSWER rather than a capability that is missing. Pass `--explore ' +
                         '<origin>` to widen it, and note what that obliges: §@H makes the reply to a forced ' +
                         'request evidence about what a server says to a request no client makes, so its ' +
                         'values are carried as FORCED and never merged into the observed pool. Until then ' +
                         'the address is an @H `navigation` row at the grade of the path that named it ' +
                         '(core/frame/navigable.c records it before this policy is asked)' };
    /* Fetch §2.2.5's `document` DESTINATION — this is HTML's navigate algorithm's own fetch, which is that
       section's own `document` row. Not script-like, so no CORB: an HTML parser is what reads these bytes. */
    /* AND THE RECORD'S WITNESS MARK — the same word the refusal ask above this call states, because a grade
       asked one way and a request made another way is the second copy of the rule. */
    /* AND THE ISSUING DOCUMENT'S RECORD, WHICH IS `fromDoc` AND NOT THE JOIN — the question the
       chokepoint asks is about the document this request was made FROM, and for a navigation that is the
       document that initiated it. The join names the document this load will PRODUCE, which is a different
       document and is stated where that one is provisioned. Stating the join here would answer a permission
       question about a document that does not exist yet. */
    /* A header list is stated only where the request has one: safeFetch refuses a null one. */
    const raw = await ZONE.safeFetch(abs, { method: request.method, body: request.body, bodyClass: request.bodyClass,
                                            ...(request.headers === null ? {} : { headers: request.headers }),
                                            destination: 'document', mode: 'navigate',
                                            provenance, pinned, doc: fromDoc, actor: 'page', driven,
                                            address: 'unstated', credentialed: false });
    sayEgress(what, request.method, raw);
    /* A decline after the policy above (the wire went silent, `wire-idle`) loads nothing either. */
    if (raw.refusal && raw.refusal.kind === 'decline') return { declined: `${what} ${abs} — ${raw.refusal.reason}` };
    const rec = replyRecord(raw, `${what} ${abs}`);
    /* HTML §7.4.5 determines the loaded Document's ORIGIN over the RESPONSE'S URL — "set responseOrigin to the
       result of determining the origin given response's URL" — and Fetch §2.2.5 "Requests" makes that the LAST
       item of the URL list. Only this zone followed the redirect chain, so only this zone can say where the
       bytes came from, and the principal every cross-origin check in that document is written against is
       taken from it and never from the address the creating engine asked for. */
    /* `reply` is the record a `document.fetch` answer carries (null for a network error) and `how` the word the
       engine records it under. */
    if (!rec) return { url: abs, headers: [], bytes: Buffer.alloc(0), reply: null, how: 'unknown' };
    return { url: String(rec.meta.urlList[rec.meta.urlList.length - 1]), headers: rec.meta.headers,
             bytes: rec.bytes, reply: rec.meta, how: 'sent' };
  }

  /* XHR §3.5.6 "The send() method"'s fetch, answered by request id as extension/bridge.js's `fetchedXhr` does.
     The record is xml_http_request.c's `xhr_request_op`; the origin is this zone's record of the instance, and
     `doc` the asking document's record (askerRecord). A
     policy refusal is a decline, which the engine forks into a waiting arm and a failure arm; a network
     refusal is §3.5.6's network error, an answer with no body, so the page's XHR runs its error steps. */
  const workXhr = async (e, id, doc, record, send) => {
    /* Every answer leaves through here into the send's owed entry, so a cancelled send's never reaches the
       engine (`fetch.cancel`). */
    const settle = (rec) => {
      if (send.cancelled) return;
      answerOwed(send.entry, rec);
    };
    const q = JSON.parse(record);
    for (const k of ['method', 'url', 'credentials', 'mode', 'provenance', 'pinned', 'driven', 'address'])
      if (typeof q[k] !== 'string' || q[k] === '')
        throw new Error(`the engine's xhr.send record states no \`${k}\` — xhr_request_op writes every field`);
    if (!ZONE.safeFetchHeaderListIs(q.headers))
      throw new Error("the engine's xhr.send record carries no header list of [name, value, class] entries — " +
                      'xhr_request_op writes one');
    if (typeof q.useCorsPreflight !== 'boolean')
      throw new Error("the engine's xhr.send record states no use-CORS-preflight flag — xhr_request_op writes one");
    if (!REFERRER_POLICIES.includes(q.referrerPolicy) || typeof q.referrer !== 'string' ||
        (q.referrer !== 'no-referrer' && !URL.canParse(q.referrer)))
      throw new Error("the engine's xhr.send record states no Referrer Policy §3 referrer policy, or a referrer " +
                      'that is neither "no-referrer" nor a URL — xhr_request_op writes both');
    if (q.mode !== 'cors')
      throw new Error(`the engine's xhr.send record states the mode \`${q.mode}\` — XHR §3.5.6 "The send() ` +
                      'method" builds every request in cors mode');
    const body = requestBodyOf(q);
    if (typeof body === 'string') throw new Error(`the engine's xhr.send record's ${body} — xhr_request_op writes it`);
    const abs = new URL(q.url, e.docUrl).href;
    /* A send the engine withdrew mid-body throws out of safeFetch's body read; nobody is owed that answer. */
    let raw;
    try {
      raw = await ZONE.safeFetch(abs, { pageOrigin: e.origin, method: q.method, body: body.body, destination: '',
                                        ...(body.body === null ? {} : { bodyClass: body.bodyClass }),
                                        mode: q.mode, provenance: q.provenance, pinned: q.pinned, driven: q.driven,
                                        address: q.address, actor: 'page', doc, credentialed: false, signal: send.controller.signal,
                                        credentials: q.credentials, useCorsPreflight: q.useCorsPreflight,
                                        headers: q.headers.length ? q.headers : undefined,
                                        identity: await ZONE.pageRequestIdentity(stampOrigin(e.origin), e.docUrl, 'engine:' + e.docId, abs,
                                                                           q.credentials, q.mode,
                                                                           q.referrerPolicy, q.referrer) });
    } catch (err) {
      if (send.cancelled) return;
      throw err;
    }
    sayEgress(e.tag, q.method, raw);
    if (raw.refusal && raw.refusal.kind === 'decline') {
      settle(declineAnswer(id, raw.refusal.reason));
      return;
    }
    /* A send's answer is a `reply` (qjs_host_reply): the record whole, how it was produced and the asking
       document's reach, which the engine records it under, as a `provide` states them. */
    const rec = replyRecord(raw, `the XMLHttpRequest ${abs}`);
    const meta = rec ? rec.meta : { status: 0, statusText: raw.statusText, headers: [] };
    settle(['reply', String(id), rec ? 'sent' : 'unknown', doc.reach, b64(JSON.stringify(meta)),
            rec ? b64(rec.bytes) : ABSENT].join('\t'));
  };

  const workFetch = async (e, id, judged, destination, initiator, provenance, pinned, driven, credentials,
                           address, askers, content, send) => {
    const [method, mode, referrerPolicy, referrer, , , url] = id;
    const abs = new URL(url, e.docUrl).href;
    /* Every answer this function has leaves through one door into the send's owed entry: a method refusal,
       the two shapes of a firing refusal, and the reply. The key is released when a read writes the entry
       (`payRound`), because the pair is still owed while its answer is only produced. A cancelled send's
       answer never reaches the engine: no flow is owed it (`fetch.cancel`). */
    const settle = (rec) => {
      if (send.cancelled) return;
      answerOwed(send.entry, rec);
    };
    /* THE PRODUCER'S VOCABULARY, CHECKED BEFORE IT IS ACTED ON. solver/engine.h declares exactly two initiator
       tokens and exactly three provenance tokens, and an unknown one would be routed by whichever arm of the
       tests below happened to be written as the else — which is the defaulted-field defect landing on a
       firing decision. */
    if (initiator !== 'parser' && initiator !== 'script')
      throw new Error(`the pending line states the initiator \`${initiator}\`, which is neither token ` +
                      'solver/engine.h declares — this zone reads that field, so an unknown value must stop ' +
                      'it rather than fall to a default');
    /* THE PROVENANCE'S OWN VOCABULARY IS NOT RE-CHECKED HERE, and its absence is the unification rather than a
       check dropped. `_provenanceOf` is a `CHECK` in `safe-fetch.js` — fatal in dev AND release, one door, one
       message, both hosts — and this file loads that file verbatim. A second enumeration in a host is the
       thing that goes stale when a fourth token is added; the initiator's stays because the CHOKEPOINT reads
       no such field and this zone does (the implication below).
       THIS ZONE FIRES DERIVED PARKS NOW, WHICH IS THE CAPABILITY THIS DIFF ADDS AND NOT A RELAXATION. The arm
       that stood here declined every park that was not `observed`, and its own text said what was wrong with
       it: "a DERIVED park — the page's own code computed this address from real inputs, so it is a fact about
       the app and firing it is the ACTIVE DISCOVERY CLAUDE.md §Attacker-sources calls REQUIRED. What is
       missing is the authorisation … Saying it about fetches is the next diff here." This is that diff. The
       authorisation is `_firingRefusal` and it answers for every act at once: `observed` and `derived` fire,
       `forced` waits on the per-origin widening. The refusal arrives as the chokepoint's own reply record and
       is relayed below, in its words rather than in a copy of them held here. */
    /* AND `observed` IMPLIES PARSER-INSERTED, because that flag is one of the two facts it is composed from.
       Asserted rather than assumed: the two are stated independently on the line, so a provenance that
       reached `observed` by some other route is the composition having drifted from the flag it is made of.
       IT IS GUARDED BY THE GRADE RATHER THAN REACHED ONLY THROUGH IT. The implication is `observed ⇒ parser`,
       and it used to sit after an early return that made every other grade unreachable — so it read as an
       unconditional statement about every park this zone fired, which stopped being true the moment a DERIVED
       one did. A `script`-initiated DERIVED park is the ordinary case and asserts nothing. */
    if (provenance === 'observed' && initiator !== 'parser')
      throw new Error(`${method} ${abs} is OBSERVED and was not parser-inserted — the two are composed from ` +
                      'one flag (solver/pending.h), so this zone is being told two things about one park ' +
                      'that cannot both be true');
    /* The record this request is judged against: its asking documents' (askerRecord). A line naming a
       document that is not one of this instance's is declined, since no record of it exists here to judge by. */
    const asked = askerRecord(e, askers, 'asker');
    if (asked.refusal) {
      settle(declineRequest(judged, asked.refusal.token));
      return;
    }
    const doc = asked.doc;
    /* THE CORB CLASS IS THE REQUEST'S OWN DESTINATION, PASSED THROUGH — never a keyword decided here. Fetch
       §2.2.5 "Requests" gives every request a destination and the engine states it at each park; the
       chokepoint asks §2.2.5's SCRIPT-LIKE predicate of it, so a body that becomes executable code must be
       JS-typed or same-origin and everything else is data. This line used to hardcode `as: 'script'` on the
       strength of the INITIATOR — sound only while this zone fired nothing but parser-inserted parks, and wrong
       the moment it fires anything else, which is what the arm above now does. Reading it off the field costs
       nothing and cannot go stale. */
    /* AND THE PROVENANCE BESIDE IT, WHICH IS THE FIRING DECISION'S ONE INPUT. This zone states it and does not
       test it: `_firingRefusal` refuses a FORCED park at an unwidened origin before a socket is opened, and
       the refusal comes back in the reply record's `statusText` like every other refusal that function makes. */
    /* AND FETCH §2.2.5 "Requests"' CREDENTIALS MODE, PASSED THROUGH FOR THE DESTINATION'S REASON WORD FOR
       WORD: the engine states what the request IS and this zone decides what to do about it. `credentialed`
       stays this host's own decision and stays false — it says whether the PERSON'S SESSION pays, and this
       host has no session to spend — while the mode says what the algorithm that created the request named.
       The chokepoint composes the two (`_credentialedOf`) and the mode can only ever narrow, so relaying it
       takes no new decision here and gives that composition a fact to be about. */
    /* AND THE WITNESS MARK BESIDE THE PROVENANCE, RELAYED FOR THE DESTINATION'S REASON WORD FOR WORD. The
       engine composes `pinned`/`unpinned` at the park from solver/flow.h's `path_pinned`; this zone states it
       and tests it nowhere, because the chokepoint reads it WITH the destination and that is the one place
       this project keeps a risk decision. */
    /* AND HOW THE DOCUMENT THIS PARK BELONGS TO WAS REACHED, WHICH IS THE INSTANCE'S OWN GRADE AND IS THE
       ONE FACT THE ENGINE CANNOT STATE. The park's `provenance` is about the flow's path INSIDE this
       document; this is about the load that produced the document, which happened in this zone before the
       instance existed. A page this zone chose to open goes on making its own `fetch()`es and the engine
       grades them `observed`, correctly — so without this the chokepoint would be judging the second act
       with the first act's word. The record is the asking documents' (`doc` above), not the instance's. */
    /* `page` — THIS FRAME EXISTS ONLY TO ANSWER A RECORD THE ENGINE PRODUCED, so the request in front of it
       was composed by the analysed document's own code by construction. It is STATED rather than left to be
       inferred from that sentence: safe-fetch.js asserts the word, so a frame that is wrong about its own
       population is wrong LOUDLY there rather than exempted by a claim about who its callers are. */
    /* THE MODE (Fetch §2.2.5 "Requests") IS RELAYED OFF THE LINE AND THE ORIGIN IS THIS ZONE'S OWN RECORD OF THE
       INSTANCE (`e.origin`, the origin of the URL this zone loaded for it), never a word the engine states: the
       chokepoint decides from the pair what the page may read of the reply (Fetch §4.1 "Main fetch"). */
    /* `useCorsPreflight: false`: Fetch §5.4 "Request class" sets that flag only for a ReadableStream body,
       which the engine refuses before the park (core/fetch/fetch.c). */
    /* The method, header list and body are the page's own, read off the bill's record (`fetchContent`); a null
       body states no class. */
    /* A `fetch()` (the empty destination; the engine's line states it only when every park on the pair is
       one) is streamed: its engine resolves at the head and reads the body as each of its records is due
       (`streamLines`). Every other destination's algorithm consumes the body whole, and so does a WebSocket
       handshake, whose destination is also empty and whose mode says which it is. */
    const entry = send.entry;
    if (destination === '' && mode !== 'websocket') {
      entry.stream = String(++e.streams);
      entry.chunks = [];
      entry.pair = id;
      entry.reach = doc.reach;
    }
    const streamed = entry.stream !== null;
    /* A send the engine cancelled mid-body throws out of safeFetch's body read; nobody is owed that answer. */
    let raw;
    try {
      raw = await ZONE.safeFetch(abs, { pageOrigin: e.origin, method, body: content.body, destination, mode,
                                        headers: content.headers.length ? content.headers : undefined,
                                        ...(content.body === null ? {} : { bodyClass: content.bodyClass }),
                                        provenance, pinned, driven, address, credentials, useCorsPreflight: false,
                                        actor: 'page', signal: send.controller.signal,
                                        onHead: streamed
                                          ? (h) => { entry.head = h; ZONE.replyStreamHead(entry, h.headers); }
                                          : undefined,
                                        onChunk: streamed ? bodyChunk(e, entry) : undefined,
                                        doc, credentialed: false,
                                        identity: await ZONE.pageRequestIdentity(stampOrigin(e.origin), e.docUrl, 'engine:' + e.docId, abs,
                                                                           credentials, mode,
                                                                           referrerPolicy, referrer) });
    } catch (err) {
      if (send.cancelled) return;
      throw err;
    }
    sayEgress(e.tag, method, raw);
    /* A REFUSAL THIS ZONE'S OWN POLICY MADE IS A DECLINE AND NOT A NETWORK ERROR, and the difference is what
       the flow does next. A `provide` of `null` is Fetch §5.6's network error: the page's request RESUMES down
       its failure path having been told the server could not be reached, which for a request nobody sent is a
       LIE about the world and teaches the flow something false. A decline settles nothing — the flow stays
       PARKED, exactly as §@S requires of a search not yet solved, and it fires the day the origin is widened.
       It is discriminated by the refusal's `kind`, which the chokepoint states, never by matching the reason.
       Every `network` status-0 (a blocked scheme, a private target, CORB, a refused
       credentialed read) stays a network error, which is what a real browser makes of the same request.
       The reason relayed is the chokepoint's own token: it states which rule fired, so nothing here re-asks
       the policy or words a second sentence. */
    if (raw.refusal && raw.refusal.kind === 'decline') {
      if (streamed) entry.end = { state: 'decline', reason: raw.refusal.reason };
      settle(declineRequest(judged, raw.refusal.reason));
      return;
    }
    const rec = replyRecord(raw, `the ${provenance} ${destination || 'data'} load ${abs}`);
    if (streamed) entry.end = rec ? { state: 'end', computedType: rec.meta.computedType }
                                  : { state: 'network', reason: raw.statusText };
    /* The two statements every provide carries (solver/engine.h's engine_provide): how the answer was produced
       and the asking documents' reach. A reply record is a send's.
       Named residual. Not covered: a network error states `unknown`, because safeFetch's `network` refusal does
       not say whether the request left. Next diff builds: that fact on the refusal, stated here as `sent` or
       `answered-locally`. Absence shows as: every network error's record stating `unknown`. */
    settle(['provide', ...id, rec ? 'sent' : 'unknown', doc.reach,
            b64(rec ? JSON.stringify(rec.meta) : 'null'),
            rec ? b64(rec.bytes) : ABSENT].join('\t'));
  };

  /* ── WRITING, WHICH IS THE ONE THING THIS ZONE DOES ON ITS OWN CLOCK ──────────────────────────────────────
     THE CHANNEL IS HALF-DUPLEX PER INSTANCE: a child reads only after writing a line that asks to read, so a
     round is written to an instance ONLY in answer to one and never otherwise. THIS FUNCTION ANSWERS `stalled`
     AND `payRound` IS THE HALF THE TWO VERBS SHARE; `poll` is answered at its own arm in `onLine`, because
     what differs between them is not the WRITE but whether an empty one is a refusal. A reader who changes
     what a round contains changes `payRound` and reaches both; a reader who changes when one is SENT is
     holding the only thing the two verbs disagree about.
     A ROUND THAT PAYS NOTHING IS A REFUSAL AND THE CHILD IS ENTITLED TO READ IT AS ONE, which is why a stalled
     instance with an empty queue is left UNWRITTEN rather than sent a bare `go`: what it is waiting for may be
     a program another instance is still running, and telling it "nothing" at that moment would end a live
     session over a peer's turn that had not finished. It waits, its snapshots intact, and its siblings keep
     running — which is what a cross-instance read being a SUSPEND POINT looks like from out here.
     AND THE SESSION ENDS WHEN NOBODY CAN BE PAID, WHICH IS A GLOBAL ANSWER AND NOT A PER-INSTANCE ONE. Every
     live instance stalled at once, every queue empty, and nothing in flight: that is this zone stating it
     cannot supply what the frontier is waiting for, and it is the same test `engine_run` makes one level down
     (`r == ENGINE_STEP_STALLED && filled == 0`). It is not a bound and it truncates nothing — every flow keeps
     its snapshot, and the reason travels as the zone's own words rather than as a guess made by the child. */
  /* One round, written to a child standing in the read; both verbs write exactly this: the owed answers the
     wire has produced, in announcement order (a streamed one each landed record in turn); then the peer records
     (`crossSend`) due at its clock, by due point, causing document name and ordinal; then the ready records;
     then `go`, which the child blocks in `abi_pay` until. A caller writes once no instance can still cause a
     record due by its clock (`clusterSafe`). A written fetch key is owed no longer (see `track`); a request id
     stays in `answered`.
     Named residual. Not covered: a record held for a document no instance holds yet (`held`) is stamped at its
     causing instance's first read after the document lands, other instances' identities (`noveltyHand`) are
     handed at whatever read follows, and a peer record reaches each flow wherever it stands when the round is
     written. Next diff builds: a held record stamped at its causing read, the novelty hand-off as a record on
     the same timeline, and a peer record's due point carried onto each receiving flow's path. Absence shows as:
     two runs of a multi-instance session whose census rows differ only where such a record arrived. */
  const payRound = (i) => {
    noveltyHand(i);
    for (const x of landedOwed(i)) {
      /* The engine's half is engine_provide's assert over a pair with no outstanding park. */
      if (i.owed.get(x.key) !== x)
        throw new Error(`instance [${i.tag}] was about to be written \`${x.key}\`, which it is no longer owed — ` +
                        'a `fetch.cancel` takes an owed answer back with its key, so every answer written is ' +
                        'one a park still awaits');
      if (x.stream !== null) {
        let last = false;
        while (!last && ZONE.replyStreamLanded(x)) {
          last = ZONE.replyStreamLast(x);
          for (const line of streamLines(x)) i.say(line);
          i.delivery.streamed++;
          if (last) break;
          /* The head is written: the pair's parks are answered, so a fresh park of it is a new send, and this
             one is owed under its stream token until its last record. */
          if (x.record === 1) {
            const send = i.sends.get(x.key);
            i.owed.delete(x.key);
            i.sends.delete(x.key);
            i.answered.delete(x.key);
            x.key = `stream:${x.stream}`;
            i.owed.set(x.key, x);
            i.sends.set(x.key, send);
          }
          ZONE.replyStreamAdvance(x);
        }
        if (!last) continue;
      } else {
        i.say(x.rec);
      }
      i.owed.delete(x.key);
      i.sends.delete(x.key);
      if (isFetchKey(x.key)) i.answered.delete(x.key);
      i.delivery.delivered++;
    }
    const order = (a, b) => a.due - b.due || (a.from < b.from ? -1 : a.from > b.from ? 1 : 0) ||
                            a.ordinal - b.ordinal;
    for (const x of dueInbox(i).sort(order)) {
      i.say(x.rec);
      i.inbox.splice(i.inbox.indexOf(x), 1);
    }
    for (const rec of i.ready.splice(0, i.ready.length)) i.say(rec);
    i.say('go');
  };

  /* A `decline` explains a notice this zone would not act on and owes nothing, so it unparks no flow and the
     child does not count it as a payment. A stalled child reads a round that paid nothing as this zone's end of
     its session (a referenced one rests no further), so a round of declines alone is never written to one: they
     ride with its next payment, or with the session's end below. A due answer always pays. */
  const pays = (rec) => !rec.startsWith('decline\t');
  /* A stalled instance runs nothing, so its clock moves to its earliest stamped due point once no peer can
     still cause an earlier record (the work it would have spent waiting), and it is paid what is due there; a
     payment already ready is written at its own clock. */
  const flush = () => {
    let moved = false;

    /* A pass that moves one instance's clock can make a peer safe to pay (`clusterSafe` reads every clock), so
       passes repeat until one pays a round or moves no clock. Each skip moves a clock forward to a stamped due
       point or to a peer's clock, so the passes end. */
    for (let skipped = true; skipped && !moved;) {
      skipped = false;
      for (const i of instances) {
        if (!i.live || !i.stalled) continue;
        const now = ZONE.replyClockNow(i.clock);
        const next = Math.min(Infinity, ...stampedDues(i));
        /* Woken only by an answer the wire produced, its clock first moves to the latest point a live peer
           stands at, so no record it causes is due where a peer has already passed (`clusterFloors`). */
        const woken = landedOwed(i).length > 0 && !i.ready.some(pays) && next > now;
        const top = woken ? Math.max(now, ...instances.filter((j) => j.live && j !== i && j.clock.work !== null)
                                                      .map((j) => ZONE.replyClockNow(j.clock))) : now;
        const at = i.ready.some(pays) || next <= now ? now : woken ? top : next;
        if (at === Infinity || !clusterSafe(i, at)) continue;
        if (at > now) { i.delivery.skipped += at - now; i.clock.skip += at - now; skipped = true; }
        if (!landedOwed(i).length && !dueInbox(i).length && !i.ready.some(pays)) continue;
        payRound(i);
        i.stalled = false;
        moved = true;
        break;
      }
      if (moved || skipped) clockMoved();
    }
    if (moved) return;
    if (busy) return;
    const live = instances.filter((i) => i.live);
    if (!live.length || !live.every((i) => i.stalled)) return;
    if (live.some((i) => i.inbox.length))
      throw new Error('every live instance is stalled with a peer record still undelivered — the instance with ' +
                      'the earliest due point is always safe to pay, so `clusterFloors` and `flush` disagree');
    /* NOTHING IN FLIGHT, NOTHING QUEUED — AND SO NOTHING MAY STILL BE OWED, WHICH IS THE ONE THING THIS ARM
       ASSERTS BEFORE IT SPEAKS. The sentence below tells every child that what it is parked on is something
       this zone WILL NOT SUPPLY, and that is a statement about POLICY. It is only true if this zone answered
       every pair it was shown; a fetch key still in `answered` here says the opposite — an answer is owed,
       nothing is in flight to produce it and nothing is queued to deliver it, so the refusal about to go out
       is this zone's own accounting reported as a decision. THE TWO TAKE OPPOSITE WORK and the child cannot
       tell them apart: `test_forced.c`'s `abi_stalled` prints this zone's words because the party that refused
       is the party that knows why, so a wrong one is read as a policy working and the frontier's parks are
       filed as requests somebody declined.
       IT IS SCOPED TO FETCH KEYS AND NOT TO THE WHOLE MAP, because a `req:<id>` may legitimately stand here:
       `askOperation` records one with an already-resolved promise and no `busy` of its own, so a cross-agent
       read waiting on a peer that is itself stalled is a real state of a live multi-instance session and is
       not this defect. */
    for (const i of live) {
      const owed = [...i.answered.keys()].filter(isFetchKey);
      if (owed.length)
        throw new Error(`instance [${i.tag}] is about to be told that nothing more is coming for it while ` +
                        `this zone still owes ${owed.length} fetch answer(s) it has neither produced nor ` +
                        'queued — an answer is owed, nothing is in flight and nothing is ready, so this ' +
                        'zone\'s own accounting is what is holding that frontier rather than any policy it ' +
                        'applied. A key is released by the write that pays it (`flush`), so one standing ' +
                        'here is a record that was answered and never written, or a pair whose answer was ' +
                        `written without releasing it: ${owed.slice(0, 8).join(', ')}`);
    }
    for (const i of live) {
      i.say(decline(
        'every instance of this session is stalled at once, every queue is empty and this zone has no work ' +
        'outstanding — so what each frontier is parked on is something this zone will not supply, and the ' +
        'refusals above this line are why. The other instances and what each of them is owed are on their ' +
        'own channels; this one is being told only that nothing more is coming for it'));
      i.say('go');
      i.stalled = false;
    }
  };

  /* THE VECTORS A PARK SAYS ITS RESIDUE CARRIES — recorded, and the reason they cannot simply be relayed is
     the leak they exist to make finite: `world.gone` is broadcast to LIVE instances, and a parked document is
     not one, so every death announced while it is cold is lost and the resumed instance would hold a segment
     for an ended world for ever. Closing it needs a `world name -> parked document` index that outlives a
     session (the residue is what crosses the tier and can carry it); this zone holds no store at all, so it
     records the set and reports it rather than pretending to be that index. */
  const parkedWorlds = [];

  /* ASK THE INSTANCE THAT HOLDS THE DOCUMENT — the whole of the read half, and the only part of it that is
     this zone's own is WHICH instance. Every cross-agent operation names its target document as its first
     operand, which is the one fact only the routing table can act on.
     NOTHING IS ANSWERED INSIDE THIS CALL and there is nothing to read when it returns: a peer answers BY
     RUNNING A PROGRAM — the IDL getter HTML §7.2.1 "Security infrastructure for Window, WindowProxy, and
     Location objects" defines the member as — so the operation becomes a flow on that instance's own frontier
     and each completion arrives later, through its notices, once per live timeline. */
  function askOperation(e, id, op, doc, cause) {
    const target = op.split('\t')[1];
    const token = `${e.tag}#${id}`;
    const go = () => {
      const h = holderOf(target);
      if (!h && unmade.has(target)) {
        e.ready.push(declineAnswer(id, `\`${op.slice(0, 120)}\` names ${target}, a document this zone never ` +
                                       `made: ${unmade.get(target)}`));
        flush();
        return true;
      }
      if (!h) return false;
      /* The one firing rule, as a fetch is judged (safeFetchCrossDocumentRefusal), under the asking document's
         record; the record's fourth field is the asking timeline's marks (engine_record_head). A refusal is a
         decline, which the asker forks into a waiting arm and a failure arm. */
      const refusal = ZONE.safeFetchCrossDocumentRefusal({ targetOrigin: h.origin, marks: op.split('\t')[3], doc });
      if (refusal) {
        e.ready.push(declineAnswer(id, `\`${op.slice(0, 120)}\` — a CROSS-AGENT OPERATION this origin's egress ` +
                                       `policy refuses on \`${refusal}\`, as it would a fetch with the same signals`));
        flush();
        return true;
      }
      reads.set(token, { asker: e, id, op, doc, by: [] });
      crossSend(cause, h, ['perform', token, b64(op)].join('\t'));
      flush();
      return true;
    };

    if (!go()) held.push({ doc: target, what: `operation ${token} \`${op.slice(0, 90)}\` -> ${target}`, go });
  }

  /* THE ONE-WAY NOTICES, ROUTED. Every one is a CROSS-INSTANCE fact and the routing is this zone's alone; the
     records themselves are the emitting engine's grammar and cross VERBATIM, because a zone that took one
     apart and wrote it back out would be restating a grammar it does not own where nothing can check it
     against the writer. `e` is the instance that emitted it, which is what a delivery is STAMPED with —
     SECURITY.md keys authorization on what the trusted zone knows for exactly this reason, and an origin the
     untrusted engine supplied for a foreign message would defeat every `event.origin` check in every bundle. */
  async function onNotice(e, record) {
    const f = record.split('\t');

    if (f[0] === 'navigable.create') {
      /* The count is the table's (noticegen.mjs reads navigable_notice.h), so it moves with the record. */
      if (f.length !== C.parts || (f[C.group] !== 'creator' && f[C.group] !== 'new') ||
          ZONE.replyClockField(f[C.clock]) === null ||
          (f[C.driven] !== 'driven' && f[C.driven] !== 'undriven') ||
          (f[C.pinned] !== 'pinned' && f[C.pinned] !== 'unpinned'))
        throw new Error(`a navigable.create notice was short of its fields: ${record} — navigable.c writes the ` +
                        'child, the creator, the address, the origin, §8.1.3.1\'s top-level creation URL, CSP ' +
                        '§2.2\'s self-origin, the four items of §7.1.4\'s embedder policy, §7.1.7\'s ' +
                        'referrer policy, §7.3.1.3\'s parent ' +
                        'navigable and its container\'s Permissions Policy §9.5 answer, HTML §3.1.3\'s ' +
                        'ancestor origins, HTML §7.1.5\'s creation sandboxing flag set, what the NAVIGATION ' +
                        'is evidence of, which browsing context group the navigable is in (`creator` or ' +
                        '`new`), whose act it is, whether its path chose a witness, §7.2.2.4\'s opener, and the policy');
      if (noticeNameHeld(e, 'navigable.create', 'child', f[C.child], f[C.address])) return;
      /* The group: HTML §7.3.1.7's noopener arm creates the navigable given a null opener, in a new browsing
         context group (§7.3.2.1); a child and an auxiliary navigable with an opener are in the creator's. In
         the creator's group the peer holds a WindowProxy for the creator, whose engine raised its own flag at
         the emission (core/frame/navigable.c); this is the zone's record of that. */
      /* The child's record, before anything is loaded for it: the creating document's record (askerRecord)
         composed with the notice's words by HTML's own rules (lib/document-record.js). The creator is refused
         unless it is a document of this instance and the child's name is minted from it (docRecordNameParent,
         solver/world.c's world_mint_doc), the nesting the record of the child's own descendants walks. A
         navigable with no parent is an auxiliary one, which §7.3.1.7 does not create at all under the
         creator's sandboxed auxiliary navigation flag; that notice is refused here, whatever the engine that
         sent it decided. */
      const created = askerRecord(e, [f[C.creator]], 'creator');
      const createRefusal = created.refusal ||
        (ZONE.docRecordNameParent(f[C.child]) !== f[C.creator]
          ? ZONE.docRecordAskerRefusal('child', 'not-minted', f[C.child]) : null);
      if (createRefusal) {
        refuseCreate(e, f[C.child], `navigable.create ${f[C.child]} — ${askerRefusal(e, createRefusal)}`);
        return;
      }
      /* The opener is the creator or null (§7.3.1.7 step 8.3.8 against 8.3.7), whatever the engine claims. */
      const createOpener = f[C.parent] === 'u' ? { doc: f[C.creator], origin: e.origin } : null;
      const openerRefusal = ZONE.docRecordOpenerClaim(f[C.opener], createOpener);
      if (openerRefusal) {
        refuseCreate(e, f[C.child], `navigable.create ${f[C.child]} — ${askerRefusal(e, openerRefusal)}`);
        return;
      }
      const childOpener = ZONE.docRecordNavigableIdentity(f[C.opener]) === null ? null : createOpener;
      createdAddress.set(f[C.child], f[C.address]);
      const creatorDoc = created.doc;
      const own = ZONE.docRecord(f[C.provenance], f[C.driven], f[C.pinned], f[C.sandboxFlags],
                                 ZONE.docRecordAddressSpace(creatorDoc));
      const doc = f[C.parent] === 'u' ? ZONE.docRecordAuxiliary(creatorDoc, own)
                                      : ZONE.docRecordJoin(creatorDoc, own);
      if (doc === null) {
        refuseCreate(e, f[C.child], `navigable.create ${f[C.child]} — the creating document's sandbox sets ` +
                     'HTML §7.1.5\'s sandboxed auxiliary navigation browsing context flag, so §7.3.1.7 ' +
                     'creates no auxiliary navigable');
        return;
      }
      const inCreatorGroup = f[C.group] === 'creator';
      if (inCreatorGroup) e.referenced = 1;
      const group = inCreatorGroup ? e.group : newGroup();
      /* The provenance is what the navigation is evidence of, the drive mark whose act it is and the witness
         mark whether its path chose one. The default fires the page's own `unpinned` child, as it fires the
         page's `fetch()`, and every other grade waits on `--explore`. */
      /* With the create's own POST resource (HTML §7.4.5 step 6), a noopener form submission's. */
      const createRequest = documentRequestOf(f[C.method], f[C.contentType], f[C.body]);
      if (typeof createRequest === 'string')
        throw new Error(`a navigable.create notice states ${createRequest}: ${record}`);
      const loaded = await navigate(f[C.address], e.docUrl, `navigable.create ${f[C.child]}`, f[C.provenance],
                                    f[C.driven], f[C.pinned], creatorDoc, createRequest);
      if (loaded.declined) { refuseCreate(e, f[C.child], loaded.declined); return; }
      /* THE CHILD'S PRINCIPAL IS THE ORIGIN OF THE URL THIS ZONE FETCHED, derived here and never read off the
         notice even though the notice carries one: SECURITY.md draws the line at this exact record — a NAME
         may be minted by the untrusted side because it is only a name, while the ORIGIN is what every
         bundle's cross-origin check is written against. */
      /* A CLUSTER THAT ALREADY RUNS TAKES THE CHILD AS A SECOND DOCUMENT (`qjs_join`), because HTML puts every
         document of one origin-keyed agent cluster in one heap: A embeds cross-origin B and B embeds A, and the
         grandchild joins A's instance. The holder is referenced, since every instance of a group either was
         provisioned for a peer's navigable or created one. The joined document is recorded under its own
         record, which its requests and the notices it issues are judged against (askerRecord); an instance
         has no record of its own. */
      const childOrigin = principalOf(doc, loaded.url);
      const holder = clusterOf(group, childOrigin);
      if (holder === e) {
        /* The server chose this origin, so it is refused rather than asserted. */
        refuseCreate(e, f[C.child], `navigable.create ${f[C.child]} at ${loaded.url} — ` + 'a cross-origin request whose response the server redirected back to this instance\'s own origin — ' +
                     'its document belongs to the navigable here, which handed the load to a peer, and that ' +
                     'return is not built (core/frame/navigable.c names it)');
        return;
      }
      if (holder) {
        if (holder.referenced !== 1)
          throw new Error(`navigable.create ${f[C.child]} would join instance [${holder.tag}], which holds no ` +
                          'peer reference — every instance of a group was provisioned for a peer\'s navigable ' +
                          'or created one');
        holder.docs.push(f[C.child]);
        recordDocument(f[C.child], createdDoc(doc, loaded.url, creatorDoc));
        recordOpener(f[C.child], f[C.child], childOpener);
        crossSend(e, holder, ['join', loaded.url, f[C.child], b64(fieldLines(loaded.headers)), b64(loaded.bytes),
                              ...createFacts(f, doc), ZONE.docRecordArrival(doc)].join('\t'));
        retryHeld();
        flush();
        return;
      }
      /* REFERENCED, AND THE CREATE NOTICE IS ITSELF THE PROOF: the creating engine minted the child because its
         page already holds a WindowProxy for this navigable, which is the only reason a delivery has to be
         routed here at all. Its `w.length`, its `w.closed` and every post it makes arrive at this document,
         so this document's timelines may not run out before they do. */
      await provision({ at: spawnedAt(e), pathOrigin: ZONE.replyPeerOrigin(e.pathOrigin, ZONE.replyClockField(f[C.clock])),
                        docId: f[C.child], url: loaded.url, origin: childOrigin, group,
                        headers: loaded.headers, bytes: loaded.bytes, facts: createFacts(f, doc),
                        /* Under the creating document's record joined with the notice's words: taking the
                           notice's alone would let a child of a document this zone chose to open read as one
                           the person navigated to, or shed a mark the creator carries. */
                        doc, creator: creatorDoc, referenced: 1, opener: childOpener });
      return;
    }
    /* `navigable.swap <new document> <url> <origin> <provenance> <driven> <pinned> <issuer>` — HTML §7.1.3.2 "Browsing context group switches due to
       opener policy": a navigation whose response's opener policy does not match its navigable's active
       document's builds that Document in a NEW top-level browsing context in a NEW browsing context group. It
       is the same provisioning act and a different record because §7.3.2.3 creates that context "with null,
       null, and group" — a NULL CREATOR, so there is no policy container to clone, no parent, no container
       element and no ancestor list, and the navigable's own address is its environments' top-level creation
       URL. A new GROUP is a new instance for the same reason a cross-origin child is: SECURITY.md keys one on
       `(browsing context group, origin)` and a swap changes the first half. */
    if (f[0] === 'navigable.swap') {
      if (f.length !== P.parts || !f[P.document] || !f[P.address] || !f[P.provenance] || !f[P.driven] ||
          !f[P.pinned] || !f[P.issuer] || !f[P.held] || ZONE.replyClockField(f[P.clock]) === null)
        throw new Error(`a navigable.swap notice was short of its fields: ${record} — the provenance is what the ` +
                        'navigation that caused the swap is EVIDENCE OF, taken off that navigation\'s own ' +
                        'load job (core/frame/browsing_context_group.c), and the load below is decided from it');
      if (noticeNameHeld(e, 'navigable.swap', 'document', f[P.document], f[P.address])) return;
      /* The issuing document's record and the navigable's (issuedRecords); a notice naming a document that is
         not this instance's is refused, as a request is. */
      const swapFrom = issuedRecords(e, f[P.issuer], f[P.document]);
      if (swapFrom.refusal) {
        e.ready.push(decline(`navigable.swap ${f[P.document]} — ${askerRefusal(e, swapFrom.refusal)}`));
        return;
      }
      /* AND IT IS THE SAME NAVIGATION'S WORD, which is what keeps a swap from being a door an address this
         zone declined at `document.fetch` could be fetched through one notice later. */
      createdAddress.set(f[P.document], f[P.address]);
      const loaded = await provisionLoad(e, f, `navigable.swap ${f[P.document]}`, swapFrom.issuerDoc);
      if (loaded.declined) { e.ready.push(decline(loaded.declined)); return; }
      /* NOT REFERENCED, WHICH IS THE ONE ARM WHERE "AN ENGINE NAMED IT" IS THE WRONG READING. §7.1.3.2 step
         10's note says the old browsing context "will not be used by the new Document that we are about to
         create", and core/frame/browsing_context_group.c discards it right after emitting this notice — so the
         page that navigated still holds its handle, and that handle answers about the document it had, not
         about this one. Nothing anywhere holds a proxy for the swapped-TO document, so keeping its timelines
         open would park its last flow for a question no instance can ask. */
      /* Under the issuer's and the navigable's records joined with the notice's words (childDoc). */
      const doc = childDoc(swapFrom.from, f[P.provenance], f[P.driven], f[P.pinned]);
      await provision({ at: spawnedAt(e), pathOrigin: ZONE.replyPeerOrigin(e.pathOrigin, ZONE.replyClockField(f[P.clock])),
                        docId: f[P.document], url: loaded.url, origin: principalOf(doc, loaded.url),
                        headers: loaded.headers, bytes: loaded.bytes,
                        facts: topLevelFacts(loaded.url, ZONE.docRecordSandbox(doc)), doc,
                        creator: swapFrom.issuerDoc, group: newGroup(), referenced: 0,
                        /* §7.3.2.3 creates the swapped-to context with a null opener. */ opener: null });
      return;
    }
    /* `navigable.navigate <new document> <url> <origin> <provenance> <driven> <pinned> <issuer>` — a TOP-LEVEL traversable navigated to a
       response whose origin is another agent's, with HTML §7.1.3.2 keeping the browsing context: the incoming
       Document is built in a peer instance and the emitting instance's navigable becomes a remote one over it
       (core/frame/navigable.c's nav_navigate_to_peer). The provisioning is the swap's — a top-level document at
       this address, loaded by this zone under the navigation's word — and the difference is `referenced`: the
       emitting instance's proxy names this document, so its timelines may not run out under a read. */
    if (f[0] === 'navigable.navigate') {
      if (f.length !== P.parts || !f[P.document] || !f[P.address] || !f[P.provenance] || !f[P.driven] ||
          !f[P.pinned] || !f[P.issuer] || !f[P.opener] || !f[P.held] || ZONE.replyClockField(f[P.clock]) === null)
        throw new Error(`a navigable.navigate notice was short of its fields: ${record} — the engine writes the ` +
                        'new document\'s name, the address, the origin it computed, the navigation\'s ' +
                        'provenance, its drive mark, its witness mark and its issuing document ' +
                        '(core/frame/navigable.c), and the load below is decided from the last four');
      if (noticeNameHeld(e, 'navigable.navigate', 'document', f[P.document], f[P.address])) return;
      /* Every refusal below goes through refuseCreate: the navigating instance already holds a remote navigable
         over this name, so a read of it is declined with the reason rather than held. */
      const navFrom = issuedRecords(e, f[P.issuer], f[P.document]);
      if (navFrom.refusal) {
        refuseCreate(e, f[P.document], `navigable.navigate ${f[P.document]} — ${askerRefusal(e, navFrom.refusal)}`);
        return;
      }
      /* §7.2.2.4's opener survives the navigation, and the peer gets it only as this zone recorded it at the
         navigable's creation: the engine's claim may name that document or none. */
      const allowed = ZONE.docRecordOpenerOf(f[P.document], openerLookup(e));
      const navOpenerRefusal = allowed.refusal || ZONE.docRecordOpenerClaim(f[P.opener], allowed.opener);
      if (navOpenerRefusal) {
        refuseCreate(e, f[P.document], `navigable.navigate ${f[P.document]} — ${askerRefusal(e, navOpenerRefusal)}`);
        return;
      }
      const navOpener = ZONE.docRecordNavigableIdentity(f[P.opener]) === null ? null : allowed.opener;
      /* The peer holds a WindowProxy for its opener, a document of this instance, as for a create's opener. */
      if (navOpener !== null) e.referenced = 1;
      createdAddress.set(f[P.document], f[P.address]);
      const loaded = await provisionLoad(e, f, `navigable.navigate ${f[P.document]}`, navFrom.issuerDoc);
      if (loaded.declined) { refuseCreate(e, f[P.document], loaded.declined); return; }
      const doc = childDoc(navFrom.from, f[P.provenance], f[P.driven], f[P.pinned]);
      const navOrigin = principalOf(doc, loaded.url);
      const navFacts = withOpener(topLevelFacts(loaded.url, ZONE.docRecordSandbox(doc)),
                                  navOpener === null ? 'N' : f[P.opener]);
      /* A cluster of this group at that origin already runs (another timeline's navigation of the same
         navigable, or another navigable's), so the incoming Document joins it, as a create's child does. */
      const navHolder = clusterOf(e.group, navOrigin);
      if (navHolder === e) {
        /* The server chose this origin, so it is refused rather than asserted. */
        refuseCreate(e, f[P.document], `navigable.navigate ${f[P.document]} at ${loaded.url} — ` + 'a cross-origin request whose response the server redirected back to this instance\'s own origin — ' +
                     'its document belongs to the navigable here, which handed the load to a peer, and that ' +
                     'return is not built (core/frame/navigable.c names it)');
        return;
      }
      if (navHolder) {
        if (navHolder.referenced !== 1)
          throw new Error(`navigable.navigate ${f[P.document]} would join instance [${navHolder.tag}], which ` +
                          'holds no peer reference');
        navHolder.docs.push(f[P.document]);
        recordDocument(f[P.document], createdDoc(doc, loaded.url, navFrom.issuerDoc));
        recordOpener(f[P.document], f[P.document], navOpener);
        crossSend(e, navHolder, ['join', loaded.url, f[P.document], b64(fieldLines(loaded.headers)),
                                 b64(loaded.bytes), ...navFacts, ZONE.docRecordArrival(doc)].join('\t'));
        retryHeld();
        flush();
        return;
      }
      await provision({ at: spawnedAt(e), pathOrigin: ZONE.replyPeerOrigin(e.pathOrigin, ZONE.replyClockField(f[P.clock])),
                        docId: f[P.document], url: loaded.url, origin: navOrigin,
                        headers: loaded.headers, bytes: loaded.bytes, facts: navFacts, doc,
                        creator: navFrom.issuerDoc, group: e.group, referenced: 1, opener: navOpener });
      return;
    }
    /* `document.seed <address> <provenance> <driven> <pinned> <issuer>` — AN ADDRESS THE APPLICATION DECLARED IS A PAGE OF ITSELF, from
       HTML §7.4.4 "Non-fragment synchronous \"navigations\""' URL and history update steps (which is where
       every client-side router's `history.pushState` ends up). It is the one document this zone provisions
       that nothing NAVIGATED to: the bundle merely NAMED the route, which is precisely the surface
       §What-the-tool-produces exists for and the one forced execution alone could never reach, because the
       code walks nowhere.
       IT IS UNDER THE SAME WIDENING AS EVERY OTHER NAVIGATION, AND THE SENTENCE HERE USED TO SAY OTHERWISE.
       It read "it is the ONE record that states its own provenance … the create says nothing about who named
       the address", which was true when this arm was written and is contradicted by this file's own header and
       by the call three blocks up: `navigable.create` and `navigable.swap` each state it in a field, and
       all three go through the one `navigate`, where a `forced` address waits on `--explore <origin>` and a
       `derived` one is loaded. A record's provenance is a fact about the ACT, so no record is privileged by
       carrying one — and a comment claiming a privilege the code does not grant is worse than one claiming a
       gap, because a reader acts on a permission. What IS this record's own is which words it can carry:
       `derived` or `forced` and never `observed` (solver/route_seed.h — no load of anything produces a
       declaration, so §4.12.1's parser-inserted conjunct is unreachable for it).
       THE DOCUMENT IS NAMED BY THIS ZONE, unlike a child navigable's. The engine mints a name for a navigable
       it CREATED because a page already holds a WindowProxy for it and a delivery has to route there; nothing
       holds a proxy for a declared route — it is a top-level traversable in a browsing-context group of its
       own — so the name is this zone's to mint, which is also SECURITY.md's rule for anything that is not
       merely a name the untrusted side already handed the page.
       ONE PER ADDRESS, WHICH IS NOT A VISITED-SET. Every flow that reaches the statement declares, and a
       router in a loop declares many times; provisioning a second PROCESS for an address this session is
       already exploring would run one page twice under two heaps. Nothing is refused — the address keeps its
       instance, and this driver's session is one pass over one document rather than a frontier that re-visits. */
    if (f[0] === 'document.seed') {
      if (f.length !== 6 || !f[1] || !f[2] || !f[3] || !f[4] || !f[5])
        throw new Error(`a document.seed notice was short of its fields: ${record} — solver/route_seed.c ` +
                        'writes the ADDRESS, the PROVENANCE, the DRIVE MARK, the WITNESS MARK and the ' +
                        'declaring document with one snprintf, and the last four are what this zone decides ' +
                        'whether to load it from');
      if (f[2] !== 'derived' && f[2] !== 'forced')
        throw new Error(`a document.seed notice states the provenance \`${f[2]}\`, which is neither ` +
                        '`derived` nor `forced` — a declaration is made by RUNNING the page\'s code and no ' +
                        'load of anything produces one, so `observed` is unreachable on this record and any ' +
                        'other word is a field read at the wrong tab');
      /* The declaring document's record (issuedRecords), refused as a request's asker is. */
      const seedFrom = issuedRecords(e, f[5], null);
      if (seedFrom.refusal) {
        e.ready.push(decline(`document.seed ${f[1]} — ${askerRefusal(e, seedFrom.refusal)}`));
        return;
      }
      const seedAbs = new URL(f[1], e.docUrl).href;
      if (seededRoutes.has(seedAbs)) return;
      seededRoutes.add(seedAbs);
      const loaded = await navigate(seedAbs, e.docUrl, `document.seed ${seedAbs}`, f[2], f[3], f[4],
                                    seedFrom.issuerDoc, DOCUMENT_GET);
      if (loaded.declined) { e.ready.push(decline(loaded.declined)); return; }
      /* A TOP-LEVEL TRAVERSABLE WITH NO CREATOR — nothing embedded this document and nothing opened it, so
         §7.1.7 has no container to clone, §7.3.1.3 gives it no parent and no container element, and §3.1.3's
         steps 2-3 return the empty list. `topLevelFacts` is those ten statements, and the address it is given
         is the RESPONSE's, because §7.5.1's creationURL is where the bytes came from. */
      /* AND NOT REFERENCED, WHICH IS THE SAME SENTENCE THE NAME ABOVE IS MINTED BY: nothing holds a proxy for
         a route the bundle merely DECLARED — this zone named the document because no page ever held one. */
      /* Under the declaring document's record joined with the declaration's words. */
      const doc = childDoc(seedFrom.from, f[2], f[3], f[4]);
      await provision({ at: spawnedAt(e), pathOrigin: 0, docId: `seed${++seedSerial}`, url: loaded.url,
                        origin: principalOf(doc, loaded.url),
                        headers: loaded.headers, bytes: loaded.bytes,
                        facts: topLevelFacts(loaded.url, ZONE.docRecordSandbox(doc)), doc,
                        creator: null, group: newGroup(), referenced: 0, opener: null });
      return;
    }
    /* `windowproxy.post <target doc> <world> <marks> <target origin> <base64> <clock>` — §9.4.4 across instances,
       the record before the posting flow's clock relayed WHOLE with the sender's origin BESIDE it rather than
       spliced into it. */
    if (f[0] === 'windowproxy.post') {
      const post = ZONE.replyPostNotice(record);
      if (f.length !== 7 || post.clock === null)
        throw new Error(`a windowproxy.post notice is not its seven fields ending in a clock: ${record}`);
      const go = () => {
        const t = holderOf(f[1]);
        if (!t && unmade.has(f[1])) {
          e.ready.push(decline(`windowproxy.post -> ${f[1]} names a document this zone never made: ` +
                               unmade.get(f[1])));
          return true;
        }
        if (!t) return false;
        /* The one firing rule, as a fetch is judged (safeFetchCrossDocumentRefusal), under the sending
           document's record: the head of the record's world names it (docRecordWorldDocument), and a name that
           is no document of this instance is refused, as a request's asker is. */
        const sent = askerRecord(e, [ZONE.docRecordWorldDocument(f[2])], 'asker');
        if (sent.refusal) {
          e.ready.push(decline(`windowproxy.post -> ${f[1]} — ${askerRefusal(e, sent.refusal)}`));
          return true;
        }
        const refusal = ZONE.safeFetchCrossDocumentRefusal({ targetOrigin: t.origin, marks: f[3], doc: sent.doc });
        if (refusal) {
          e.ready.push(decline(`windowproxy.post -> ${f[1]} — a CROSS-DOCUMENT MESSAGE this origin's egress ` +
                               `policy refuses on \`${refusal}\`, as it would a fetch with the same signals`));
          return true;
        }
        /* Written at once with its due point on the target's reply clocks (lib/reply-schedule.js), where each
           receiving timeline takes it, so it is not a record of the cluster's timeline. */
        t.ready.push(['route', stampOrigin(e.origin), String(ZONE.replyPeerDue(e.pathOrigin, post.clock, t.pathOrigin)),
                      b64(post.record)].join('\t'));
        flush();
        return true;
      };
      if (!go()) held.push({ doc: f[1], what: `post ${f[2]} -> ${f[1]}`, go });
      return;
    }
    /* `remoteop.answer <token> <world> <marks> <completion>` — a COMPLETION the answering instance produced for
       an operation it was asked to perform. The marks are the answering timeline's, relayed unread with the
       world. THE WORLD IS FIELD 3 AND THE COMPLETION IS THE REMAINDER, and the
       split is that way round because only one of them has a boundary: a world vector's own separators are
       ':' and ',' (world_serialize) while a completion is remote_object.c's grammar and may contain a tab.
       This zone reads neither — it routes text, and only an engine knows what a name means.
       EVERY ONE OF THEM IS RELAYED, IN ARRIVAL ORDER. A peer's document state IS its flows, so one question is
       answered once per live timeline and every one of those answers is TRUE; a zone that kept one would hand
       the asker an arbitrary timeline's value and drop the rest, and a page reading the member twice in one
       expression would get two contradictory answers with nothing able to name the disagreement. */
    if (f[0] === 'remoteop.answer') {
      if (f.length < 5 || !f[1] || !f[2] || !f[3] || !f[4])
        throw new Error('a remoteop.answer notice was short of its fields — every answer names the rendezvous ' +
                        `token, the TIMELINE of the flow that ran the program, and the completion: ${record}`);
      const r = reads.get(f[1]);
      if (!r)
        throw new Error(`a peer answered under a rendezvous token this zone never minted, or one already ` +
                        `handed back: ${f[1]}. The token is the zone's own name for (instance, request), so ` +
                        'an unknown one is a relay that invented a rendezvous rather than echoing one');
      /* ONE TIMELINE ANSWERS ONE QUESTION ONCE — the answering flow spends the token off its row as it
         answers, so a repeat under one token from one world is that instance emitting twice, which is
         indistinguishable from a second timeline without the world and would fork the asker an arm into a
         timeline another arm already holds. */
      if (r.by.includes(f[2]))
        throw new Error('the peer answered one cross-agent operation TWICE from the SAME timeline — token ' +
                        `${f[1]}, world ${f[2]}`);
      r.by.push(f[2]);
      crossSend(e, r.asker, ['remote', String(r.id), f[2], f[3], b64(f.slice(4).join('\t'))].join('\t'));
      flush();
      return;
    }
    /* `remoteop.exhausted <token>` — no timeline of the answering instance holds the operation any more, and the
       last one let it go by answering or refusing, so no answer follows. The asker retires the standby its
       family keeps for later timelines' answers; the token is spent. */
    if (f[0] === 'remoteop.exhausted') {
      if (f.length < 2 || !f[1]) throw new Error(`a remoteop.exhausted notice carried no token: ${record}`);
      const r = reads.get(f[1]);
      if (!r) throw new Error(`an exhausted token names no operation this zone asked: ${f[1]}`);
      reads.delete(f[1]);
      crossSend(e, r.asker, ['exhausted', String(r.id)].join('\t'));
      flush();
      return;
    }
    /* `remoteop.retracted <token>` — an operation handed BACK, because the instance holding it parked while
       still holding it. The record and the token do not have one lifetime and that is the whole reason this
       arm exists: the record is text whose names are global, while the TOKEN is a name in THIS zone's
       namespace and dies with this zone's session.
       IT IS RE-ISSUED HERE RATHER THAN WAITED FOR, and that is where this channel differs from `route.mjs`.
       There the asking instance's whole request register is re-read every step, so a forgotten read is
       re-offered by the engine itself; here the child announces its bill only when the bill CHANGES, and a
       retraction changes the bill of the PERFORMING instance rather than the asking one. So a zone that merely
       forgot the token would leave the asking flow parked on a question nobody holds any more, with nothing
       anywhere able to say so. */
    if (f[0] === 'remoteop.retracted') {
      if (f.length < 2 || !f[1]) throw new Error(`a remoteop.retracted notice carried no token: ${record}`);
      const r = reads.get(f[1]);
      if (!r) throw new Error(`a retracted token names no operation this zone asked: ${f[1]}`);
      reads.delete(f[1]);
      askOperation(r.asker, r.id, r.op, r.doc, e);
      return;
    }
    /* `world.gone <name>` — a world of the sending instance is finished with, so every peer holding a COW
       segment keyed on that name can drop it. BROADCAST, and that is the design rather than this zone being
       lazy: the sending engine deliberately does not record which peers a flow reached, because releasing a
       world with no segment is a no-op and tracking it would be state kept only to avoid one. Only the zone
       knows what the other instances are, which is this record's whole reason to exist. */
    /* `navigable.open <child> <creator> <opener>` — an auxiliary navigable the engine created and holds
       (navigable_notice.h). Nothing is provisioned; this zone records the navigable's opener, the creator or
       null, so a later navigation of it into a peer is bounded by this record rather than by the engine's word.
       The creator must be a document of this instance and the child's name minted from it, as for a create. */
    if (f[0] === 'navigable.open') {
      const O = NAVIGABLE_NOTICE.open;
      if (f.length !== O.parts || !f[O.child] || !f[O.creator] || !f[O.opener] || !f[O.sandboxFlags] ||
          !f[O.provenance] || (f[O.driven] !== 'driven' && f[O.driven] !== 'undriven') ||
          (f[O.pinned] !== 'pinned' && f[O.pinned] !== 'unpinned'))
        throw new Error(`a navigable.open notice does not match navigable_notice.h's open table: ${record}`);
      const opened = askerRecord(e, [f[O.creator]], 'creator');
      const allowedOpener = { doc: f[O.creator], origin: e.origin };
      const openRefusal = opened.refusal ||
        (ZONE.docRecordNameParent(f[O.child]) !== f[O.creator]
          ? ZONE.docRecordAskerRefusal('child', 'not-minted', f[O.child])
          : ZONE.docRecordOpenerClaim(f[O.opener], allowedOpener));
      if (openRefusal) {
        e.ready.push(decline(`navigable.open ${f[O.child]} — ${askerRefusal(e, openRefusal)}`));
        return;
      }
      /* The popup's record, composed by HTML §7.3.1.7's and §7.1.5's rules from the creator's record and never
         from the engine's answer to them (docRecordAuxiliary): null is the creator's sandboxed auxiliary
         navigation flag, which refuses the navigable and every navigation of it into a peer. */
      const auxOwn = ZONE.docRecord(f[O.provenance], f[O.driven], f[O.pinned], f[O.sandboxFlags],
                                    ZONE.docRecordAddressSpace(opened.doc));
      const auxDoc = ZONE.docRecordAuxiliary(opened.doc, auxOwn);
      if (auxDoc === null) {
        const sandboxed = ZONE.docRecordAskerRefusal('child', 'sandboxed', f[O.child]);
        recordOpener(f[O.child], e.docId, null, true);
        e.ready.push(decline(`navigable.open ${f[O.child]} — ${askerRefusal(e, sandboxed)}`));
        return;
      }
      heldRecords.set(f[O.child], { root: e.docId, doc: auxDoc });
      recordOpener(f[O.child], e.docId,
                   ZONE.docRecordNavigableIdentity(f[O.opener]) === null ? null : allowedOpener);
      return;
    }
    /* `navigable.committed <held>` — the engine built the Document of the load this zone holds `held` for in
       its own heap, so nothing will name the token again and the response is released. A token this instance
       does not hold names nothing to release: it was released already, or held by a session before a park. */
    if (f[0] === 'navigable.committed') {
      if (f.length !== 2 || !f[1]) throw new Error(`a navigable.committed notice did not name one token: ${record}`);
      e.held.delete(f[1]);
      return;
    }
    if (f[0] === 'world.gone') {
      if (f.length < 2 || !f[1]) throw new Error(`a world.gone notice carried no world name: ${record}`);
      for (const i of instances) if (i !== e && i.live) crossSend(e, i, `world-gone\t${f[1]}`);
      flush();
      return;
    }
    if (f[0] === 'world.parked') {
      if (f.length < 2 || !f[1]) throw new Error(`a world.parked notice carried no vector: ${record}`);
      parkedWorlds.push(f[1]);
      return;
    }
    /* `fetch.cancel <identity>` — no flow is owed this request any more: a park's seven-field identity, sent when the
       pair's last outstanding park leaves unanswered (solver/engine.c's engine_pending_withdrawn), or a rendezvous id (engine_host_terminate), the two keys
       its answer would be written under. Fetch §2 Infrastructure makes an aborted and a terminated controller
       both canceled, so both are one act here. The send ends through its signal and its key is released, so its
       answer is never written and a later park of the same key is worked anew. A key with no send was cancelled
       before this zone was shown it. A rendezvous may be withdrawn after its answer was written, which the
       engine refuses as naming no register; a park is cancelled only while no answer has reached it. */
    if (f[0] === 'fetch.cancel') {
      if (f.length !== 8 && !(f.length === 2 && /^[1-9][0-9]*$/.test(f[1])))
        throw new Error(`a fetch.cancel notice names neither a rendezvous id nor a park's seven fields: ${record}`);
      const key = f.length === 2 ? `req:${f[1]}` : fetchKey(f.slice(1));
      const send = e.sends.get(key);
      if (send === undefined) return;
      if (e.owed.get(key) !== send.entry)
        throw new Error(`a cancelled send's owed answer is not its own: ${record} — payRound releases a send ` +
                        'with its owed entry, so a send still recorded is still owed');
      send.cancelled = true;
      e.sends.delete(key);
      e.answered.delete(key);
      /* Its owed answer, produced or not, is taken back with its key, so no round writes it. */
      e.owed.delete(key);
      send.controller.abort();
      return;
    }
    throw new Error(`the host emitted a NOTICE under the operation \`${f[0]}\`, which this zone does not ` +
                    `route: ${record} — a notice this zone drops is a document nothing runs or a message ` +
                    'nothing delivers, and every read through it parks its flow for the rest of the session');
  }

  /* THE PRODUCT'S OWN DOCUMENT, AND IT IS A SERIES NOW RATHER THAN A TERMINAL LINE — the engine's
     `qjs_emit_partial` writes one on every census sample (test_forced.c's `--abi` loop), so what arrives here
     is a sequence of whole snapshots of one register and never a stream to be merged. ASSIGNMENT IS THEREFORE
     CORRECT AND IS NOT AN ACCIDENT OF THE OLD SHAPE: main.c composes the document WHOLE per call, so the
     freshest one supersedes every earlier one and appending two would double every finding in the older half.
     AND IT IS ECHOED AT ARRIVAL, FOR THE REASON THE CENSUS ARM BELOW ALREADY STATES IN ITS OWN WORDS — "a
     line held for a summary is a line a `SIGKILL` deletes". The report at the bottom of this file prints
     `root.result` on STDOUT, and a process killed at its budget never reaches it; a real page's run is
     ALWAYS killed, which is the whole of why the engine started streaming these. A zone that captured the
     stream and printed it only on a clean exit would have re-imposed, one process out, exactly the gate the
     child just removed.
     ON STDERR AND NOT ON STDOUT, which is the same split the census arm takes and for a reason this zone
     cannot trade away: `console.log`'s stdout is the PURE result document `peergate.mjs` reads it as, so a
     second document written there would be two JSON values on a channel whose reader does one parse.
     VERBATIM AND NOT A DIGEST, for the census arm's reason exactly: this document carries the endpoint
     surface, its example values, the `@S` array and the page errors, and a field list chosen HERE would be a
     second contract over `result_json` maintained by hand in a reader. What this zone adds is the INSTANCE
     and the SNAPSHOT ORDINAL, which the engine cannot know and which are what make a truncated tail
     countable and a multi-instance drive readable.
     ITS COST IS BYTES AND IT IS STATED: the document GROWS with the finding set and one goes out per census
     sample, so a long productive run writes a great deal of stderr. That is the same trade the five census
     lines already take — two hundred-odd rows apiece, verbatim, per sample — and the alternative is the one
     this arm exists to refuse. A reader who wants only the last takes the last; a reader who wants none
     redirects stderr, and stdout is still the one document. */
  /* The census of the sends instance `e`'s document made (lib/send-coalesce.js): sends, asks a record answered,
     and identities. Said beside each @RESULT, so a run a backstop cuts still has the series, and at the end. */
  const sayCoalesced = (e) => {
    const c = ZONE.sendCoalesceCensus('engine:' + e.docId);
    console.error(`[trusted] [${e.tag}] send coalescing for engine:${e.docId}: ` + (c === null
      ? 'no send spoke as this document' : `sends=${c.sends} answers=${c.answers} identities=${c.identities}`));
  };
  /* How instance `e`'s answers were delivered: reads, answers written, the work skipped at stalls, and the
     wall time polls spent waiting for a peer's clock. Said beside each @RESULT and at the end, as the coalescing
     census is. */
  /* The zone's census of every fired-send entry so far (safe-fetch.js's safeFetchEgressCensus), all documents
     together, said where the coalescing census is. */
  const sayEgressCensus = (e) => {
    const c = ZONE.safeFetchEgressCensus();
    console.error(`[trusted] [${e.tag}] egress entries: ` +
                  (Object.keys(c).sort().map((k) => `${k.replace(' ', '/')}=${c[k]}`).join(' ') || 'none'));
  };
  const sayDelivery = (e) => {
    const d = e.delivery;
    console.error(`[trusted] [${e.tag}] reply delivery at work ${e.clock.work} (+${e.clock.skip} skipped): polls=${d.polls} ` +
                  `stalls=${d.stalls} delivered=${d.delivered} streamed=${d.streamed} ` +
                  `owed=${e.owed.size} pollWaits=${d.pollWaits} ` +
                  `pollWaitMs=${d.pollWaitMs.toFixed(1)} inbox=${e.inbox.length} ` +
                  `peerLatencyWork=${ZONE.PEER_RECORD_LATENCY_WORK}`);
    /* Each answer still owed, in announcement order: whether the wire has settled it, the record now owed of a
       streamed one, the bytes kept, and its key, so a reader sees what a parked page waits on. */
    for (const x of [...e.owed.values()].sort((a, b) => a.ordinal - b.ordinal))
      console.error(`[trusted] [${e.tag}] owed answer: settled=${x.settled} record=${x.record} bytes=${x.bytes} ` +
                    `streamed=${x.stream !== null} ${x.key.replace(/\t/g, ' ').slice(0, 160)}`);
  };
  async function onLine(e, line) {
    if (line.startsWith('@RESULT ')) {
      const text = line.slice('@RESULT '.length);
      let doc;
      try { doc = JSON.parse(text); } catch (err) {
        throw new Error(`instance [${e.tag}] wrote a complete @RESULT line of ${Buffer.byteLength(text)} byte(s) ` +
                        `that is not JSON (${err.message}) — the engine composes it with result_json, so this ` +
                        'is a defect in that writer, not a record this zone may read');
      }
      e.result = text;
      e.results += 1;
      /* Its identities join the product under the origin this zone provisioned the cluster at. */
      for (const x of ZONE.noveltyAbsorb(e.origin, doc._novelty, e.noveltyCounted).refused)
        console.error(`[trusted] [${e.tag}] a novelty line was refused (${x.reason}): ${x.line}`);
      console.error(`[trusted] [${e.tag}] @RESULT#${e.results} ${line}`);
      sayCoalesced(e);
      sayEgressCensus(e);
      sayDelivery(e);
      return;
    }
    /* THE DENOMINATION THIS INSTANCE'S SLICE IS MEASURED IN, WHICH IS WHAT DECIDES WHETHER ANY NUMBER BELOW
       IS QUOTABLE AT ALL. solver/quantum.c announces it once per instance at the FIRST SLICE, and this zone
       used to THROW on it — `the host wrote a record under the verb @QUANTUM, which this zone does not
       carry` — on the first line the native host writes, so the whole native path died before a document was
       ever fetched. That throw was RIGHT (an unrouted record is a fact nothing reads), and the repair is the
       reader rather than a case that swallows the line: engine/build.mjs already matches this marker and
       extension/bridge.js already reads the FIELD form off the document, so this zone was the third reader
       and the only one missing.
       THE LINE AND THE FIELD ARE NOT INTERCHANGEABLE and quantum.c says which is which: the LINE reports
       what a STAGE DID, so a host that opened no slice prints none, while the FIELD reports what this HOST
       IS and rides every document. So an ABSENT line here means NO SLICE WAS EVER OPENED — never an unknown
       denomination, which quantum.c calls the one thing that is never true — and the report below states it
       that way rather than as a missing measurement. */
    if (line.startsWith('@QUANTUM ')) {
      let q;
      try { q = JSON.parse(line.slice('@QUANTUM '.length)); }
      catch (err) {
        throw new Error(`the host announced a quantum whose payload will not parse: ${line} — quantum.c ` +
                        'composes it with the same JSON grammar `@COLD`, `@HEAP` and `@SWAP` use, so a ' +
                        `payload this zone cannot read is the two grammars having parted (${err.message})`);
      }
      /* Asserted, not defaulted, each field by name: `sliceWork` is the budget, and `price`/`priceIsCpu` what
         the census's microsecond rows are read on. */
      if (!(Number.isSafeInteger(q.sliceWork) && q.sliceWork > 0))
        throw new Error(`the host announced a quantum with no positive integer \`sliceWork\`: ${line}`);
      if (typeof q.price !== 'string' || !q.price || typeof q.priceIsCpu !== 'boolean')
        throw new Error(`the host announced a quantum with no \`price\` string or boolean \`priceIsCpu\`: ${line}`);
      /* ONCE PER INSTANCE IS THE PRODUCER'S CONTRACT (`g_announced`), so a second line from one instance is
         that contract broken and not a refinement to take. */
      if (e.quantum !== null && JSON.stringify(e.quantum) !== JSON.stringify(q))
        throw new Error(`instance [${e.tag}] announced two different quanta — ` +
                        `\`${JSON.stringify(e.quantum)}\` then \`${JSON.stringify(q)}\`; quantum.c announces once per ` +
                        'instance, so two answers mean one of them belongs to a program this zone is not ' +
                        'driving');
      e.quantum = q;
      /* AND IT IS ECHOED THE MOMENT IT ARRIVES, FOR THE REASON THE CENSUS ARM BELOW ALREADY ARGUES AND WHICH
         IS STRONGER HERE. That arm echoes rather than accumulates because a real page's frontier neither
         drains nor stalls inside anybody's budget, so a reader who waits for the report at the bottom of
         this file gets nothing from exactly the runs that matter. This line is the DENOMINATION those
         censuses are measured in — this arm's own banner above calls it "WHAT DECIDES WHETHER ANY NUMBER
         BELOW IS QUOTABLE AT ALL" — and it was CONSUMED and not echoed, so its only reader was that same
         end-of-session report. A killed run therefore carried fifteen echoed census lines and no statement
         of what any of them was a reading of.
         MEASURED on `run-native-cross-process-peer-transport` at 37a48ea8, whose stage was ended by its
         gate's own 182-second backstop: three instances echoed five census markers each, every one of them
         with `slices` at 1 and a `sliceUs` beside it — so a slice WAS opened in each, which is the
         condition solver/quantum.c announces on, so each instance DID write the line this arm swallowed.
         The report that would have stated it is below `loops`, which that run never reached.
         WHAT THIS DOES NOT FIX, SAID HERE BECAUSE THE NEXT READER WILL ASK IT. `engine/build.mjs`'s
         `quantumDenomination` matches `^@QUANTUM {` — anchored, unprefixed — and its BROKEN-CONTRACT throw
         fires only when `^@COLD {` also matches, so BOTH of its anchors are blind to every stage hosted
         here, because this zone prefixes each record with the instance that wrote it. That stage therefore
         falls to the quiet "this stage printed no @QUANTUM line" sentence rather than to the throw, and it
         does so for a stage that opened three slices. The repair is that reader's and not this line's: a
         zone that forged an unprefixed engine record it did not write would be answering for which instance
         spoke, which is the one thing the tag exists to say.
         RETIREMENT: this record goes when build.mjs reads the denomination through the same tagged grammar
         it reads a hosted census through, because the absence of a line is then the absence of a slice at
         both readers instead of at one. */
      console.error(`[trusted] [${e.tag}] ${line}`);
      return;
    }
    /* THE PERIODIC SCHEDULER CENSUS — @SWAP, @COLD, @HEAP, @WFQ, @FORKAT, written by solver/engine.c's
       `engine_census_emit` once per sampled round and ECHOED HERE THE MOMENT IT ARRIVES.
       WHY IT IS ECHOED RATHER THAN ACCUMULATED, WHICH IS THE WHOLE POINT OF THE ARM. `@RESULT` is composed
       when the frontier DRAINS or STALLS, and a real page's frontier does neither inside any budget anyone
       has given one — every real-site run of this zone has ended on a signal with no result document at all.
       A reader who waits for the report at the bottom of this file gets NOTHING from exactly the runs that
       needed explaining, so a line held for a summary is a line a `SIGKILL` deletes. It goes out at arrival,
       on STDERR, which is where every other sentence this zone says goes and which keeps `console.log`'s
       stdout the pure result document `peergate.mjs` reads it as.
       VERBATIM AND NOT A DIGEST, deliberately. These five lines carry upwards of two hundred rows between
       them and each row has a KIND — @COLD's `live` is a gauge, its `forks` and `steps` are lifetime counters
       — so a field list chosen here would be a second contract over the engine's census, maintained by hand
       in the reader, which is the drift CLAUDE.md's §AN-AUDITOR-DERIVES-THE-RULE names. The bytes are the
       engine's own; what this zone adds is the INSTANCE, which the engine cannot know and which is what makes
       a multi-instance drive readable.
       THE SAMPLE ORDINAL IS THE ENGINE'S, AND THE PER-MARKER COUNT BELOW IS A CROSS-CHECK RATHER THAN THE ONLY
       COPY OF IT. This clause read `the INSTANCE and the SAMPLE ORDINAL, which the engine cannot know`, and
       that was true of the instance and false of the ordinal: solver/engine.c's `engine_census_emit` numbers
       each sample and splices `censusSeq` onto the lines it writes, which is one static counter and nothing an
       emitter cannot hold. It is kept in its own words because a reader who re-derives it from the
       multi-instance argument beside it will re-add it to both halves. What the count below is worth once a
       line states its own number is the DISAGREEMENT between the two: the echo prints them side by side, so a
       count here BELOW the ordinal on the line is lines LOST between the child and this zone, which neither
       copy alone can say. Not asserted, deliberately — this zone is INTERPRETED FROM THE TREE and the emitter
       is live only after a build, so a check on that row here would be the half-deployed state
       §A-CROSS-BOUNDARY-DIFF forbids; the retiring observation is that row occurring in the native ABI's own
       built binary, and the act that would change it is a build-and-install by the one role that may.
       THE PAYLOAD IS ASSERTED TO PARSE AND NEVER SWALLOWED, on the same ground the `@QUANTUM` arm above
       states: these composers speak one JSON grammar, so a payload this zone cannot read is the two grammars
       having parted and is a failure rather than a line to drop. */
    /* A dev build's closing heap walk (solver/engine.c's engine_session_close, composed by result.c's
       result_heap_walk_json): written once, at rest, before the session's `@RESULT`. It is not a census row,
       so it is parsed, echoed and read by nothing here. */
    if (line.startsWith('@HEAPWALK ')) {
      let w;
      try { w = JSON.parse(line.slice('@HEAPWALK '.length)); }
      catch (err) {
        throw new Error(`instance [${e.tag}] wrote a \`@HEAPWALK\` whose payload will not parse: ` +
                        `${line.slice(0, 200)} (${err.message})`);
      }
      if (w === null || typeof w !== 'object' || Array.isArray(w))
        throw new Error(`instance [${e.tag}] wrote a \`@HEAPWALK\` that is not an object: ${line.slice(0, 200)}`);
      console.error(`[trusted] [${e.tag}] ${line}`);
      return;
    }
    /* The pick ledger (solver/pick_ledger.h), written only when the host arms it: `@PICKCOLS` names the columns
       once, then one `@PICK` row per dispatch. Echoed verbatim and read by nothing here; a row whose field count
       is not the named one is the two grammars having parted. */
    if (line.startsWith('@PICKCOLS ') || line.startsWith('@PICK ')) {
      const cols = line.slice(line.indexOf(' ') + 1).split('\t').length;
      if (line.startsWith('@PICKCOLS ')) e.pickCols = cols;
      else if (e.pickCols !== cols)
        throw new Error(`instance [${e.tag}] wrote a \`@PICK\` row of ${cols} field(s) under ` +
                        `${e.pickCols === undefined ? 'no @PICKCOLS line' : `@PICKCOLS naming ${e.pickCols}`}: ` +
                        line.slice(0, 200));
      console.error(`[trusted] [${e.tag}] ${line}`);
      return;
    }
    for (const marker of CENSUS_MARKERS) {
      if (!line.startsWith(marker + ' ')) continue;
      const payload = line.slice(marker.length + 1);
      let c;
      try { c = JSON.parse(payload); }
      catch (err) {
        throw new Error(`instance [${e.tag}] wrote a \`${marker}\` census whose payload will not parse: ` +
                        `${line.slice(0, 200)} — solver/result.c and solver/decide.c compose all five with ` +
                        'the same grammar `@QUANTUM` uses, so an unreadable one is the two grammars having ' +
                        `parted (${err.message})`);
      }
      if (marker === '@COLD') {
        /* ONE ROW IS READ AND IT IS ASSERTED RATHER THAN DEFAULTED. solver/result.c emits every row of this
           census including the zeroes, precisely so that an ABSENT row and a ZERO row stay different facts,
           and a `??` here would turn a producer that stopped writing `live` into a plausible datum — which
           is the defect that made `@RESUMED` read 0 for every session there has ever been. */
        if (typeof c.live !== 'number')
          throw new Error(`instance [${e.tag}]'s \`@COLD\` census carries no numeric \`live\` — it is the ` +
                          'frontier\'s own member count and the one row this zone reads off the line, so a ' +
                          'census without it is a producer this reader is no longer paired with: ' +
                          line.slice(0, 200));
        e.census.n += 1;
        if (e.census.firstLive === null) e.census.firstLive = c.live;
        e.census.lastLive = c.live;
      }
      /* THE ORDINAL IS PER MARKER AND NOT PER BLOCK, so a line's number is a fact about its OWN stream. A
         block ordinal would be a POSITION inside a set this reader does not control, and the one thing it
         would be used for — noticing a truncated tail — is exactly what five independent counts already say
         better: a killed run ends mid-block, and five counts that no longer agree is where it stopped. */
      e.census.byMarker.set(marker, (e.census.byMarker.get(marker) || 0) + 1);
      console.error(`[trusted] [${e.tag}] ${marker}#${e.census.byMarker.get(marker)} ${line}`);
      return;
    }
    const f = line.split('\t');
    if (f[0] === 'fetch') {
      if (f.length !== 17)
        throw new Error('the host announced a fetch that is not ' +
                        '`fetch<TAB>METHOD<TAB>DESTINATION<TAB>INITIATOR<TAB>PROVENANCE<TAB>PINNED<TAB>DRIVEN<TAB>CREDENTIALS<TAB>' +
                        'MODE<TAB>REFERRER_POLICY<TAB>REFERRER<TAB>HEADERS<TAB>BODY<TAB>ADDRESS<TAB>ASKERS<TAB>URL<TAB>CONTENT`: ' +
                        `${line} — the bill is ` +
                        'the pending line verbatim and this zone splits it where the engine joined it, so a ' +
                        'short record is the two grammars having parted');
      const [, method, destination, initiator, provenance, pinned, driven, credentials, mode, referrerPolicy,
             referrer, headersKey, bodyKey, address, askerSet, url, contentField] = f;
      const id = [method, mode, referrerPolicy, referrer, headersKey, bodyKey, url];
      /* The header list and body the two digest words name (test_forced.c's abi_say_fetches). */
      const content = fetchContent(headersKey, bodyKey, contentField, line);
      /* The asking documents (solver/engine.h's ASKERS), each named once; workFetch judges the line by them. */
      const askers = askerSet.split(',');
      if (askers.some((a, i) => a === '' || askers.indexOf(a) !== i))
        throw new Error(`the host announced a fetch whose asker set \`${askerSet}\` is not a comma-joined set ` +
                        'of document names — the engine writes each folded park\'s document once');
      /* The request's referrer policy (after Fetch §4.1 "Main fetch" gave an empty one the policy container's)
         and its referrer ("no-referrer" or a URL), both part of the identity the reply is keyed on;
         extension/bridge.js's `pendingRequest` asserts the same shape. */
      if (!REFERRER_POLICIES.includes(referrerPolicy))
        throw new Error(`the host announced a fetch with the referrer policy \`${referrerPolicy}\`, which ` +
                        'Referrer Policy §3 does not define');
      if (referrer !== 'no-referrer' && !URL.canParse(referrer))
        throw new Error(`the host announced a fetch with the referrer \`${referrer}\`, which is neither ` +
                        '"no-referrer" nor a URL — the engine resolves Fetch §2.2.5\'s "client" before joining');
      /* Only the modes whose reader is the asking page travel on this channel (extension/bridge.js's
         `pendingRequest` gives the reason): the three a page reads a reply in, and a WebSocket's handshake
         (WebSockets §2.2 "Opening handshake"). A `navigate` here would skip the response tainting. */
      if (mode !== 'same-origin' && mode !== 'cors' && mode !== 'no-cors' && mode !== 'websocket')
        throw new Error(`the host announced a fetch in the mode \`${mode}\` — a reply on this channel returns ` +
                        'to the page that asked, so only `same-origin`, `cors`, `no-cors` and a `websocket` ' +
                        'handshake may arrive here');
      const key = fetchKey(id);
      /* AN ANSWER IS ALREADY OWED FOR THIS PAIR — it is in flight, or it is queued for the next write. Either
         way this announcement names the SAME outstanding record, because the child has not been let go since
         the answer was composed, so working it a second time would fetch one address twice for one park. Once
         the write goes out the key is released and the next announcement is a FRESH park (see `track`). */
      if (e.answered.has(key)) return;
      const send = { controller: new AbortController(), cancelled: false, entry: owe(e, key) };
      e.sends.set(key, send);
      /* The pending line this send is worked from, verbatim: a refusal answers it (declineRequest). */
      const judged = f.slice(1, 16).join('\t');
      track(e, key, workFetch(e, id, judged, destination, initiator, provenance, pinned,
                                                driven, credentials, address, askers, content, send));
    } else if (f[0] === 'request') {
      /* `request<TAB>id<TAB>asker<TAB>op` (solver/engine.h's engine_host_requests). */
      if (f.length < 4 || !f[2])
        throw new Error(`the host announced a request that is not \`request<TAB>id<TAB>asker<TAB>op\`: ${line}`);
      const id = Number(f[1]), asker = f[2], op = f.slice(3).join('\t');
      const key = `req:${f[1]}`;
      if (e.answered.has(key)) return;
      if (!Number.isInteger(id))
        throw new Error(`the host announced a request whose id is not a number: ${line} — the id is the ` +
                        'rendezvous inside that instance, so an unreadable one would answer whatever request ' +
                        'zero belongs to');
      e.answered.set(key, Promise.resolve());
      /* The asking document's record, which the two arms this zone performs judge by; a request whose asker
         is no document of this instance is declined whatever its operation, by the one rule the fetch bill's
         askers are held to. */
      const asked = askerRecord(e, [asker], 'asker');
      if (asked.refusal) {
        e.ready.push(declineAnswer(id, `\`${op.slice(0, 120)}\` — ${askerRefusal(e, asked.refusal)}`));
        return;
      }
      const doc = asked.doc;
      /* Every cross-agent operation routes the same way: a member of a navigable's Window, the close of a
         traversable, and the internal methods a lent object performs. They differ in what the peer resolves,
         not in who resolves it, so this is a prefix and not a list: a row added to core/frame/remote_op.c's
         OPS table reaches its instance with nothing here to remember. */
      if (op.startsWith('windowproxy.') || op.startsWith('object.')) {
        askOperation(e, id, op, doc, e);
      } else if (op.startsWith('document.fetch\t')) {
        /* `document.fetch<TAB><provenance><TAB><driven><TAB><pinned><TAB><destination><TAB><referrer policy><TAB><method><TAB><content-type><TAB><body><TAB><url>` —
           §7.4.5's load for a document THIS instance holds,
           answered here rather than routed, because routing a same-origin load to a peer would be answering
           it out of another agent.
           THE RECORD STATES ITS PROVENANCE NOW AND THIS ARM USED TO PASS `null` FOR IT — `navigate`'s own word
           for "the record does not state it", which §Attacker-sources makes a crash at the decision, so every
           same-origin child navigable of every session was declined at every unwidened origin. The record
           names the same word its cross-agent twin above carries, taken off the same load job, so the two
           callers reach one decision from one fact: the agent boundary decides WHERE a document is built and
           never WHETHER this zone may spend the network on it.
           Split at the first eight tabs after the verb, address last: a URL cannot contain a tab (URL Standard
           §4.4 "URL parsing" strips every ASCII tab from its input), the four tokens in front of the policy are
           ASCII lowercase words, the policy is a Referrer Policy §3 policy or "", and the method, content-type
           and body are HTML §7.4.5 step 6's (`GET`, "" and `-` with no POST resource). This host composes no
           Referer for a document load and reads the destination and policy nowhere. */
        const entry = owe(e, key);
        track(e, key, (async () => {
          const args = op.slice('document.fetch\t'.length);
          const f = [];
          let at = 0;
          for (let k = 0; k < 8; k++) {
            const t = args.indexOf('\t', at);
            if (t < 0) { f.length = 0; break; }
            f.push(args.slice(at, t));
            at = t + 1;
          }
          const request = f.length === 8 ? documentRequestOf(f[5], f[6], f[7]) : null;
          if (f.length !== 8 || f[0] === '' || f[1] === '' || f[2] === '' || f[3] === '' ||
              at >= args.length || typeof request === 'string')
            throw new Error('a document.fetch request is not ' +
                            '`document.fetch<TAB><provenance><TAB><driven><TAB><pinned><TAB><destination><TAB>' +
                            '<referrer policy><TAB><method><TAB><content-type><TAB><body><TAB>' +
                            `<url>\`: ${op}${typeof request === 'string' ? ' (' + request + ')' : ''} — ` +
                            'core/frame/navigable.c writes all nine fields on every path, the policy possibly ' +
                            'empty, so this zone and that job no longer share a grammar');
          const loaded = await navigate(args.slice(at), e.docUrl, 'document.fetch', f[0], f[1], f[2], doc, request);
          if (loaded.declined) { answerOwed(entry, declineAnswer(id, loaded.declined)); return; }
          /* A RESPONSE OF ANOTHER ORIGIN NEVER REACHES THE ASKING INSTANCE. Judged by this zone's own record of
             that instance's origin and the response URL it fetched: the asker learns only the destination's
             origin and a token (`peer`, `held`), and the `navigable.navigate` naming that token provisions or
             joins the destination's instance with this response, so the server is asked once. A browser
             process commits a cross-site navigation to the destination's renderer the same way. */
          const destOrigin = new URL(loaded.url).origin;
          if (destOrigin !== e.origin) {
            const held = `h${++heldSerial}`;
            e.held.set(held, { address: args.slice(at), loaded });
            answerOwed(entry, ['answer', String(id), b64(JSON.stringify({ peer: stampOrigin(destOrigin), held })),
                               '0', b64(new Uint8Array(0))].join('\t'));
            return;
          }
          /* The answer is the response record (Fetch §2.2.6, core/fetch/fetch.h's fetch_reply_new shape) with
             the document as bytes beside it, plus `setCookies` and `held`, through the reply seam, which records
             it under the request's identity. A network error is a record with no body: the navigable gets the
             empty Document of a load that did not load. `setCookies` is empty: this host's loads carry no
             cookie jar (see the header). The response is held under `held` until the engine builds the Document
             here (`navigable.committed`) or names the token on a swap or peer record. */
          const held = `h${++heldSerial}`;
          e.held.set(held, { address: args.slice(at), loaded });
          const meta = loaded.reply !== null ? loaded.reply
            : { status: 0, statusText: '', headers: [], urlList: [loaded.url] };
          answerOwed(entry, ['reply', String(id), loaded.how, doc.reach,
                             b64(JSON.stringify({ ...meta, setCookies: [], held })),
                             loaded.reply !== null ? b64(loaded.bytes) : ABSENT].join('\t'));
        })());
      } else if (op.startsWith('xhr.send\t')) {
        const send = { controller: new AbortController(), cancelled: false, entry: owe(e, key) };
        e.sends.set(key, send);
        track(e, key, workXhr(e, id, doc, op.slice('xhr.send\t'.length), send));
      } else {
        /* A REQUEST THIS ZONE DOES NOT CARRY IS REFUSED IN WORDS AND NOT LEFT SILENT: leaving it unanswered
           parks the asking flow for the rest of the session while the frontier reports nothing, which from
           outside is indistinguishable from a page that is merely slow. */
        e.ready.push(declineAnswer(id,
          `\`${op.slice(0, 120)}\` — an operation this zone does not carry. It routes ` +
          'the `windowproxy.*` operations, the `object.*` internal methods, `document.fetch` and `xhr.send`, ' +
          'and an ' +
          'operation outside ' +
          'those is one the engine emits for and nothing performs'));
      }
    } else if (f[0] === 'notice') {
      await onNotice(e, line.slice('notice\t'.length));
    } else if (f[0] === 'poll' && f.length === 2) {
      /* A running child asking to be paid, the round that carries the reply path on a frontier that never
         empties. It is paid every answer the wire has produced and the peer records due at its work; it never
         waits on the wire, since the engine lands an answer on its flow's path and waits there for it alone.
         `e.stalled` is not set: it records which children are out of work, and the session-end arm in `flush`
         reads it, so a polling child marked stalled could be told nothing more is coming while it runs. */
      readAt(e, 'poll', f[1]);
      e.delivery.polls++;
      /* A stalled peer this read's clock made safe is paid first, since this read may wait on it; then this one
         waits for every peer to pass the point where it could still cause a record due by its clock. */
      flush();
      const t0 = performance.now();
      await clusterWait(e);
      const waited = performance.now() - t0;
      if (waited >= 1) { e.delivery.pollWaits++; e.delivery.pollWaitMs += waited; }
      if (fatal) throw fatal;
      retryHeld();
      payRound(e);
      /* A stalled sibling is paid on the same pass, because work this round completed may be what it is parked
         on. It cannot reach the session-end arm from here: that arm requires every live instance stalled. */
      flush();
    } else if (f[0] === 'stalled' && f.length === 2) {
      e.stalled = true;
      readAt(e, 'stalled', f[1]);
      e.delivery.stalls++;
      /* Nothing runs on a stalled frontier: `flush` pays it what the wire has produced, or moves its clock to its
         earliest peer record's due point once no peer can cause an earlier one, and a send's answer arriving
         later calls `flush` itself (`track`). */
      if (fatal) throw fatal;
      retryHeld();
      flush();
    } else {
      throw new Error(`the host wrote a record under the verb \`${f[0]}\`, which this zone does not carry: ` +
                      `${line}`);
    }
  }

  /* A RECORD IS A LINE AND IS COMPLETE ONLY AT ITS NEWLINE, whatever its size: the engine's `@RESULT` grows with
     the finding set and reached 10.8 MB on a real page. The partial line is held as chunks and only each new
     chunk is searched, so a line costs its own length rather than its length squared. Bytes after the last
     newline when the channel ends are a record the engine never finished (a child killed mid-write) and are
     refused by name, never handed to a reader as though they were one. */
  async function drive(e) {
    let pending = [];

    for await (const chunk of e.child.stdout) {
      let from = 0, nl;
      while ((nl = chunk.indexOf('\n', from)) >= 0) {
        pending.push(chunk.slice(from, nl));
        const line = pending.join('');
        pending = [];
        from = nl + 1;
        await onLine(e, line);
      }
      if (from < chunk.length) pending.push(chunk.slice(from));
    }
    if (pending.length) {
      const tail = pending.join('');
      console.error(`[trusted] [${e.tag}] the channel ended inside a record: ${Buffer.byteLength(tail)} byte(s) ` +
                    `after the last newline, beginning \`${tail.slice(0, 40)}\`, which the engine never finished ` +
                    'writing. It is refused rather than read; the instance\'s last complete @RESULT, if any, ' +
                    'stands.');
    }
    e.live = false;
    e.held.clear();
    /* What its last notices caused is stamped at its last read, the read they preceded never having come. */
    for (const entry of e.unstamped.splice(0)) entry.due = ZONE.replyClockFloor(e.clock) + ZONE.PEER_RECORD_LATENCY_WORK;
    clockMoved();
    /* The instance's document ended, and its recorded sends with it (lib/send-coalesce.js), read first. */
    sayCoalesced(e);
    sayEgressCensus(e);
    sayDelivery(e);
    ZONE.sendCoalesceDocumentEnded('engine:' + e.docId);
    ({ code: e.exit, signal: e.signal } = await e.closed);
    /* HOW THIS INSTANCE ENDED, IN ONE PHRASE, so every reader below states the same fact the same way. */
    e.ended = (e.signal ? `on ${e.signal}` : `with code ${e.exit}`) +
              (e.abort !== null ? ` after the engine's record ${e.abort}` : '');
    /* AN INSTANCE LEAVING CAN BE WHAT UNBLOCKS THE REST — the stuck answer is GLOBAL, so it is re-asked here
       as well as at every stall. */
    retryHeld();
    flush();
  }

  /* THE SEED IS NOT REFERENCED. A person named this address and this zone fetched it; no agent created its
     navigable and no page holds a WindowProxy for it, so its frontier is entitled to DRAIN and its session to
     close — which is what produces the `@RESULT` this process exists to print. Stating it rather than leaving
     it off is the point of the flag being required: a root held open by mistake never finishes. */
  /* AND `observed` FOR THE ROOT'S REACH, WHICH IS THE SAME STATEMENT THE SEED FETCH ABOVE MAKES AND IS THE
     BASE OF EVERY JOIN THIS RUN COMPOSES: a person named this address on the command line. Every document
     the run reaches is composed against it, so a root stated any other way would silently re-grade the whole
     tree beneath it. */
  const rootDoc = observedDoc(docUrl);
  const root = await provision({ docId, url: docUrl, origin: new URL(docUrl).origin, at: 0, pathOrigin: 0,
                                 headers: seeded.meta.headers, bytes: seeded.bytes,
                                 facts: topLevelFacts(docUrl, ZONE.docRecordSandbox(rootDoc)),
                                 doc: rootDoc, creator: null, group: newGroup(),
                                 referenced: 0, opener: null });

  /* SHIFTED RATHER THAN `Promise.all`, because the list GROWS: a peer provisioned three rounds in appends its
     driver to this queue, and an `all` taken over the queue as it stood would return before that peer's
     channel had closed — this process would then exit with a live child on the other end of a pipe. */
  while (loops.length) await loops.shift();
  if (fatal) throw fatal;

  /* WHAT COULD NOT BE ROUTED FOR THE WHOLE SESSION. A held record is an asking flow parked on a question
     nothing will ever answer, so it is a failure and not a note — reported HERE because "no holder YET" and
     "no holder EVER" are the same observation until every instance has ended.
     AND ONCE THEY HAVE, THEY STOP BEING ONE OBSERVATION AND THIS ZONE OWNS THE DIFFERENCE. Two states end up
     here and they are different failures with different next diffs: a document NO INSTANCE WAS EVER
     PROVISIONED FOR (the create was declined, or a record named a document nothing announced — a routing or
     policy failure), and a document an instance HELD AND THEN LEFT (the holder ended while an asker was still
     parked on it — a LIFETIME failure, and the asker's read is one §7.2.1 would still answer). Reporting both
     as "no instance ever held" was measurable and measured: a three-instance chain whose middle process
     aborted printed it about a document that had been provisioned, run, and answered an earlier read from the
     same asker. That is the defect CLAUDE.md names at §@S — a rung whose ABSENCE and whose ZERO read alike —
     performed on the one report that says what this zone could not do. The routing table still holds the
     ended instance, so the answer is a lookup and never an inference. */
  if (held.length) {
    const everHeld = (h) => instances.filter((i) => i.docs.includes(h.doc));
    const orphaned = held.filter((h) => everHeld(h).length);
    const unknown = held.filter((h) => !everHeld(h).length);
    if (orphaned.length)
      console.error(`[trusted] ${orphaned.length} record(s) named a document whose instance HELD IT AND THEN ` +
                    'LEFT, so their askers were parked on a question that had an answerer and no longer ' +
                    `does: ${orphaned.map((h) => `${h.what} (instance ${everHeld(h).map((i) => i.tag)
                      .join(', ')} ended ${everHeld(h).map((i) => i.ended).join(', ')})`).join(' ; ')}`);
    if (unknown.length)
      console.error(`[trusted] ${unknown.length} record(s) named a document NO instance was ever provisioned ` +
                    `for, so their askers were parked on a question nothing answered: ${
                      unknown.map((h) => h.what).join(' ; ')}`);
  }
  if (parkedWorlds.length)
    console.error(`[trusted] ${parkedWorlds.length} foreign world vector(s) went to a residue this zone holds ` +
                  'no index for — a `world name -> parked document` index that outlives a session is what ' +
                  `would close it: ${parkedWorlds.join(' ')}`);
  /* EVERY PEER'S FINDINGS ARE REAL AND THIS ZONE PRINTS ONE DOCUMENT, WHICH IS STATED RATHER THAN LEFT TO BE
     DISCOVERED. A cross-origin child is a document that was explored, so its `@RESULT` is a finding set like
     any other; MERGING several into one report is a grammar this zone does not have — two documents, two
     bundle ids, two frontiers — and inventing one here would be this zone deciding what a finding set means. */
  for (const i of instances)
    if (i !== root)
      console.error(`[trusted] peer instance [${i.tag}] at ${i.docUrl} ended ${i.ended} and ` +
                    (i.result === null ? 'produced no @RESULT'
                                       : `produced ${i.results} @RESULT snapshot(s), the last of them ` +
                                         `${i.result.length} bytes, which this zone does ` +
                                         'not merge into the seed\'s'));
  /* AND THE PEER'S OWN FLOW BASE, WHICH IS THE ONE THING THE LINE ABOVE WAS NAMED AS NOT SAYING. Its
     paragraph is right that MERGING two finding sets is a grammar this zone does not have, and that reason
     does not reach a peer's OWN counters printed under its OWN tag: engine/route.mjs already prints exactly
     these per engine because it holds both in one process, and this host holds both too — one of them is a
     child process. So `i.result` was PARSED here and read by nothing, which is the write-with-no-reader half
     of §A-FIELD-A-CONSUMER-DEFAULTS with the value sitting in a variable.
     WHY THESE TWO ROWS AND NOT A DIGEST OF THE DOCUMENT. `_worldSegmentsMade` is solver/world.c's `g_seg_made`
     and that file's `world_segment` DCHECKs `w.doc != g_doc` — a segment is materialized for a FOREIGN world
     and for no other kind — so a nonzero count in a PEER is the arrival of another instance's world in this
     one, which the asking agent cannot produce and which no local flow of the peer's own can. That is the
     witness that the peer answered UNDER THE ASKING FLOW'S WORLD rather than out of its own baseline.
     `_flows` is solver/flow.c's `g_flows_created` and is printed BESIDE it rather than asserted on, because
     engine.c's `engine_perform` APPENDS the program to every live timeline instead of minting one — so a peer
     with a single boot flow answers a read without `_flows` moving at all, and a reader who took that row for
     the flow-base witness would be reading a number this transport does not raise.
     AND AN UNREADABLE DOCUMENT IS SAID AND NEVER ASSERTED. §Offensive-programming: a DCHECK stands only on a
     value this codebase computed, and SECURITY.md makes the engine UNTRUSTED — so a snapshot whose JSON this
     zone cannot parse, or one that carries neither row, is REPORTED as unreadable with what was actually
     seen. A throw here would hand an untrusted child an abort switch for the trusted zone, and a `|| 0` would
     turn "the peer never told us" into the number that means "no foreign world ever arrived". */
  for (const i of instances) {
    if (i === root) continue;
    let saw;
    if (i.result === null) {
      saw = 'UNREADABLE — this instance printed no @RESULT at all, so it stated no counters; an ABSENT ' +
            'document and a document reporting zero are different facts and this is the first';
    } else {
      let doc = null;
      try { doc = JSON.parse(i.result); } catch { doc = null; }
      if (doc === null || typeof doc !== 'object')
        saw = `UNREADABLE — this instance's last @RESULT (${i.result.length} bytes) is not JSON this zone ` +
              'can parse, so the rows below were never stated rather than stated as zero';
      else if (typeof doc._worldSegmentsMade !== 'number' || typeof doc._flows !== 'number')
        saw = 'UNREADABLE — this instance\'s last @RESULT carries no `_worldSegmentsMade`/`_flows` pair ' +
              '(solver/result.c emits both, so a document without them is a producer this zone does not know)';
      else
        saw = `_worldSegmentsMade=${doc._worldSegmentsMade} ` +
              `_worldSegmentsForked=${typeof doc._worldSegmentsForked === 'number' ? doc._worldSegmentsForked : '?'} ` +
              `_flows=${doc._flows} ` +
              `_switches=${typeof doc._switches === 'number' ? doc._switches : '?'}`;
    }
    console.error(`[trusted] peer instance [${i.tag}] flow base: ${saw}`);
  }
  routedPostJoin(instances);

  /* AND THE DENOMINATION IS SAID OUT LOUD BESIDE THE FINDINGS, because every total in the document this
     process is about to print was taken under it, and CLAUDE.md's rule is that an instrument measuring a
     budget STATES WHICH QUESTION IT ANSWERED: a slice a wall clock can end is one interleaving, while a slice
     of work alone is a function of the paths, which is the whole reason this host exists beside the wasm one. Printing it is
     what stops the next reader having to know which host produced a number.
     ABSENT IS A DIFFERENT SENTENCE AND NOT A MISSING ONE — quantum.c prints the line at the FIRST SLICE, so
     no line means no slice was ever opened, which is a fact about the run and never an unknown denomination.
     THE INSTANCES MUST AGREE because they are the SAME BINARY: a peer is this process re-executed, so two
     denominations in one drive is a claim about a program this zone is not driving. */
  {
    const announced = instances.filter((i) => i.quantum !== null);
    const measures = [...new Set(announced.map((i) => JSON.stringify(i.quantum)))];
    if (measures.length > 1)
      throw new Error('[trusted] two instances of one binary announced different quantum denominations: ' +
                      `${measures.map((m) => `\`${m}\``).join(' and ')} — they are the same executable, so ` +
                      'one of them is measuring a program this zone did not start');
    if (!announced.length)
      console.error('[trusted] no instance opened a cooperative slice, so none announced a quantum — that is ' +
                    'a statement that the budget was never exercised, NOT a run whose denomination is ' +
                    'unknown, and any reach total below was reached without one.');
    else
      console.error(`[trusted] quantum ${announced[0].quantum.sliceWork} units of engine work, priced on ` +
                    `\`${announced[0].quantum.price}\` across ${announced.length} of ${instances.length} ` +
                    `instance(s). No wall clock ends a slice, so the order is a function of the paths; where ` +
                    'the run was cut is still the CPU budget\'s.');
  }
  /* WHAT EACH INSTANCE WAS DOING WHILE IT RAN, WHICH IS THE ONLY THING A KILLED RUN LEAVES BEHIND.
     `@RESULT` is composed when the frontier DRAINS or STALLS and a real page's frontier does neither inside
     any budget anyone has given one, so for the runs this zone most needs to explain the report below this
     block does not exist. This one always does, because it is a statement about the STREAM.
     THE SAMPLE COUNT IS THE DISCRIMINATOR AND IT SEPARATES THREE STATES, which is the whole of why
     solver/engine.c takes its first sample unconditionally rather than waiting for the first work gate:
       · NONE — the instance never reached a round with a live session, or the binary predates the emitter.
         It is not a claim that nothing happened; it is a claim that nothing was asked.
       · ONE — the frontier has not retired `ENGINE_PROGRESS_WORK` units of work nor minted a candidate since
         the run began. That is a WEDGED run, said POSITIVELY and with the numbers it wedged at, and it is
         the state that used to be indistinguishable from a busy one.
       · MANY — the engine was exploring, and the echoed series above says how: @COLD's `live` and `forks`,
         @SWAP's `installs` and @WFQ's `picksLifetime` moving is a frontier being worked; the same numbers
         frozen across samples is one member holding the thread while the rest of the run goes on around it.
     `@QUANTUM` IS THE WITNESS THAT THE PATH RAN, and it is why NONE is readable at all. quantum.c announces
     at the FIRST SLICE, so an instance that announced a quantum and produced no census is one that opened a
     slice and never reached a census call — a fact about this run — while an instance that announced neither
     never opened a slice, which is a fact about the binary or the seed. An absent measurement and a zero
     measurement are different facts and this is where this zone says which it is holding.
     THE TWO `live` READINGS ARE A GAUGE AT TWO INSTANTS AND ARE NEVER DIFFERENCED INTO A RATE — solver/cold.h
     declares the row as "live members of the frontier", so what they support is "it was N, then it was M",
     which is a comparison of two instants and not a quantity per unit of anything. */
  for (const i of instances) {
    const q = i.quantum === null ? 'and announced no quantum either, so it never opened a cooperative slice'
                                 : 'though it DID announce a quantum, so it opened a slice and ran';
    if (i.census.n === 0)
      /* NAMED RESIDUAL — WHAT IS NOT COVERED: this branch does not separate a host that reached no census
         call from a BINARY BUILT BEFORE `engine_census_emit` existed, and those take opposite work. This zone
         is INTERPRETED FROM THE TREE, so its half of that entry is live the instant it is written, while the
         engine's half is live only after somebody BUILDS — which is why the two readings can both be true of
         one checkout and why no git question can tell them apart: the claim rots against an ARTIFACT, and a
         build leaves no commit.
         WHAT THE NEXT DIFF BUILDS: the child states its own emitter in a field of the `@QUANTUM` line it
         already writes once per instance, and this branch reads it — one line on a record that exists, rather
         than a second announcement.
         HOW ITS ABSENCE WOULD SHOW: a run against a page that is visibly working — its bills going out, its
         `@RESULT` arriving — reporting NO census beside a quantum that says a slice was opened.
         THE ACT THAT RETIRES IT AND WHO MAY PERFORM IT, because an observation with no actor reads as merely
         pending: `node engine/build.mjs native` and an INSTALL of the result, which only the agent that owns
         builds may do. Until then the check is by CONTENT in the artifact and never by its timestamp:
         `grep -c engine_census_emit <binary>`, with an INVENTED name beside it so a zero means absent — AND
         with a symbol that is certainly there (`engine_sched_step`) so a zero means absent rather than
         unasked. THE POSITIVE HALF IS NOT BELT-AND-BRACES AND THE ORDER MATTERS: `grep -c` over a path that
         does not exist writes to stderr and answers 0 for EVERY pattern, including the control, which is
         indistinguishable from a binary that simply lacks the symbol — and a frozen snapshot is deleted the
         moment its lane is done, so a stale path is the ordinary case rather than the unlucky one. Measured
         while this residual was being written: a probe of all three names against a reclaimed snapshot
         answered 0, 0, 0 and was one sentence from being read as "the emitter is absent"; re-aimed at a
         surviving artifact it answered 2, 0, 0 and said what it was supposed to say. */
      console.error(`[trusted] [${i.tag}] wrote NO scheduler census (ended ${i.ended}) ${q}. That is a ` +
                    'statement about what was asked, never a page that was explored and found empty — and ' +
                    'it is TWO states this zone cannot yet separate: a host that reached no census call, ' +
                    'and a binary built before solver/engine.c grew `engine_census_emit`. Ask the ARTIFACT ' +
                    'by content (`grep -c engine_census_emit <binary>`, with an invented name beside it as ' +
                    'the control) rather than this line, which cannot see it.');
    else if (i.census.n === 1)
      console.error(`[trusted] [${i.tag}] wrote exactly ONE scheduler census (ended ${i.ended}), with ` +
                    `${i.census.lastLive} live frontier member(s) in it — the run never advanced another ` +
                    'ENGINE_PROGRESS_WORK units of work nor minted a candidate after its first round, ' +
                    'which is a WEDGED engine rather than a quiet one. The sample above is where it stopped.');
    else
      console.error(`[trusted] [${i.tag}] wrote ${i.census.n} scheduler censuses (ended ${i.ended}); the ` +
                    `frontier held ${i.census.firstLive} live member(s) at the first and ` +
                    `${i.census.lastLive} at the last. Those are two readings of a GAUGE and not a rate; ` +
                    'the echoed @COLD/@SWAP/@WFQ series above is what says whether forks, switches and ' +
                    'picks were moving between them.');
  }
  if (root.result === null) {
    /* AND THIS IS NARROWER THAN IT USED TO BE, WHICH IS THE POINT OF THE CHANGE ABOVE AND IS SAID HERE SO THE
       LINE IS NOT READ AS THE OLD ONE. `@RESULT` used to be composed only where the frontier DRAINED or where
       a stall went unpaid, so this branch was the ORDINARY outcome of every real-site run. The engine now
       writes one on every census sample, so reaching here means the host produced NOT ONE SAMPLE — it never
       got through its first census round with a live session, or it is a binary older than that streaming.
       Those two are the same pair the census report above cannot separate either, and the same artifact
       question settles both: ask the BINARY by content for `qjs_emit_partial`, with an invented name beside
       it as the control and `engine_sched_step` beside that so a zero means absent rather than unasked. */
    console.error(`[trusted] the host produced no @RESULT AT ALL (ended ${root.ended}) — an ABSENT result and ` +
                  'a result that found nothing are different facts and this is the first, so nothing here may ' +
                  'be reported as a page that was analysed and found clean. The engine streams one snapshot ' +
                  'per census sample, so this is a run that reached no sample rather than a run that was ' +
                  'merely killed: ask the binary by content (`grep -c qjs_emit_partial <binary>`, with an ' +
                  'invented name as the control) before reading it as a page that produced nothing.');
    process.exitCode = root.exit || 1;
    return;
  }
  console.log(root.result);
  /* `exitCode` AND NOT `exit()`: the result is a line on a pipe and `process.exit` does not wait for it to
     drain, so the one thing this process exists to produce is the one thing that would be truncated. */
  /* A CHILD KILLED BY A SIGNAL HAS NO EXIT CODE, AND `exitCode = null` IS NODE'S WORD FOR SUCCESS. So a
     session whose engine printed an `@RESULT` and then ABORTED — a DCHECK firing after the result line, which
     is exactly the ordering `@RESULT`-then-teardown makes possible — left this process exiting 0 while the
     assert that fired was on its own stderr. The signal is the fact, so it decides the status. */
  process.exitCode = root.signal ? 1 : root.exit;
}

/* THE ROUTED-POST JOIN: a receiver's finding over `message.data:<id>[.path]` (its whole routed `data`, minted per
   delivery) joined to the sender's `routedPosts` record of that id, which names the sender's own source at each
   path. The sender origin is stamped here, from this zone's record of the instance, because the engine may not
   state its own (SECURITY.md). A receiver path is covered by the sender symbol at its longest prefix: a member
   read below a sender's unknown derives from it. One `@JOIN` line per distinct (receiver, id, path); an id no
   sender indexed (a message holding no unknown is not indexed) is said with `sender: null`, never dropped. A
   child's document is untrusted, so an unreadable one is skipped here, where the flow-base report above has
   already said so. */
function routedPostJoin(instances) {
  const docOf = (i) => {
    if (i.result === null) return null;
    try { const d = JSON.parse(i.result); return d && typeof d === 'object' ? d : null; } catch { return null; }
  };
  const posts = new Map();
  for (const i of instances) {
    const d = docOf(i);
    if (!d || !Array.isArray(d.routedPosts)) continue;
    for (const p of d.routedPosts)
      if (p && typeof p.id === 'string' && Array.isArray(p.symbols))
        posts.set(p.id, { sender: i.tag, senderOrigin: i.origin, post: p });
  }
  const seen = new Set();
  const ref = /message\.data:([0-9a-f]{16})\}?((?:\.[^\s"{}\[\].]+)*)/g;
  for (const i of instances) {
    const d = docOf(i);
    if (!d) continue;
    const text = JSON.stringify([d.fetchCallSites, d.securitySinks]);
    for (const m of text.matchAll(ref)) {
      /* A derivation over a member renders as a call segment after it (`.encodeURIComponent()`, solver/
         concolic.c's "%s.%s()" shape), so the member path is the segments before the first call. */
      const call = m[2].search(/\.[^.]*\(/);
      const path = call < 0 ? m[2] : m[2].slice(0, call);
      const key = `${i.tag} ${m[1]} ${path}`;
      if (seen.has(key)) continue;
      seen.add(key);
      const s = posts.get(m[1]);
      if (!s) {
        console.error(`[trusted] @JOIN ${JSON.stringify({ receiver: i.tag, id: m[1], path, sender: null })}`);
        continue;
      }
      /* Segment by segment: ".qq" is not below ".q". */
      const under = (p, q) => p === q || p.startsWith(q + '.');
      const sym = s.post.symbols.filter((x) => typeof x.path === 'string' && under(path, x.path))
                                .sort((a, b) => b.path.length - a.path.length)[0] ?? null;
      /* With no symbol at or above the path, the value the receiver used holds the sender's unknowns below it. */
      const contains = sym ? [] : s.post.symbols.filter((x) => typeof x.path === 'string' && under(x.path, path))
                                                 .map((x) => ({ path: x.path, source: x.source }));
      console.error(`[trusted] @JOIN ${JSON.stringify({
        receiver: i.tag, id: m[1], path, sender: s.sender, senderOrigin: s.senderOrigin,
        relation: s.post.relation, targetOrigin: s.post.targetOrigin,
        source: sym ? sym.source : null, shape: sym ? sym.shape : null, contains })}`);
    }
  }
}

/* Run as a program, this file is the host; imported, it hands out its zone (testing/http_cache_rows.mjs). */
if (process.argv[1] !== undefined && realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) await main();
