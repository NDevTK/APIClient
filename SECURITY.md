# Security model

> Deprecated in part. The product's host is becoming native (see CLAUDE.md, Architecture and Security).
> Every mechanism below that names the Chrome extension (offscreen document, service worker, MessageSender,
> declarativeNetRequest, webRequest, IndexedDB) describes the deprecated host. Where it disagrees with
> CLAUDE.md's Security section, CLAUDE.md governs. The threat model is rewritten for the native host as
> each extension zone is replaced.


The analyzer runs untrusted web bundles to learn their API surface, so the page, its content scripts and the
JS engine that executes the bundle are all assumed hostile. This file is the threat model: what is trusted,
each trust boundary and the code that enforces it, the residuals that are still open, and the attack scenarios
with their outcome.

Every claim names a mechanism by file and symbol, never by line number. `git grep` the symbol: the answer is
either the mechanism or its absence, and an absence is a finding about this file.

## Trust zones

| Zone | Trust | Why, and what confines it |
|------|-------|---------------------------|
| Web page and its bundle | untrusted | attacker code |
| `intercept.js` (`MAIN` world, `document_start`, all frames) | untrusted | runs inside the page and holds nothing the page lacks |
| `content.js` (isolated world, `document_idle`, all frames, `match_about_blank`, `match_origin_as_fallback`) | untrusted | a compromised renderer controls it; it carries material, never identity |
| `doc-lifetime.js` (isolated world, `document_start`, same frames as `content.js`) | untrusted | opens its document's lifetime port and sends nothing on it; by closing the port early or never opening it, it can move only when its own document's request records are reclaimed |
| Engine frame (`renderer.html`: QuickJS/WASM with Lexbor) | untrusted | executes the bundle; a sandboxed frame at an opaque origin that reaches the trusted zone only through `content.mojom.Renderer` |
| Attacker tab (`attackerPage.open` in `background.js`, a page on the person's attacker site, used by live verify) | untrusted | a third-party document |
| Offscreen document (`ast-worker.html`: `offscreen-brain.js`, `bridge.js`, `lib/*`) | trusted | the only zone that holds state, principals and network policy |
| Service worker (`background.js`) | trusted, stateless | owns the offscreen's lifecycle, forwards `TAB_REMOVED`, the webRequest events of documents' fetch() and XHR traffic and the commits of documents a live-verify attacker tab made, performs privileged `chrome.*` calls for the offscreen only, and relays the webRequest events of the offscreen's own sends (`wire-events.js`) |
| Popup (`popup.html`, `popup.js`, `lib/popup-*.js`) | trusted | an extension page that renders untrusted data |

The offscreen concentrates everything that needs trust: the one `chrome.runtime.onMessage` router of that
document (in `offscreen-brain.js`), the principal mint (`_browserFacts`), the privileged-RPC client (`swRpc`),
the network chokepoint and its operator tier (`lib/safe-fetch.js`), the speak-as identity (`lib/request-identity.js`),
IndexedDB, the engine pool and its level-1 WFQ (`bridge.js`), the renderer registry (`render-process-host.js`)
and the frames it materializes (`renderer-host.js`), the popup command surface (`lib/popup-handlers.js`) and the
live-verify sessions. One trusted zone means one place to get the principal right. The invariants that make it
survivable are each checkable alone: the router branches only on browser-set `sender` fields, every principal
comes from one mint, and the service worker re-checks the caller of its privileged RPC itself.

## The engine frame: sandbox and opaque origin

- `renderer-host.js` materializes each engine instance as `<iframe sandbox="allow-scripts">` without
  `allow-same-origin`, so its origin is unique and opaque, cross-origin to the extension, and eligible for its
  own renderer process. `manifest.json` `sandbox.pages` lists `renderer.html` and nothing else; the effective
  sandboxing flags are the union of the attribute and the manifest's `sandbox` policy.
- A sandboxed extension page has no `chrome.*` API, so the engine frame cannot message the router or the
  service worker.
- The frame has no network. The manifest's `sandbox` CSP grants `connect-src *`; the frame's own meta policy
  (`default-src 'none'; script-src 'unsafe-inline' 'unsafe-eval' blob:` in `renderer.html`) narrows it, and
  policies combine so that every one must allow. The frame cannot load files by URL either: the same meta
  policy names no URL source for scripts or connections, so `renderer-host.js` fetches a fixed list of five
  files off the extension origin (`check.js`, `mojo.js`, `mojom.js`, `lib/qjs/qjs.mjs`, `lib/qjs/qjs.wasm`) and
  hands the bytes over in the invitation. The policy is the whole refusal: with one that names the extension's
  scheme, a sandboxed extension page loads its package's classic scripts, modules and fetches (measured in
  Chrome 155, with and without COEP `require-corp`).
- The frame is not cross-origin isolated (HTML §7.2.2.6 "Script settings for Window objects"), so the engine
  has no `SharedArrayBuffer` and the coarsened clock: measured in Chrome 155, `typeof SharedArrayBuffer` is
  `"undefined"`, a `structuredClone` of a shared `WebAssembly.Memory` throws `DataCloneError`, and the smallest
  `performance.now()` step is 100 µs. `renderer.html` `DCHECK`s `self.crossOriginIsolated !== true`.
- The transport is `content.mojom.Renderer` (`mojom.js`) over a `MessagePort`. `mojo.js` validates every
  incoming record with `CHECK` in dev and release (`Remote.prototype._onmessage`,
  `Receiver.prototype._onmessage`, `checkValues`, `requireWireAgreement`); a malformed record kills the
  connection and is counted, it does not reach an implementation. Before the pipe exists, `renderer-host.js`
  accepts the frame's hello on the window channel only from `e.source === f.contentWindow`.
- `registerRenderer` in `render-process-host.js` refuses a second renderer for an agent cluster that already
  has one with a `CHECK`, because two heaps behind one principal is the state the cluster key exists to forbid.
- The frame asks the zone one thing, `storage.mojom.SpillStore` (`mojom.js`), its disk tier: bytes the engine
  moves out of its memory at its RAM floor and reads back within its own life (`engine/host/solver/spill_js.h`).
  `renderer-host.js` binds each pipe through `mojo.exposeInterfaceWithContext` to the renderer whose connection
  asked, so the store (`lib/spill-store.js`) keys every entry by the principal this zone assigned that renderer
  (the origin half of its agent cluster key) and the routing id the registry minted. The frame names only an
  entry, a counter the zone minted for it, so it cannot name another instance's entries; a read of a name or
  range it was not given is answered null, and the record read back is `CHECK`ed against the principal that
  wrote it. The zone reads none of the bytes. A read suspends the engine's step (a JSPI Suspending import) while
  the zone answers.

## Message authority: the browser-set sender fields

The offscreen router (`chrome.runtime.onMessage` listener in `offscreen-brain.js`):

| Check | What it decides |
|-------|-----------------|
| `sender.id !== chrome.runtime.id` → drop | rejects other extensions only; every content script of ours carries our id, so it is not a trust signal |
| `senderIsServiceWorker` (`sender.url` equals the manifest's worker script URL, and no `tab`, `frameId`, `documentId` or `origin`) | authenticates the service worker's `__evt` hop (`TAB_REMOVED`, `WEB_REQUEST`, `WIRE`), because a worker has no frame and Chrome stamps its message with `id` and `url` alone, while an extension tab's carries `origin`, `tab`, `frameId`, `documentId` and `documentLifecycle` (measured in Chrome 155); any other sender's `__evt` is refused, so no extension page can state a send's 3xx, `Set-Cookie` or error reason |
| `fromExtUrl` (`sender.url` starts with `chrome-extension://<id>/`) | used only to drop, below |
| `CONTENT_TYPES` and not `fromExtUrl` → `handleContentMessage` | the untrusted arm: `CONTENT_SEED`, `CONTENT_FORM_SUBMIT`, `RESPONSE_BODY`, and from the live-verify attacker tab `PROBE_HIT` and `POC_RAN`; dropped on the broader URL predicate, since dropping more can only refuse |
| `fromExtDocument` (`sender.origin === EXTENSION_ORIGIN`) → `handlePopupMessage` | the document→document rule; a sandboxed extension page has the extension URL prefix and the opaque origin `"null"`, so it gets none of the command surface |

`handleContentMessage` drops a message with no `sender.tab` or no `sender.documentId` (a `(tab, frame)` pair is
reused across navigations at another origin, so it is never a fallback key).

The other ends apply the same rules:

- `background.js` serves only `sender.origin === EXT_ORIGIN`, and serves `__rpc` only when
  `sender.url === OFFSCREEN_HREF`, an equality with `chrome.runtime.getURL("ast-worker.html")`. A prefix would
  hand every future page whose name begins with that string the largest privilege the extension has.
- `popup.js` accepts only `sender.origin === EXTENSION_ORIGIN` (`isExtensionPage`), so the reverse direction is
  gated on the same fact.
- `content.js`'s `onMessage` accepts only a sender the browser stamps with this extension's origin and no
  tab. Chrome delivers to a content script only `chrome.tabs.sendMessage` from a privileged extension
  context, and `manifest.json` declares no `externally_connectable`, so no web page and no other extension
  has a door. Every payload-carrying send is routed with `{documentId}` and refused without one (the
  `WS_SEND_MSG`, `PM_SEND_MSG` and `MC_SEND_MSG` cases in `lib/popup-handlers.js`). `RESHIP`, which carries no data, goes to
  every frame of every http(s) tab.

`sender.tab.url` authorizes nothing. It is HTML §8.1.3.1 "Environments"' top-level creation URL, carried as
`topLevelUrl` for HTML §8.1.3.5 "Secure contexts".

### The principal is minted in one place

- `_browserFacts(sender)` in `offscreen-brain.js` takes a `MessageSender` and nothing else and is the only
  producer of `{documentId, origin, url, topLevelUrl, tabId, frameId}`. The record is frozen and branded
  `stated: "MessageSender"`; every consumer reads it through `_statedFacts`, a `CHECK`. The brand catches the
  accident of a record assembled elsewhere inside the trusted zone; it is not an anti-forgery device.
- `_senderOrigin` is the origin half: a tuple origin as-is, an opaque one as a per-`documentId` `null:<uuid>`
  token (so two opaque documents never compare same-origin), and a sender with no `documentId` as a fresh
  unstorable token. `_docOrigins` keeps the mapping after the document's buffer is gone.
- There are two principals and they are never one field. `url` is the document's own `sender.url`: the
  engine's `window.location`, travelling as `sourceUrl`; its response's IP address space is the
  private-network principal, carried on the zone's record of the document and read by `safeFetch` off
  `opts.doc`. `origin` is `MessageSender.origin`: the credentialed-read principal; it reaches `safeFetch` as
  `opts.pageOrigin`. Neither is parsed out of an address, so a sub-frame analyses as
  itself, and a page that sandboxes its own iframe cannot have that frame read as its embedder.
- A message from an untrusted zone carries material (response bytes, the address the page is posting to) and
  never identity. The one address-shaped field on the wire is `CONTENT_SEED.seedUrl` (`_sendPageSeed` in
  `content.js`: `PerformanceNavigationTiming`'s `name`, else `location.href`). The router admits it only where
  its origin equals the origin of `_browserFacts.url`, which is sound because HTML §7.2.5 "The History
  interface" lets `pushState` move the path and never the origin. A mismatch is dropped, not asserted. The seed
  decides which address is loaded, never whose principal loads it.

## Network: the chokepoint

Analyzer HTTP goes through `safeFetch` in `lib/safe-fetch.js`, which both hosts load verbatim (the offscreen
through `ast-worker.html`, the native host through `engine/trusted.mjs`). Its extension callers are
`navigationLoad` and `frontierRederive` (document loads), `fetched` (the page's parked `fetch()`, script and
module loads) and `fetchedXhr` (the page's `XMLHttpRequest`) in `bridge.js`, and `_chokepointGetFn` (the
automatic discovery sweep) in `lib/discovery-probe.js`. The engine itself opens no socket: its requests park,
and the bridge relays each to `safeFetch`.

A parked request is handed to the zone at its park, irrevocably: Fetch §4.1 "Main fetch" runs in parallel from
the call, so the page aborting it, its flow being sold or retired, or a navigation aborting its document never
takes it back. The engine keeps it outstanding until the zone answers or refuses it, the zone judges it by every
gate below exactly as if a flow still waited, and an answer that arrives after every asking flow let go reaches
none of them (`pending_index_unref` in `solver/pending_index.c`). A send rendezvous (an XMLHttpRequest's send
or a document load, by id) is handed over the same way: it stays in the request join until the zone answers or
refuses it (`host_send_hand` in `solver/engine.c`). The engine has no notice that takes a request back.

A document load of a `data:` URL is not a request. Its bytes are in the URL and it reaches no other party, so
`navigationLoad` and trusted.mjs's `navigate` answer it with `safeFetchSchemeData` (Fetch §4.3 "Scheme fetch"'s
"data" arm, through the realm's own fetch) and ask no egress question. Its document's origin is opaque, so
`principalOf` gives it its own `null:` principal and cluster and it carries no session.

Which extension context can open a connection at all is enforced by CSP in all but two:
- `popup.html` and `dev.html` add `connect-src 'none'` to the manifest's extension-page policy, so the browser
  refuses a `fetch`, XHR, WebSocket, EventSource or beacon from either. The popup reaches the network only by
  messaging the offscreen.
- `renderer.html`'s own policy is `default-src 'none'`, which refuses every connection from the engine frame.
- The offscreen document (`ast-worker.html`: `connect-src 'self' https: http: data:`) can reach any http(s)
  host, so its CSP does not keep it on `safeFetch`. The realm does instead: `lib/safe-fetch.js` takes the
  platform's `fetch` at load and replaces `fetch`, `XMLHttpRequest`, `WebSocket`, `EventSource`,
  `WebTransport` and `navigator.sendBeacon` with non-writable, non-configurable functions that `CHECK`-fail.
  The one exception is a `fetch` of this extension's own package, which `renderer-host.js` reads to build
  each renderer. That holds against the scripts loaded after it. The ones `ast-worker.html` loads before it
  hold no network constructor in code, which is a reading of their source, not an enforcement. The platform
  `fetch` it took is the zone's one network: it hands it to `wireSend` (`lib/wire.js`) for each send it
  decided, and no other script of the document holds it.
- The service worker's CSP (the manifest's `connect-src 'self' https: http: data:`) would let it reach any
  http(s) host, and it holds no network: `worker-seal.js`, imported right after `check.js` and before every
  other script of the worker, replaces `fetch`, `WebSocket`, `EventSource` and `WebTransport` (the network
  constructors a Chrome 155 service worker has; it has no `XMLHttpRequest` or `navigator.sendBeacon`) with
  non-writable, non-configurable functions that `CHECK`-fail. The `chrome.*` calls the worker makes use none of
  them (measured: declarativeNetRequest, cookies, tabs, scripting, webNavigation, offscreen and
  `runtime.getContexts` work under the seal). The seal names constructors, and a request no sealed name makes
  still leaves (measured: CacheStorage's `add` sent one from a sealed worker), so `wire-events.js` also `CHECK`s
  that no request initiated by the extension in no tab lacks a document; that residual is stated in
  `worker-seal.js`. The offscreen document's seal names the same list, so it would have the same residual (inferred, not measured there).
- The wire leaves from the offscreen document because that is where the zone decides, holds and reads each send,
  so a send's body streams to its reader as it arrives and no message boundary or worker lifetime sits under
  it. The offscreen document has no `chrome.webRequest` (it holds `chrome.runtime` alone), so the worker
  observes its requests: the extension's pages are not cross-origin isolated (below, "Popup rendering and
  extension CSP"), and webRequest then reports the offscreen document's requests to the worker's listeners, in
  no tab and with the offscreen's `documentId` (measured in Chrome 155). Under COEP `require-corp` with COOP
  `same-origin` it reported none of them (measured in Chrome 148 and 155), because Chromium's
  `WebRequestEventRouter::ListenerMatchesRequest` drops a request from an extension process for every
  listener in another renderer process and isolation puts the extension's pages in a process apart from the
  worker; isolation would therefore blind the wire. The worker relays each event of the offscreen document's
  requests to it as `__evt WIRE`, through one chain in the browser's order, and drops the events of an
  offscreen document that has ended.
- The zone follows every redirect itself (Fetch §4.5 "HTTP-redirect fetch"), so each hop is judged by every
  gate before it is sent and goes out as its own request, with its own nonce. Each send's fetch is asked for
  `redirect: "manual"`, which never sends the hop and answers an opaque-redirect without `Location`;
  `wireSend` answers the zone the 3xx `webRequest.onBeforeRedirect` reported of it (measured in Chrome 155: an
  offscreen fetch's 302 reported with its `Location` and `Set-Cookie`, and no hop sent). A webRequest event is
  linked to its send in two steps. Which context: every other extension context is sealed or has
  `connect-src 'none'`, so a request initiated by the extension origin in no tab is the offscreen document's
  (a page's service worker is also in no tab, and its initiator is the page's origin). Which request: the
  send's URL carries the fragment `#t=<nonce>` (or `#t=<token>.<k>.<nonce>`, below), a fresh 128-bit nonce;
  webRequest reports URLs with their fragment and a server never receives one (measured in Chrome 155: the
  server's request line held no fragment and no header held the token). `wireEvent` CHECKs that each relayed
  event's nonce is a live send, and binds the browser's `requestId`, which holds across the request's life, to
  the send by the nonce, once: a second request carrying it would be a hop the platform followed, which is a
  CHECK. A send stays live until webRequest reports its lifecycle's end, and a rejected send's `netError` is
  that end's reason; every http(s) request of the document reaches webRequest, a refused one included
  (measured: `net::ERR_UNSAFE_PORT`, and an abort's `net::ERR_ABORTED`). The zone keeps its own URLs,
  fragments included. Each send uses cache mode `no-store`: the extension's one HTTP cache is keyed without
  the fragment, so it would answer one document's send with another's reply, and a `stale-while-revalidate`
  revalidation is a request of its own after the send ended. A process host (`engine/trusted.mjs`) reads the
  3xx off its own fetch.
- A send lives as long as the offscreen document, which Chrome keeps for its `WORKERS` reason with no idle end
  (measured in Chrome 155: a reply withheld 45 s with no message in between completed). The document is the
  zone, so a send cannot outlive the state that asked for it: closing it aborted its open send
  (`net::ERR_ABORTED`, and the server saw the connection close).

| Gate | Enforcing symbol | Refusal reason |
|------|------------------|----------------|
| closed option set: an option `safeFetch` does not read (`as`, …) is refused, not dropped | `_refuseUnreadOptions` (DCHECK) | throws in dev; in release the option is dropped |
| facts every caller must state | `_destinationOf`, `_provenanceOf`, `_docOf`, `_pinnedOf`, `_actorOf`, `_credentialedOf`, `_addressOf`, `_methodOf`, `_bodyOf`, `_bodyClassOf`, and each header list entry's class (`_headerListIs`) (CHECK) | throws in dev and release |
| a URL the URL Standard §6.1 "URL class" constructor refuses is no request, as in a browser | `safeFetch`, `safeFetchOperator` | `bad-url`, graded `network` |
| the method is the caller's statement and a gating signal: a non-GET leaves only where a default arm admits it, and credentialed only there | `_methodOf`, the `method` row (default-only), the send's CHECK that a credentialed unsafe method (RFC 9110 §9.2.1) was admitted by a default arm; an XMLHttpRequest's method, body and body class reach `safeFetch` as a fetch()'s do | `blocked-signal:method=<VERB>` |
| http(s) only | `safeFetch` | `blocked-scheme:<scheme>` |
| no userinfo in the URL | `safeFetch` | `blocked-url-credentials` |
| Fetch §4.5 "HTTP-redirect fetch"'s network errors: a `Location` that does not parse, a non-HTTP(S) location, a 21st redirect, credentials in a location a `cors` request may not follow | `_followRedirect` | `redirect-location-failure`, `blocked-scheme:<scheme>`, `redirect-count:20`, `blocked-url-credentials`, graded `network` |
| origin-relative SSRF on the requested URL and on each redirect hop before it is sent: a target whose Local Network Access §2.1 "IP Address Space" is less public than the page's | `_ipAddressSpace`, `_lessPublicThan` against the asking document's record's space (`docRecordAddressSpace`) | `blocked-local-network:<target>-from-<page>`, `blocked-local-network-redirect:<target>-from-<page>` |
| per-origin egress policy, before the request and before each redirect hop is sent | `_firingRefusal` | `blocked-signal:<signal>=<value>`, `blocked-signal-redirect:` |
| destructive-path deny list where the session pays and the request is not `observed`, before the request and before each redirect hop is sent | `_destructiveToken` | `blocked-destructive:<token>`, `blocked-destructive-redirect:` |
| own SOP/CORS on a credentialed reply, over the landed origin | `_resourceSameOrigin`, then exact-origin `Access-Control-Allow-Origin` and `Access-Control-Allow-Credentials: true` | `blocked-cors-credentialed:<landed origin>` |
| a page's `same-origin`-mode request to another origin, before the request and before each redirect hop | `safeFetch` | `blocked-mode-same-origin:<origin>` |
| a page's `cors`-tainted request passes Fetch §4.10 "CORS check" on every response, each redirect's 3xx included (Fetch §4.4 "HTTP fetch"), before its body is read, credentialed or not, and its final reply is CORS-filtered | `_corsCheck`, `_corsFilteredHeaders` | `blocked-cors:<failed step>:<origin of that response>` |
| a page's cross-origin `cors` request whose use-CORS-preflight flag is set, or whose header list has a CORS-unsafe name, is preceded, at the request and at each hop, by Fetch §4.8 "CORS-preflight fetch" (uncredentialed `OPTIONS` with the request's URL list, no redirect, no preflight cache) and is not sent unless the preflight passes; the preflight is CORS-checked against the serialized request origin, which is the page origin, or `null` once a redirect tainted the URL list | `_corsPreflight`, `_corsUnsafeRequestHeaderNames` | `blocked-cors-preflight:<failed step>:<origin>` |
| a page's `no-cors`-mode reply from another origin is opaque; a `fetch()` (destination "") gets no bytes at all | `safeFetch`, the record's `type: "opaque"` | (resolves, as in a browser) |
| CORB for a script-like destination (Fetch §2.2.5 "Requests"), whatever the status | `_isScriptLike`, `_corbDeniesScript` | `blocked-corb:<rule>:<type>` |
| a script-like body is never streamed, so CORB always reads the whole body | `_bodyGated` | `blocked-stream-body-gated:` |
| a request or provisioning notice is judged by a document of the instance that sent it (the zones, before `safeFetch`) | `docRecordOfAsker`, `docRecordAskerRefusal` | `blocked-asker:<role>-<reason>`, `blocked-asker:child-not-minted`, `blocked-asker:document-not-minted` |
| a WebSocket handshake (mode `websocket`) every gate admitted is not sent, since the zone holds no connection a frame could be written to | `_safeFetchJudged` | `blocked-transport:websocket` |
| a request the engine awaits from a send its parked instance took (`GetPendingAwaits`), and its preflight, are answered from that send's record and never sent | `_wireSend`'s `recordOnly`, `engineIssueAwaits` | `awaited-unkept` |

Each refusal is graded by `_refused`: `network` where a real browser would also fail the request, so the reply
is that failure; `decline` where only this tool declines, so the request parks unanswered — unless the same
document's unforced run already sent the identical request under a default arm, in which case the refused
request is answered from that send's record and nothing leaves (`lib/send-coalesce.js`; identical is the wire
identity: method, URL, header list, the speak-as set with its Cookie, body, credentials mode and cache
partition, so composing the key reads the identity's cookies only where the unforced run sent that method to
that URL). A document whose instance parks keeps that record, its sends still arriving, under the frontier key
of the residue the park wrote, which names the principal, cookie partition and session state; only the
instance that resumes that residue adopts it (`sendCoalesceResidueAdopt` `CHECK`s the principal), since it runs
the same document's exploration on. Its replay's byte-identical requests are answered from the record, and a
request the engine awaits from a send in flight at the park is answered from that send's record or declined
`awaited-unkept`, never sent again. The record ends when the residue is replaced or deleted, or with the
offscreen document. The engine declines
on the same grade a request whose address or method holds a value it has no bytes for (`pending_park_request`), and a
record that states the address class `unknown` to the zone is refused there too. A request whose body or a
header value has no bytes is listed with that part's class `unknown` and refused by the zone
(`blocked-signal:bytes=unknown`). A
declined request's outcome is unobserved, so the engine runs both outcomes (`flow_decline_fork`): one arm stays
parked on the request, a search that fires when the origin is widened or the address is grounded; the other
takes Fetch §5.6's network error and runs the page's failure path with its path marked forced, so nothing it
builds is graded `observed` or `derived`, and a page error raised only on forced paths is the engine's
exploration rather than the page's own. A refusal names the pending line the zone judged and reaches only the
parks that line absorbs (`engine_decline`): a park of the page's own run that joined while a forced line's
refusal was owed stays parked, is listed on a line of its own, and is judged as itself.

Every request the chokepoint judges leaves an entry in its reply record's `egress` list: the address, the signal
vector, the class of each part the `bytes` row folds (`parts`), the default arm or grant that admitted it, how it was answered (sent, answered locally, or not sent) and
the refusal where there is one. The extension's zone takes a settled request's list into the log of the instance
that asked (`egressTake` in `bridge.js`, a CHECK: a record with no list is refused, never read as an empty one),
the instance's analysis states the log as `egressSends` (each entry carrying `parts` exactly where it carries
its vector), and its run row carries a census of it (`egressHow`).
A load no instance asked (the seed load, a declared route, a cold re-derivation) is validated where it settles
and stands on no instance's list.

What the page may read of a reply is decided here from the request's Fetch §2.2.5 mode, which the engine states
for every request (the pending line's `MODE` field, the XHR record's `mode`) and `_modeOf` CHECKs. A host-permission
fetch skips the browser's own CORS, so `safeFetch` runs Fetch §4.1 "Main fetch"' response tainting itself:

- The request's origin is the page's, from the host's own record: `eng.origin` in `bridge.js` (the agent-cluster
  origin this zone assigned the instance, from `_browserFacts.origin` or from the URL this zone loaded for a
  child) and `e.origin` in `engine/trusted.mjs`. The engine states no origin; nothing on the pending line could
  name one.
- Fetch §4.1 "Main fetch" decides the tainting at the request and at each hop: `basic` while every URL so far
  is the page's origin, then `cors` or `opaque` for good. A `cors` request's every response, each 3xx included,
  passes §4.10 "CORS check" (`*` passes unless the credentials mode is `include`; the origin is serialized as
  `null` once the URL list's redirect-taint, Fetch §2.2.5, is not `same-origin`), and its final reply becomes a CORS filtered response,
  whose headers `_corsFilteredHeaders` narrows to the safelist and `Access-Control-Expose-Headers` before the
  engine sees them. A cross-origin `no-cors` reply is opaque: for a `fetch()` the body is not read and the engine
  builds Fetch §2.2.6's opaque filtered response (`response_new_opaque`, `fetch_reply_type`); for an element (a
  classic script, an image, a stylesheet) the bytes are delivered for that element to consume.
- The mode is part of the request's identity: the engine keys its pending register on (method, mode, referrer
  policy, referrer, header list digest, body digest, occurrence, url) (`PendRequestKey` in
  `solver/pending_index.h`, `engine_provide`), so a `<script src=u>` and a `fetch(u)` are two requests with two
  answers, and so are two outstanding `fetch(u)` calls of one path, which the occurrence tells apart. The pending channel carries `same-origin`, `cors`, `no-cors` and `websocket` (`pendingRequest` in
  `bridge.js` CHECKs it), because its reply returns to the asking page. A `websocket` line is a WebSocket's
  opening handshake (WebSockets §2.2 Opening handshake), judged by the signal table like every request and
  never sent: one every gate admits is declined `blocked-transport:websocket`, since the zone opens no
  connection.
- A fetch()'s header list (each entry `[name, value, class]`), body bytes and body class, and an
  XMLHttpRequest record's header list, body (base64) and body class in the same form, are the untrusted engine's statement (`qjs_request`, the
  Renderer interface's `GetRequest`; on the native host the last field of the bill's `fetch` record). Each host
  reads it as input (`pendingRequestContent` and `xhrRecordRefusal` in `bridge.js`, `fetchContent` and `workXhr`
  in `engine/trusted.mjs`, sharing `requestBodyOf`): a record
  whose shape contradicts its line's digest words, whose header list is not such entries
  (`safeFetchHeaderListIs`), or whose body class is none the zone declares, is refused.
  The digest words are the engine's own key; the zone computes its own wire identity for a send and trusts
  neither word as a digest. What the statement can cause is bounded as any engine statement is: the request is
  judged by the signal table with the document record's floors, and leaves uncredentialed.
- Page-script reads of a no-cors element's bytes are refused inside the engine where the platform defines a
  read: a canvas tainted by a cross-origin image (`html_canvas_element.c`, origin-clean) and a cross-origin
  stylesheet's rules (`css_style_sheet.c`, origin-clean).

- Cookies are omitted unless the caller states `credentialed: true` and a Fetch §2.2.5 credentials mode;
  `_credentialedOf` composes the two and can only narrow. The willing callers are the document loads, and
  `navigationCarriesSession` in `bridge.js` makes them willing only where the address is same-origin with the
  browser-stated principal; an opaque principal loads uncredentialed. `fetched`, `fetchedXhr` and the discovery
  sweep state `credentialed: false`. The document load carries the session because a session-less tab models
  nothing: it is neither the person's browser nor a clean client, and its findings would not reproduce for the
  person. A seeded document whose response lands at another origin is not seated
  (`cross-origin-redirect:` in `bridge.js`), which covers the uncredentialed case the credentialed SOP cannot.
- A document load the engine asks (`document.fetch`, `core/frame/navigable.c`) states HTML §7.4.5 step 6's
  method, content-type and body beside its address: `GET` with none, or a form's POST resource (HTML §4.10.22.3
  "Form submission algorithm"'s Submit as entity body) as `POST`, its request content-type and its body in
  base64. A top-level navigation to another origin, which the destination's instance loads from the
  `navigable.navigate` record, and a noopener traversable's create (`navigable.create`, a form posted into it)
  state the same three fields there, and a reload of a document a POST produced re-sends that POST (the entry
  keeps the resource). The zones read them as input
  (`documentPostOf` in `bridge.js`, `documentRequestOf` in `engine/trusted.mjs`): a GET stating a content-type
  or body, or a POST missing either, is refused. A POST
  navigation is judged by the signal table as a `fetch()` POST is, with its Content-Type a header list entry
  and its body class `concrete`. It carries the session where a GET load of the same address would
  (`navigationCredentialed`): Fetch §4.6 "HTTP-network-or-cache fetch" decides credentials by the credentials
  mode and response tainting, not the method, and the method only narrows which cookies are sent (RFC 6265bis
  §5.8.3 "Retrieval Algorithm": a cross-site request carries a Lax or Default cookie only on a top-level
  navigation with a safe method). A forced or tool-composed POST is never sent, since the `method` row's
  non-GET values are default-only, so the session is spent on an unsafe method only for the page's own act on
  its unforced run. That act is the page's second visit when `content.js` seeded it: the person's browser
  already sent the POST once, and the zone sends it again with the same cookies. The engine keys the reply
  by method and body as well as address (`host_reply_record`), so a re-fire answers a POST from its own record.
- Every top-level document the person visits (and every opaque-origin sub-frame, which roots an instance of
  its own) is loaded from its `content.js` seed, so the extension repeats each same-origin page load with the
  person's cookies. That is a second GET of a page the person already loaded (a single-use URL
  cannot be loaded twice); the deny list does not apply to it because its provenance is `observed`.
- `credentialed` here means cookies and nothing wider. It does not strip an `Authorization` header (on the
  fetch() and XHR paths `opts.headers` is the bundle's own list), authority carried in the URL, or the lineage of an address
  computed from a credentialed reply. Those are separate egress signals.
- A credentialed request states only Fetch §2.2.2 "Headers"' CORS-safelisted request-headers (`_credentialedOf`,
  a `CHECK`), because a header such as `X-Http-Method-Override` is a route to another verb, while a safelisted
  header is one any document attaches to a request without the server's consent. A POST navigation's
  Content-Type is safelisted for each of the three form encodings.
- The principal is per call, never a global, because the zone interleaves many renderers. It is the asking
  document's record's IP address space, Local Network Access §3.5 "Integration with HTML"'s policy container
  field, set once when the zone provisions the document (`safeFetchDocumentAddressSpace`): a document created
  from an http(s) response has its response's (`_ipAddressSpace` on the response URL's host); a local-scheme
  document (`about:blank`, `data:`, `blob:`) has a clone of its initiator's (HTML §7.1.7 "Policy containers";
  for a nested navigable, its creator); any other document, and a local-scheme one no zone record initiated,
  has a new container's, initially public.
  `docRecord` CHECKs the word, and the meet of several askers' records takes the least public.
- A cross-origin script acts with the origin of the page it is loaded into, never its own host, which is what
  the per-call principal encodes.

## Operator sends

A request a person composes in the popup (the Send panel, and the Discovery panel's probe, service-info and
fetch-discovery buttons) is decided in the offscreen document by `safeFetchOperator` in `lib/safe-fetch.js`
and leaves through the offscreen document's wire, as every send does. It speaks as the frame the request was observed in. The identity is that frame's, from
browser-stamped facts only (`frameIdentity`, `lib/request-identity.js`), and the request carries its headers
through a speak-as rule (below, "Sends that speak as a document"). There is no relay through the page's
renderer, so a compromised renderer can neither read nor forge an operator's reply.

- The tier CHECKs that the sender is an extension document, by its browser-set `MessageSender.origin`
  (`senderIsExtensionDocument`, the router's own gate for the popup command surface). Every extension page
  shares that origin and that trust; `sender.url` is not consulted, as it authorizes only the service
  worker's frameless hop. `lib/popup-handlers.js` hands the sender down to every send. A compromised
  extension page could therefore send as any observed frame, and the extension pages' Trusted Types policy
  and CSP are what bound that.
- The Send panel's identity preview (`SEND_IDENTITY_PREVIEW`, `operatorIdentityPreview` in `lib/send.js`)
  `CHECK`s the same sender predicate. It answers the popup the frame's Origin, Referer, partition key and
  the names of the cookies a send would carry, with the rule that excluded each other name, and never a
  cookie value. `SEND_JAR_DOMAIN` (`operatorJarDomain`) `CHECK`s it too and lists every open http(s) frame
  with its browser-stamped partition key. A send may speak with another open frame's jar, named by that
  frame's `documentId` and resolved through `chrome.cookies.getPartitionKey`, never by a typed key.
- Every caller also states whose act it is, and `pageContextRequireUserInitiated` `CHECK`s
  `PAGE_CONTEXT_USER_INITIATED`. The automatic discovery sweep (`handleResponseBody`) states
  `PAGE_CONTEXT_TOOL_INITIATED`, and `fetchDiscoveryForService` routes it to `safeFetch`.
- The request is the observed one. `intercept.js` records each fetch, XHR and EventSource request's
  `credentials`, `mode`, `referrer` and `referrerPolicy`, and an absent member is null rather than a default.
  The Send panel shows what it will send and lets the person choose the credentials mode. A request no
  observation describes states none, which is what the page's own `fetch(url)` sends.
- What a browser refuses still applies: a non-http(s) scheme, credentials in the URL, a same-origin-mode
  request to another origin, and Fetch §4.8's preflight. A forbidden request-header name (Fetch §2.2.2
  "Headers": `Cookie`, `Origin`, `Referer`, `Host`, any `Sec-` or `Proxy-` name, and the rest of the list)
  is refused with an error the Send panel shows, because the browser owns those headers.
- The destructive-path deny list does not apply. It is a floor under requests this tool composes on its
  own, where a wrong deny costs one unfired request. Applied here, it would veto the person's explicit act
  on a substring match.
- The reply is the trusted zone's own fetch, returned whole whether or not the frame's own script could
  have read it under CORS.
- A stated `Origin` or `Referer`, for testing a server's CORS or CSRF checks: the Send panel's Origin and
  Referer fields, visible beside the credentials mode and named in the panel's note. Empty sends the frame's
  own. `safeFetchOperator` refuses a value that is not a serialized http(s) origin (or `null`), or a
  canonical fragment-less http(s) URL, and puts the stated value on the request's rule and its preflight's.
  The preflight is CORS-checked against the stated Origin. Cookies and `Sec-Fetch-*` stay the frame's. An
  export carries the stated headers too.
  - Only the operator tier passes `stated` to the speak-as rule. `safeFetch` passes null, and its closed
    option set refuses a `stated` option, so neither an engine send nor the tool's own sends can reach it.
  - The service worker's CHECK admits an `Origin` or `Referer` outside the identity only when it equals
    `stated`, and its message names that field.

Measured with `testing/page_identity_probe.cjs`. The oracle is the page's own fetch from
`http://localhost:18431` (`Referrer-Policy: unsafe-url`, a `connect-src` naming one cross-site origin, a
service worker). The Send panel's request carries the same set of header names and values as the page's
request, for same-origin and cross-site targets and both credentials modes: Origin, Cookie (partitioned
cookie included), `Sec-Fetch-*`, and the CORS preflight. Each difference is a named residual of "Sends that
speak as a document":
- Referer. The frame's own referrer policy is not observable from this zone, so a request that states none
  uses the default, strict-origin-when-cross-origin.
- Header-name case and order.
- The page's service worker does not see the send.
- The page's `connect-src` does not bind it.

Rejected alternatives, measured:
- The isolated world's fetch matches the page byte for byte, but its reply is a renderer's claim, and the
  engine needs a sender when no frame is open.
- A main-world fetch is visible to the page's service worker, which can forge the reply.

## Sends that speak as a document

The trusted zone can make its own fetch carry the request headers a document of a given identity would
send. An identity is a document: its origin and URL, and its cookie partition key. A frame's identity
comes from browser-stamped facts (`webNavigation`'s record and `cookies.getPartitionKey`, by
`documentId`). An engine instance's identity is the cluster origin the zone assigned and the URL it loaded.
Three callers speak as a document:
- every page request `bridge.js` or `engine/trusted.mjs` hands `safeFetch` (`pageRequestIdentity`). These
  are uncredentialed under the egress default, so they carry the identity's Origin, Referer and
  `Sec-Fetch-*` and no cookies;
- every credentialed document load `bridge.js` makes (`navigationIdentity`), as the request's client: a live
  top-level seed as its own frame, a child navigable's load as the document that holds it, and a document only
  the zone holds as its `engineIdentity`. A live sub-frame at a tuple origin is not loaded from its seed: it is
  its embedder's child navigable, which the embedder's instance loads with the frame's own request (a form's
  POST into a named frame stays one POST), and its arrival joins that instance. The document that reads the reply stays the load's principal;
  `safeFetch` lets the two differ only for a navigation;
- every operator send (above).
Neither a message nor the engine can state an identity. `safeFetch` `CHECK`s that a credentialed request
has one, and the zone's own fetch always omits credentials: the extension's jar, whose partition is the
extension's, is never sent and receives nothing. A send that carries the identity's cookies, and is the
page's act or the person's, stores its reply's `Set-Cookie`, a 3xx's included, in the identity's jar before
anything reads the reply. Whose act a request is, is the egress rule's own answer: one a default arm admits (the
page loading itself, as a browser would) is the page's, an operator send is the person's, and a request that
fires only because an origin was widened (a forked value, a probe, a tool-composed request) is this tool's,
whose reply's cookies never reach the person's jar, since a forced reply is never merged into observed state.
Whoever's act it is, the fields ride the reply as [URL, field] pairs, and each pair belongs to the engine jar
of the agent its URL's origin keys in the document's group (`bridge.js`'s `zoneRouteSetCookies`), whichever
instance asked: an instance is handed only its own origin's pairs. A navigation's own-origin pairs are received
into the asking flow's jar (core/frame/navigable.c), a write in its COW delta that no sibling flow sees; a pair
of another origin, a redirect hop's or a document created in a peer, goes to that origin's instance on its
host's time (`ReceiveCookies`), or is held until that instance is rooted and handed over after `Init` and
before `Begin`, which is also how a root document gets its own response's fields. A resumed residue's
`environment`, stored beside it, crosses first (`AdoptEnvironment`): a field with an expiry reads the clock
the residue ran under. Held pairs are dropped when
their group's last document is destroyed (its tab closed and no instance of it left), and a load landing after
that holds nothing. `engine/cookieroute.mjs` drives this routing over the shipped functions. The storing
is `lib/cookie-store.js`'s: RFC 6265bis (draft 22) §5.6 parses each field and §5.7 "Storage Model" decides, on
the request URL's host and the identity's site for cookies, whether the cookie is kept; CHIPS §2.3 makes a
`Partitioned` one the request's partition's. A cookie the model ignores is never written: a `Domain` that
the request host does not domain-match or that has no registrable domain of its own in the browser's
list (a public suffix) and is not the request host, `Secure` from a URL that is not
potentially trustworthy, a non-secure cookie that would overlay a secure one, a SameSite cookie from a
cross-site request that is not a top-level navigation, `SameSite=None` or `Partitioned` without `Secure`,
a prefix whose conditions fail, and an unpartitioned cookie this extension's third-party-cookie setting
blocks.
The browser's own refusal of a write is an ignore too. A top-level
navigation keeps a cookie of any SameSite value (§5.7 step 18.3; Chrome 148 stores Lax and Strict cookies
from a browser-initiated navigation, measured), where Fetch §3.1.3's same-site mode would answer
"lax-or-less" for it.
- `lib/request-identity.js` and `lib/speak-as.js` compute the headers:
  - `Origin` by Fetch §3.2 "append a request `Origin` header";
  - `Referer` by Fetch §5.4's referrer rule, so a referrer not same-origin with the identity is "client",
    and then Referrer Policy §8.3;
  - the cookies the identity would send, by RFC 6265bis §5.2 and §5.8.3;
  - `Sec-Fetch-Site`/`-Mode`/`-Dest` by Fetch Metadata §2;
  - `Sec-Fetch-Storage-Access` by Storage Access Headers §4.1.
  A preflighted send's OPTIONS request gets Fetch §4.8's own set.
- `speak-as-rule.js`, in the service worker, sets them through `declarativeNetRequest` session rules, each
  scoped to one document's sends. A document (`docKey` on the identity: `frame:<documentId>`,
  `engine:<docId>`, `held:` for one only this zone holds (a parked frontier entry re-deriving its own
  document, a declared route's declaring document), and `<frame>+<jar>` for a frame speaking with
  another frame's cookie partition) gets a fresh 128-bit token at its first send that speaks as it. A rule
  carries one send's computed headers and matches this extension's initiator, `tabIds: [TAB_ID_NONE]`, the
  method, and a URL that begins with the send's fragment-less URL and `#t=<token>.<k>.`, where `k` numbers
  the document's distinct (method, URL, header set) keys; a left-anchored `urlFilter`, or an escaped,
  anchored `regexFilter` when the URL holds `*`, `^` or `|`. Only the offscreen document's fetch of that document's send
  carries the token, so a rule changes no other request: not a tab's, not a page service worker's, not
  another document's send to the same URL, not a send with no identity. Measured in Chrome 155 on the
  extension: concurrent sends to one URL as document A, as document B and as no document each arrived with
  their own headers; a request carrying A's scope arrived unmodified as a POST, from a tab, and with
  another token or no fragment; the worker's own GET forging A's scope was modified, and the header CHECK
  below fired on it. Measured again in Chrome 155 with the send made by an offscreen document: a rule installed
  as `speak-as-rule.js` installs one set Cookie, Origin, Referer and `Sec-Fetch-Site` on that document's GET
  carrying the scope, exactly as on the worker's, and left unmodified its GET with another token or no
  fragment, its POST carrying the scope, and a tab's GET carrying it.
- Only the offscreen document reaches the install arm (`__rpc`, `sender.url === OFFSCREEN_HREF`), and it
  sends the computed headers with the identity's origin. The service worker CHECKs that `Origin` equals that
  origin (or is `null`), and that `Referer` is absent or same-origin with it. A send can therefore speak
  only as an origin a document has. It cannot name an arbitrary site, which a bare rule can: measured, a
  rule set `Origin: https://bank.example`. The one exception is an operator send's stated `Origin` or
  `Referer` (above), which the install names as `stated`.
- A later send of the same document with the same method, URL and header set reuses the rule; another header
  set is another `k`, so concurrent sends of one document never wait for each other, and nothing serializes
  across documents. The sends that start while an update is in flight share the next `updateSessionRules`
  call, and the zone CHECKs that the family then installed is exactly its own record. A document's rules
  are removed when it ends (an engine document's navigation away or its instance's teardown, a browser
  document's destruction, and for a document only this zone holds, the one load it speaks for settling),
  each once no send runs under it. Every `updateSessionRules` call flushes the
  browser's whole back/forward cache (`CacheFlushed`, measured in Chrome 155), which is why a rule outlives
  its send.
- The worker checks every no-tab request a rule could match (`onSendHeaders`, which reports after
  declarativeNetRequest; `onBeforeSendHeaders` reports before): its final value of every header a rule may
  name equals its own value changed by the one rule that matched it, or by none, and it relays the matched
  rule's id with the event, so `wireEvent` CHECKs that the rule is its own send's, or that none matched a send
  speaking as no document. Both are CHECKs, the runtime form of the rule that a rule changes only the sends it
  was installed for.
- The offscreen document removes every rule of the family before its first send, because session rules
  outlive it.
- `engine/trusted.mjs` has no service worker and no `declarativeNetRequest`. It sets a send's headers on that
  send (`init.speakAs`), checked by the same `speakAsCheckedHeaders`; its fetch sends any header.

Residuals, each a difference from the document's own request:
- The speak-as rules are held within `declarativeNetRequest`'s session limits, less the rules outside the
  family: `MAX_NUMBER_OF_SESSION_RULES` and `MAX_NUMBER_OF_UNSAFE_SESSION_RULES` (a `modifyHeaders` rule is
  unsafe), and `MAX_NUMBER_OF_REGEX_RULES` for URLs that hold `*`, `^` or `|` (whose rule is a
  `regexFilter`). Past either, the update that installs a rule also retires the least recently used rules no
  send is running under. With every rule under a send in flight the zone CHECK-fails, and a refused update
  fails its sends and the zone reconciles its record with what the worker reports installed. The reference states no rate limit on
  `updateSessionRules`, and 3000 install-and-release pairs in a row were all accepted (6.0 s, measured).
- A rule cannot condition on a request header (Chrome's RuleCondition lists `responseHeaders` and
  `excludedResponseHeaders` and no request-header condition; `requestHeaders` in a condition is refused as
  "Unexpected property", measured), so the document's token rides in the URL fragment, which webRequest
  reports and a server never receives. `initiatorDomains` matches a host and not a scheme, so a no-tab request
  from a document whose host is this extension's id would satisfy the initiator condition; it cannot carry a
  live token, and the worker's header CHECK covers it.
- The header names a rule adds arrive lower-case and after the browser's own headers.
- Every send, its preflight included, carries `Pragma: no-cache` and `Cache-Control: no-cache` unless its own
  header list holds the field, because the wire's cache mode is "no-store" (Fetch §4.6 "HTTP-network-or-cache
  fetch" step 8.18; `lib/wire.js` says why it is that mode). The document's own request carries them only under
  its own "no-store" or "reload" mode. Chrome appends them beneath webRequest, so neither a rule nor the
  DevTools Protocol's `Fetch.continueRequest` sees or removes them, and the Protocol's
  `Network.setCacheDisabled` appends them too (measured in Chrome 155, `testing/nostore_fields_probe.cjs`).
- The order between unpartitioned and partitioned cookies of equal path length is not the browser's.
  `chrome.cookies` states no creation time.
- The storage access status is assumed `active`.
- The partition bit is computed as the request's own cross-site status, with the frame's
  `hasCrossSiteAncestor`, for the cookies a send carries and the ones its reply stores. A top-level
  navigation's partition is the site it navigates to, with no cross-site ancestor, as Chrome 148 keys it
  (measured); CHIPS §2.2 names the client's top-level site instead.
- Third-party cookies follow this extension's own setting, not the browser's, which the extension does not
  read (it holds no `privacy` permission). The setting is a boolean in the offscreen document's IndexedDB
  `prefs` store, restored before any send asks; only the person changes it, with the popup's control, whose
  message the offscreen document admits from an extension document only (`senderIsExtensionDocument`, by
  `MessageSender.origin`) and the host takes only with the user-initiated grade. The engine and pages have no
  message that reads or sets it; a content script's message is dropped at that gate (measured in Chrome 148:
  no reply, and the setting unchanged). It is read for each send and store that is cross-site with its site
  for cookies and is not a top-level navigation; off, such a send carries and stores Partitioned cookies only,
  under a rule naming the setting, which is what Chrome 148 does with its own setting off (measured). The
  default is on, what Chrome 148 does in a fresh profile with no setting changed (measured). A per-site
  exception ("allow" or "block") decides in place of the global setting for sends whose client's top-level
  site it names; it is the `third-party-cookies` row of that site in the per-origin egress table, persisted
  with it, set from the popup's control for the shown document's site through the same admitted message, and
  no egress grant (revoking an origin's egress leaves it). Both survive the offscreen document's recreation
  and a browser restart (measured in Chrome 148). A setting's write, like the egress table's and the page
  cache share's, is a "strict" IndexedDB transaction that counts as saved only on its `complete` event; a
  write that aborts leaves the setting in force for the session and the popup says it was not saved.
- An operator's frame policy is not observable from this zone, so an operator send that states none uses the
  default policy, strict-origin-when-cross-origin. An engine page request carries the referrer and policy the
  engine states on its request record, and a referrer not of the identity's origin is "client" (Fetch §5.4).
- An iframe srcdoc document's referrer source, its container's URL, is not held.
- The document's service worker does not see the send.
- The document's CSP binds an engine page request inside the engine, not here. `fetch_main_blocked`
  (Fetch §4.1 "Main fetch" step 7) runs for `fetch()`, XHR, images, links and scripts before a pending line
  exists, and `fetch_main_report_csp` (step 4, "report Content Security Policy violations for request")
  reports the list's report-only policies first. A request whose URL is concolic is not checked, since no
  policy matches a shape. An operator send is not checked against the frame's policy at all.

## Every way bytes leave

An egress is any path by which bytes this extension composed reach a peer it did not author. Three questions
place one: who chose the destination, whose credentials pay, and who composed the bytes. A path whose
destination the analysed bundle chose is what the chokepoint exists for. A path whose destination and
credentials are the page's own confers no privilege: it is a downgrade, and a check there could only refuse
something the page can already do. A path whose bytes the operator composed is authorized by a human at a
surface that shows them the bytes, and what it owes is a destination this zone can name exactly.

| Channel | Destination chosen by | Credentials | Enforcement |
|---------|----------------------|-------------|-------------|
| Analyzer HTTP (`safeFetch`) | what the bundle computed, or a seed the browser stated | cookies only on a same-origin document load | the chokepoint, above |
| Operator sends as a frame (`safeFetchOperator`) | the person, in the popup | the frame's own, by its partition and the request's credentials mode | the popup-sender CHECK; the initiator grade; Fetch's own refusals and §4.8 preflight; forbidden request-headers refused; a stated Origin or Referer only from the Send panel's fields, refused unless well-formed |
| Attacker-site configuration check (`safeFetchAttackerSiteCheck`) | the person, typing the site in the popup; one fresh name two labels under it | none (`credentials: "omit"`; no speak-as rule, so it carries no document's Origin or Referer) | reached only from the popup's setting (`AST_ATTACKER_SITE`, whose initiator grade the bridge CHECKs); the site is refused unless the URL parser reads it back as itself, letter-digit-hyphen labels with no userinfo, port, path or fragment (`lib/attacker-site.js`); one GET, no redirect followed, body not read; the network error's reason is webRequest's, read only |
| Renderer program assembly (`renderer-host.js`) | a constant list off the extension origin | none | no bundle influences it; a bundle-influenced name would make it analyzer HTTP |
| The page's own traffic through `intercept.js`'s `fetch`, `XMLHttpRequest`, `WebSocket` and `EventSource` wrappers | the page | the page's | none needed: the wrapper calls the original and confers nothing. A fetch() or XHR record's request line, header lists, request body and status are the browser's webRequest record of it (`lib/web-request.js`); the wrapper supplies only the response body, the call site and the key it is joined on. The browser's record is the observed request and the wrapper only adds to it: a record no capture joins (a fetch made from a realm the wrapper does not run in) is filed from the record alone, its response body absent, and a capture the record contradicts is refused |
| Operator writes into a channel the page opened (`WS_SEND_MSG`, `PM_SEND_MSG`, `MC_SEND_MSG`) | the page opened the socket, port or window | the page's | the router's document→document rule; `documentId` routing; a postMessage target must be one real origin (`_isRealTargetOrigin` in `lib/popup-console.js`, DCHECKed in `lib/popup-handlers.js`) |
| Live-verify attacker tab (`attackerPage.open`: the service worker's `tabs.create` of the address the offscreen named) | the person, by their click on the Verify surface, which shows the attacker page and the victim address before it; the zone names one of exactly five destinations (`_attackerPageAddress`): an attacker-server PoC's configured site root, only where every serve step's `reaches` row is `attacker-site`, a referrer PoC's attack `referrer` or a message PoC's act origin, each only where its `reaches` row is `attacker-site`, else the configured attacker site's root, else the constant launcher `https://example.com/` | the person's profile | the operator's explicit act, so no firing decision: `personVerifyAct` `CHECK`s the popup's own message (extension-origin sender pinned to `popup.html`, the user-initiated grade) and refuses one without the click's user activation, and `armAttackerPage` `CHECK`s that act, so no engine-initiated or scheduled path opens one; any other destination is refused; the worker `CHECK`s an https address with no userinfo, port or fragment as defence in depth |
| Live-verify navigation (`window.open` of the delivery address) | the page the sink was observed on, plus a fragment or query the engine declared | the person's profile | the address (see Live verify); the person's click |

The operator's channel writes are the one send outside `safeFetch`, and the reason is the reply's path: a
frame, port message or postMessage written into a channel the page holds is answered into the page's own
receiving code, which a channel the extension opened would never reach. They name no new destination (the
page chose it) and carry the page's own credentials, so they change no signal the chokepoint computes.

Not egress, though each greps like one: `renderer.html`'s `import()` of a `blob:` URL built from bytes the
offscreen already fetched; every `indexedDB.open`; the popup's request formatters, which build a `fetch(…)`
string for a person to copy; and `content.js`'s `submit` listener, which observes a submission the page made.

## Egress policy and its signals

Whether a request fires is a per-origin decision in `lib/safe-fetch.js`. The table `_EXPLORED` maps origin →
signal → permitted values; `_firingRefusal` fires a request when a default arm matches or when every gating
signal's value is permitted at the request URL's own `.origin`, and otherwise names the signal that decided:
the first condition of the page's-own-run arm the request fails (`provenance`, `doc-reach`, `actor`, `witness`,
in that order) that the origin's table does not permit either, or else the first unpermitted signal in
registry order. One value is refused at every setting: `bytes=unknown`, a request one of whose parts (its
address, a header value, its body) holds a value with no concrete example. No default arm admits it, the
attacker-site arm included, and no grant can name it.

| Signal | Values | Reliability |
|--------|--------|-------------|
| `destination` | `program`, `subresource`, `value` | stated (engine) |
| `actor` | `page`, `tool`, `drive` | certain: a literal in trusted-zone source at every caller; a `page` request reads `drive` under the engine's drive mark or the document record's |
| `provenance` | `observed`, `derived`, `forced` | stated (engine) |
| `doc-reach` | `observed`, `derived`, `forced` | the zone's document record (`lib/document-record.js`) |
| `cookies` | `yes`, `no` | certain |
| `header-authority` | `none`, `unknown` | certain |
| `witness` | `pinned`, `unpinned`, `unstated` | stated (engine), floored at `pinned` by the document record |
| `bytes` | `concrete`, `example`, `unknown`, `unstated` | stated (engine): the weakest class over the address, each header value and the body; `example` is the bytes the page computes from an unknown's example; a method grounded on an unknown's example is not yet one of the parts (the engine states its class on the pending record, and no line carries it here); `unknown` is never permitted; `unstated` is a part whose record carries no class, which every engine-named navigation's address is today |
| `url-authority` | `present`, `unknown` | partial: a miss is `unknown`, never "none" |
| `lineage` | `unknown` | undetermined |
| `reaches` | `attacker-site`, `another-party` | certain: the URL parser's host against the attacker site the person configured (`lib/attacker-site.js`); `attacker-site` is admitted by default and answered by this zone itself as the attacker's server (`attackerSiteAnswer`: 404 with the CORS headers an attacker writes, since every body the attacker's server writes is a serve act of a PoC record, which the engine answers before its request leaves), so it is never sent and reaches no other party |
| `method` | `GET`, `HEAD`, `POST`, `PUT`, `PATCH`, `DELETE`, `OPTIONS`, `other` | stated (the caller): every value but `GET` is default-only, admitted by a default arm and named by no grant |
| `invalidity` (does not gate) | `unstated` | intent |

`actor` is the one gating row the untrusted zone cannot reach; the `stated` rows are words the
attacker-controlled engine composes and the chokepoint `CHECK`s only for vocabulary.

Every request also carries the zone's record of the document it was made from (`lib/document-record.js`):
the navigation's reach grade, its drive mark, its witness mark, and HTML §7.1.5's creation sandboxing flag
set. The zone writes one per document when it provisions it, from the provisioning notice composed with the
creating document's record by HTML's own rules, so a document inherits every mark above it and every flag the
rules carry. A record is frozen, minted only by `docRecord`, and written once per document
(a second write is a `CHECK` in the zone). `docRecordJoin`, the one function that derives a record from
others, `CHECK`s that the result clears no mark and strengthens no reach, so nothing a document does relaxes
what its navigation carried. The chokepoint reads the record as a floor under the engine's per-request words:
`doc-reach` is its grade, a `page` request from a driven document reads `actor=drive`, and one from a pinned
document reads `witness=pinned`, whatever the engine's record states. The engine's words can narrow these rows
and never widen them, so an engine that states `undriven` or `unpinned` for a driven or pinned peer's requests
does not launder them into the page's own.

A request is judged under its asking document's record. The engine names the asking document on the pending
line (`ASKERS`, every document whose park the line folds) and on the host request line, and the zone answers a
name with the record it wrote when it provisioned that document; for a document the engine created inside its
own heap, which the engine names `<creator>.<k>`, it answers with the nearest provisioned ancestor's
(`docRecordOfAsker`). A name whose walk meets another instance's document, or no provisioned document at all,
is refused with `blocked-asker:<role>-<reason>` (`docRecordAskerRefusal`), which says which document failed and
why: the `asker` of a request, the `creator` of a create, the `issuer` of a provisioning notice or the
`navigable`'s current document, each `elsewhere` or `unprovisioned`; a create whose child name is not minted from
its creator is `blocked-asker:child-not-minted`, and a navigation whose new name has no creator component is
`blocked-asker:document-not-minted`. `<k>` names the history that created the document (solver/world.c), so every
timeline replaying that history announces the same name and one instance serves them all; a create, swap or
navigation under a held name at another address is two documents claiming one name,
`blocked-asker:child-readdressed` or `blocked-asker:document-readdressed`. A provisioning record is judged the same way by the document that issued
it: a create by its creator, a `navigable.swap` or `navigable.navigate` by HTML §7.4.2.2's sourceDocument (whose record the
new document's joins with that of the navigable's current document, the one its name is minted from), and a
`document.seed` by the declaring document. A `navigable.swap` or `navigable.navigate` is a rendezvous
(`core/frame/navigable_provision.h`): the engine moves its navigable only when the zone answers that it seated
the document, so a refused one leaves the navigable on its own document. An instance has no record of its own. A navigable's HTML §7.2.2.4
opener is judged by the same bound: on a `navigable.create` or `navigable.open` (an auxiliary navigable the
engine holds) the engine's opener may name only the creating document at the instance's origin, or nothing,
and the zone records the opener from that; a `navigable.navigate` hands its peer only the opener the record of
the nearest document up its name allows (`docRecordOpenerOf`, `docRecordOpenerClaim`), and any other claim is
refused as `blocked-asker:opener-foreign`, or `opener-elsewhere` / `opener-unprovisioned` when that walk meets
another instance's document or none. A line that folds several
parks is judged under the meet of their records (`docRecordMeet`), because one reply answers them all and the
engine folds the line's own marks toward the most permissive member in the same way.

The flag set follows §7.1.5 and §7.3.1.7 exactly. A nested navigable's set is the union of the notice's set
(the engine's computation of its `<iframe sandbox>` attribute and its embedder's active set) and the creating
document's record, so no frame regains a permission any sandbox above it removed. An auxiliary navigable (a
`navigable.open`, or a create with no parent for a noopener one) is refused outright when the creator's record
carries the sandboxed auxiliary navigation flag, whatever the engine answered, and so is every navigation of it
into a peer (`blocked-asker:child-sandboxed`); otherwise it starts from the notice's set, plus the creator's
whole set only when the creator's carries the sandbox-propagates flag. So `allow-popups-to-escape-sandbox` lets a popup out only when
every sandbox above the creator allowed it. The one branch that is not the spec's: the risk marks always
propagate, popups included, because they describe this tool's act and no attribute the page writes can opt
out of it. The zone hands the engine the record's flag set, never the notice's, so a notice that drops a flag
its creator's sandbox carries is not believed. A signal the chokepoint
cannot determine is shown as `unknown` rather than left out, because an absent row reads as a question that was
answered. `_signalRegistryCheck` refuses a duplicate signal, an unknown reliability grade, a non-gating signal
with more than one value, and a default arm naming a value the registry does not have.

The default arms (`_DEFAULT_ARMS`, shown to the person by `safeFetchDefaultArms`) are the engine loading the
seed address as a spec-compliant browser would, and nothing else. Three arms: a request to the attacker site
the person configured, which this zone answers itself as the attacker's server; the seed load itself (`actor=tool`, `provenance` and `doc-reach`
both `observed`); and the page's own unforced run — `provenance` `observed` or `derived`, `doc-reach`
`observed` or `derived`, `actor=page`, `witness=unpinned`. That last arm is one rule for every kind of act:
a program load, a subresource load, a `fetch()`, a navigation, a WebSocket handshake and a post to another
document are judged by the same four rows, and `destination` is shown and decides nothing. A request on a forced path, a request of
a document reached on a forced path, a driven request, a probe and any tool-composed request fire only at an
origin a person widened; each is still recorded with everything computed about it. The load of a route a
document declared is discovery and states `actor=tool`: HTML §7.4.4's URL and history update steps fetch
nothing, so the page sent no request for that address. The witness mark is independent of the provenance: a
`derived` path that pinned a value does not fire, and neither does a forced path that pinned nothing.

This is the owner's rule in their words — "Egress policy considers if code paths are default (always allowed)
or forced"; "recording only sends what the page itself would send"; the engine "should act as a spec
compliant browser using provided seed url" — and it replaces arms that fired a program or subresource load
on its destination alone and an unpinned request on a forced path.

Beside the provenance, every engine record of a request states a drive mark, `driven` or `undriven`
(`PENDING_DRIVEN_*`, read off `flow_path_driven` and asserted at `endpoint_record`): `driven` means the request
was minted inside a flow driven by this tool: a drive of a function the page never called, or a candidate run
that re-executes the page with a payload the engine chose (an @S breakout, or a witness value under
verification). It is a separate fact from the provenance, because a drive that forced no branch computes its
values from real inputs and stays `derived`; a candidate's path is marked forced and pinned at the substitution. The
`actor` row reads it alone: a `page` request that is `driven` reads `drive`, which neither the page's-own-run
arm nor the seed arm admits, so nothing a drive reaches fires by default, a program or subresource load
included. The mark can only narrow `actor`, never widen it, and a `page` caller must relay it (`_drivenOf`).

- A person widens an origin through the popup's `EGRESS_POLICY` command (`renderEgressPolicy` in `popup.js`,
  which states `initiator: "user-initiated"`). The router admits it only on the document→document rule,
  `handlePopupMessage` re-asserts that, and `astDispatch`'s `AST_EGRESS_POLICY` arm in `bridge.js` `CHECK`s the
  initiator grade, asks `safeFetchWidenable` and `safeFetchSignalUsable` for a refusal reason, and only then
  calls `safeFetchWiden`, `safeFetchUnwiden` or `safeFetchPermit`. The subject is the browser-stated origin of
  the pinned document (`currentPrincipalOrigin` in `popup.js`), never one parsed from a URL.
- The table is keyed by the serialized tuple origin, http(s) only: `safeFetchWidenable` refuses an address, an
  explicit default port and an opaque `null`.
- Grants persist in the offscreen's IndexedDB (`apiclient-frontier`, store `prefs`, key `exploreOrigins`),
  written from `safeFetchEgressTable` by `egressPolicyPersist`, so a grant the chokepoint refused is never
  stored. `egressPolicyReady` restores them through `safeFetchEgressStated`, and its promise is registered with
  `safeFetchEgressStating` at load; `safeFetch` awaits it before the firing question, so no door can be
  answered from the empty table. `_firingRefusal` DCHECKs that the table was stated.
- A stored grant from the earlier single-switch control (an array of origins) is dropped, not read as
  "everything", and the popup names the dropped origins (`legacyDropped`). A signal a stored grant does not
  name is not permitted, so adding a signal narrows every existing grant. The popup shows such an origin as
  needing re-permitting for each gating signal it permits no value of (`safeFetchEgressUnnamed`), and its
  one-click allow stays enabled until it does.
- Signals added since grants were first stored, each narrowing every grant stored before it: `reaches`
  (`attacker-site`, `another-party`), with the attacker-site setting. A grant stored before it refuses
  `reaches=another-party` until the person permits it again. `actor` gained the value `drive`: a grant of
  `actor=tool` stored before it does not cover a driven request. `bytes` and `method` gate: a grant stored
  before one of them names no value of it and permits nothing at that origin until the person permits it
  again; a stored grant's `address` or `body` row names a row this build does not have and is dropped at the
  restore.
- The native host states its table synchronously, and `--explore <origin>` in `engine/trusted.mjs` is
  `safeFetchWiden`.

## Storage

- Learned state lives in the offscreen document and in IndexedDB at the extension origin: `uasr_store`
  (`lib/persistence.js`) for the learned store, and `apiclient-frontier` (`idbOpen` in `bridge.js`) for the
  cross-session frontier and the `prefs` store. The request log is in memory for the offscreen's lifetime.
  Content scripts have no read path into either.
- `declarativeNetRequestWithHostAccess` exists so a zone send can carry a document's headers (below, "Sends
  that speak as a document"). It is the variant that acts only where host permission exists, and that adds
  no install-time warning. `speak-as-rule.js` is its only caller, and every rule it installs passes the
  identity CHECKs there.
- `webRequest` exists so a captured fetch() or XHR is described by the browser rather than the page, and so
  the zone can follow its own sends' redirects. The service worker listens to `xmlhttprequest`-type requests
  of documents (a tab and a `documentId`; never the offscreen's own) with `requestBody` and `extraHeaders`,
  blocks and modifies nothing, and relays each event to `lib/web-request.js`; and, in `wire-events.js`, the
  events of the offscreen document's own sends (no tab), whose 3xx, `Set-Cookie` fields and network-error reason
  `lib/wire.js` answers to the send that made it. Its records carry the person's Cookie and Set-Cookie: the log keeps neither value
  (Cookie only as the fact that one was sent, Set-Cookie not at all), and key extraction runs over the
  page-settable headers alone. A document's records are reclaimed when Chrome closes its `doc-lifetime.js`
  port with no reason (a closure for the back/forward cache carries one), and at its tab's close. The port's
  sender is the browser's, so a renderer can end or prolong only its own document's records.
- `publicSuffix` exists so the zone's sites are the browser's own: a site, a SameSite status, a cookie
  partition and a cookie's `Domain` are decided over the registrable domain Chrome's cookie jar uses
  (`GetDomainAndRegistry`), which the service worker reads from `chrome.publicSuffix` and the zone memoizes
  per host and per browser version (`lib/site.js`). It reads the browser's list and nothing else, and it
  needs Chrome 153 (`minimum_chrome_version`). The native host's zone, which has no browser, answers from
  the engine's own list (`engine/psl.mjs`).
- `manifest.json` requests `offscreen`, `cookies`, `declarativeNetRequestWithHostAccess`, `webNavigation`,
  `publicSuffix`, `scripting`, `tabs`, `webRequest` and `unlimitedStorage`, and not `storage`, so `chrome.storage` is
  undefined in every context and a compromised renderer cannot read
  keys through it. `unlimitedStorage` lifts the origin's quota and grants no read API. The security claim is that
  `git grep -n 'chrome\.storage' extension/` finds no call site, only comments.
- `cookies` exists so a send that speaks as a document can carry exactly that document's cookies
  (`lib/request-identity.js`). It reads the jar with `cookies.getAll`, partitioned cookies through a
  `partitionKey`, and asks `cookies.getPartitionKey` for a frame's key. Only the service worker's `__rpc`
  arms call it, and those serve only the offscreen document (`OFFSCREEN_HREF`). One arm writes: `cookies.set`
  takes a cookie `lib/cookie-store.js`'s storage model kept from a credentialed reply, `CHECK`s its shape and
  writes it to the default jar; no arm removes one, and an expired cookie replaces its namesake by
  eviction. The grant is read and write access to every cookie under `<all_urls>`, so a hole in the `__rpc`
  sender gate exposes and can rewrite the person's whole jar.
- The service worker holds no learned state and relays no renderer's message. Content scripts message the
  offscreen directly, so the service worker cannot launder a renderer's message into an extension-origin
  one. What it relays of page traffic is the browser's own webRequest record, which no renderer can author.
- The renderers' disk tier is the offscreen's IndexedDB `apiclient-spill` (`lib/spill-store.js`), emptied when
  the zone opens it and of each instance's entries when its frame is removed, since the bytes hold pointers into
  that instance's memory and nothing else can read them. A write is refused past the configured device share
  less the frontier's stored documents, which leaves the bytes in the renderer.
- The engine frame has an opaque origin and keeps nothing between sessions; parked work persists through the
  offscreen's frontier. A parked residue is engine-written bytes (a same-build resume reads C code offsets out
  of it), so its key (`frontierKeyOf`) names the principal, cookie partition and session state of the document
  that parked it, and `engineRoot` `CHECK`s the principal on the way back: only an instance of that principal
  and session reads it, so a dishonest engine's residue grants nothing beyond what its own instance held. The
  sends its root document recorded go with the residue under the same key, so they answer nothing beyond
  what the parked instance's own sends did. An
  opaque document's principal is unique to it, so its residue resumes only through its own rehydration.
  Whether a resume is the same build, and so reads those offsets at all, is decided from the zone's
  statements only: the SHA-256 of the module it instantiated (`SetBinaryDigest`, at creation) against its own
  record of the module that parked the entry (`program`, written by `frontierPut` and handed with the residue
  to `Begin`). The digest the residue states about itself is only compared with that record, and a residue
  claiming another module than the one recorded is refused whole; an entry with no record replays.

## The engine is attacker-controlled

- It cannot read or set a principal. Principals live in the offscreen, a different document, and `bridge.js`
  passes them to `safeFetch` per call. It has no network and no `chrome.*` (see the engine frame, above): its
  `fetch()`, XHR and `import()` targets are untrusted URLs the chokepoint judges.
- One instance per origin-keyed agent cluster, `(browsing-context group, origin)`, never per tab or per page.
  `clusterKeyOf` in `bridge.js` builds the key from the message's `groupId` and `origin`. For a document the
  browser reported, both halves are browser-stated: the group is `_browserFacts`' `tabId` (`sender.tab.id`)
  and the origin is `_senderOrigin`'s, so two sandboxed iframes of one page are two clusters. A document the
  zone provisions itself takes its creator's group, or a group the zone mints for a `noopener` auxiliary, a
  swap, a seed, a cold resume or a verify session's re-fire, and never one the engine states. Its principal comes from its record
  (`principalOf`, HTML §7.3.2.1 "Creating browsing contexts"' determine the origin): a record carrying the
  sandboxed origin flag gets a fresh `null:` token, so it is its own cluster, never joins an instance of its
  URL's origin, loads and fetches with no session, and speaks to pages as `"null"`. The engine computes
  `"null"` from the same flag set (`qjs_init`). A same-origin child is a second realm in its creator's heap (`child_in_this_agent` in `navigable.c`); a second cross-origin document of
  one cluster, or a navigation replacing a group's top, joins the running instance (`engineJoin`, over the
  engine's `qjs_join`) instead of getting a second heap.
- The engine names the child documents it creates; the offscreen routes them. Identity may be minted by the
  untrusted side because it is only a name, but routing and the origin stamped on a delivered message are the
  trusted zone's alone: a cross-document message is an emission (`windowproxy.post`, carrying the target, the
  sender's world, the target origin and the serialized bytes, from `window_message.c`, then the posting flow's
  reply clock, which the zone reads and does not route), and the offscreen stamps it with
  `stampOrigin(eng.origin)` after a `CHECK` that the sending instance has a recorded principal.
  A forgeable `event.origin` would defeat every origin check in every bundle the engine analyses.
- Cross-instance state crosses as serialized, typed text, never a live value, and a synchronous cross-instance
  read is a suspend point. The cross-origin `WindowProxy` member list is declared beside the `Window` member
  table in `engine/host/browser/core/frame/window_proxy.c`.
- What the engine states to the chokepoint (`destination`, `mode`, `provenance`, `pinned`, `credentials`) is
  checked for vocabulary, not for truth. The engine can never turn cookies on (`_credentialedOf` only narrows),
  never chooses `actor`, and never states the origin a reply is judged against. A false mode can only pick
  among the three page-readable modes (`pendingRequest`), and the weakest of them, `no-cors`, hands a `fetch()`
  no bytes; the bytes it does hand an element are the ORB residual below.

## Live verify

Live verify runs the engine's exact PoC in the person's real Chrome. The extension runs no code in the target
origin and performs no act of the victim's there: it holds no `debugger` permission, sends no DevTools Protocol
input, and `chrome.scripting` injects only into the attacker tab it opened. Its signal is one-sided: a hit says
the payload's code ran in a document of the delivered origin, not that the sink produced the post.

- Every breakout the engine solves and fires carries its witness,
  `void(top.opener||top).postMessage(<marker>,String.fromCharCode(42))` (`solver/solve.h`), a post to the
  attacker page that opened or embeds the delivered document's top-level traversable, so Chrome receives the bytes the engine proved
  against the page's filters and transforms, and `buildLiveDelivery` edits none of them. An instance's own
  breakouts carry the analysis marker `solve_init` mints from the engine's entropy, which leaves the instance
  only inside its findings. `startExploitProbe` keys each session by a `crypto.randomUUID` and mints the
  session's own marker (`verifyMarkerMint`, fifteen decimal digits, never stored). The session fires the
  finding's recipe under that marker before anything is delivered (`refireProvision` in `bridge.js`): the
  finding's root document is provisioned again in an instance of its own, whose browsing-context group
  `refire:<session>` is minted per session and holds no other document, so it is one agent cluster and
  `registerRenderer`'s one-instance refusal holds as for a `cold:` rehydration. The recipe is handed before
  `Begin` (`Refire`, `qjs_refire`), the instance's pending requests are answered from the recipe's `R` entries
  with bodies this zone kept by digest from the replies it handed the finding's instance (`refireAnswer`,
  `lib/recipe-replies.js`), and none of its requests is sent, whatever the egress table permits: a request the
  recipe records no reply for, and every document load and XMLHttpRequest, is declined `refire-unrecorded`. The
  delivery is built from that instance's `securityRefires` record for the session's marker, never from the
  finding's own `poc`. Every delivery opens the address of the
  record's `attack` (`solver/attack.c`): the engine composes it from the reads its fired world answered, every
  address source already placed, and the zone composes none of it. An `address` delivery produces a PoC from
  it, and a `navigable-name` delivery produces one from the open step's `name`, the bytes the engine's read of
  `window.name` answered: the attacker page opens the address under that name (HTML §7.2.2.1 "Opening and
  closing windows"). A `referring-address` delivery produces one from the open step's `referrer`, the bytes the
  engine's read of `document.referrer` answered: the attacker page is opened at that address on the attacker site,
  inserts `<meta name=referrer content=unsafe-url>` (HTML §4.2.5.1 "Standard metadata names" sets its document's
  referrer policy at the insertion) and opens the victim, which then reads that whole address (measured in Chrome
  155: without the insertion the victim reads the attacker origin only and the PoC does not fire). A
  `cross-document-message` delivery produces one from the attack's post steps, and a `user-input` delivery whose
  acts type into one field produces one: the attacker page opens the page itself, and that typing step names
  the payload as the text the person types. An `attacker-server` delivery produces one from the attack's
  `serve` steps: the attacker page, at the configured site's root, POSTs each to its own server
  (`ATTACKER_SITE_SERVE_PATH`, synchronously) and then opens the victim, whose request the server answers with
  that step's bytes; a serve step whose address is not under the configured site, or no site, is a stated reason.
  Under any of these the attack's `post` steps (`solver/attack.c`:
  each message act's route, origin and data as the fired world delivered them, and how many of the person's
  acts stand before it) are performed when they share one route and one origin under the attacker site
  (`_attackPosts`): the attacker page, opened at that origin, opens the victim and posts those due before the
  person's first act every 250 ms over the wait, or embeds it and posts them after its load, each post
  targeting the victim's origin (`_armRun`); each later post is a button of its own on the attacker page.
  Every other mechanism (`plant`, `user-file`, a `user-input` PoC typing into several fields, and posts outside
  that shape) answers a stated reason (`pocWhy`) instead of a PoC.
- `EXPLOIT_PROBE_START` answers the attacker page's address and the victim address with the PoC, and the popup
  shows both, with the PoC's steps, before the person's second click, which sends `EXPLOIT_PROBE_ARM` with that
  click's user activation. `armAttackerPage` runs only with the act `personVerifyAct` mints from it, names the
  address (`_attackerPageAddress`: an `attacker-site` referrer or act origin, the configured site's root, or the
  constant launcher; a referrer, message or attacker-server PoC whose address no configured site holds is a
  stated reason, and no tab opens); the
  service worker's `attackerPage.open` opens it and records the tab in `_attackerTabs`; after a wait for the tab
  to complete, `scripting.exec` runs the named injectors in that tab: `pocAttackerWitness` in its `ISOLATED`
  world, `pocAttackerButton` (a Run button) in its `MAIN` world, for a PoC with an `open` act
  `pocAttackerOpen`, the button that opens the address again, and for each post due after a step of the
  person's `pocAttackerPost`, a button posting that step's engine bytes to the window the attacker page made
  last. `scripting.exec` `CHECK`s that the tab is one
  `attackerPage.open` opened and is still open, and injects its top frame only, in the world
  `_PROBE_INJECTOR_WORLD` names. The offscreen selects an injector by name and passes only serializable
  arguments, so it cannot inject code of its own composing, nor name the address or the tab it runs in. The
  record is the worker's memory, so after an eviction an injection is refused rather than allowed. The person's
  click is the user activation `window.open` needs.
- The acts a PoC was verified under (`acts`, solve.h: a click, typing, a drop, a scroll, a close request), apart
  from its messages, which the attacker page posts, are the person's. The popup states them as numbered steps described as a person sees them
  (`lib/popup-security.js` `_actSteps`), before the open and beside every verdict, and nothing performs them. A
  delivered PoC with steps and no fire reads as waiting on those steps; the panel cannot see them performed, so
  a fire is the PoC verified when it came after the person performed them, and the fired verdict says so.
- The delivery is a real top-level navigation in the person's profile, with cookies, outside `safeFetch`. It is
  inside the model because of the address: scheme, host and path are the ones the person's browser already
  loaded, and the analyzer supplies only a fragment or query. The deny list's harm condition (credentialed and
  not observed) is false by construction there.
- The delivery witness is the browser's commit: the service worker relays `webNavigation.onCommitted` only for a
  document a live-verify attacker tab made (the top frame of a tab it opened, by `onCreatedNavigationTarget`'s
  `sourceTabId`, or a frame of the attacker tab) as `__evt DELIVERY_COMMITTED`, and `_recordProbeDelivery`
  latches `delivered` when its url is the delivered address and its frame is the session's route. A document of
  the delivered origin committed at the address apart from the payload's component is recorded as a near miss.
- The firing witness is the attacker document's: `pocAttackerWitness` relays a trusted `message` event whose
  data is the witness marker as `PROBE_HIT` under the session's id, with the event's origin, which HTML §9.3.3 "Posting messages" stamps with
  the poster's; a page script can dispatch a `MessageEvent` but not a trusted one. `_recordProbeHit` records
  every hit and marks it `attributed: false`, with its reason, when the session delivered nothing, when the
  browser's `MessageSender` names a document other than the attacker tab's top frame this session armed, or when
  the posted origin is not the origin of the address this zone built. The posted origin is read in the attacker
  tab's renderer, so it is that renderer's statement of a browser-stamped value.
- A request-class finding (`firesOn` `request-observed`) is proven by its request leaving, so its firing witness
  is the browser's: `_recordProbeRequest` reads the worker's relay of webRequest's `onBeforeRequest` for a
  document's fetch() and XHR traffic (the same relay `lib/web-request.js` reads; webRequest only observes, and the
  worker sends nothing), keeps each request to a host the configured attacker site holds, and
  `_probeRequestHits` records an attributed hit for a session whose delivered document (its `documentId`, latched
  from the commit) made it. No marker is involved, and nothing runs in the delivered document or the attacker
  page for it.
- `POC_RAN` is the attacker document's own account of its run; the offscreen records the browser-stated origin
  beside it and treats it as an explanation, never as evidence of a delivery.
- The marker rides inside the payload, which is delivered in the page's own address, so any script of the
  delivered origin that can read it can post it to the attacker page. The marker is the session's, so a
  document of that origin that kept one from an earlier delivery posts a marker no later session counts. Within
  one delivery a positive is fabricable by the origin under test and a negative is suppressible by it. A delivered document whose `opener` is severed (its
  Cross-Origin-Opener-Policy) and which is not framed has no window to post to, so it fires unwitnessed. The
  verdicts `_pollVerify` renders say so: the fired verdict states that it is not proof the sink produced the
  post, and every non-firing verdict states that it is not a statement that the sink is safe.

## Popup rendering and extension CSP

- Extension pages run under `default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; worker-src 'self';
  style-src 'self'; img-src 'self'; connect-src 'self' https: http: data:; frame-src 'self';
  frame-ancestors 'none'; form-action 'none'` (`manifest.json`). No resource is web-accessible, and
  `frame-ancestors 'none'` stops any page framing the popup or the offscreen. A web page's `window.open` of an
  extension page runs nothing there (measured in Chrome 155).
- The pages are not cross-origin isolated: `manifest.json` states no `cross_origin_embedder_policy` and no
  `cross_origin_opener_policy`. Nothing uses what isolation grants (no `SharedArrayBuffer`, `Atomics` or shared
  `WebAssembly.Memory`; the scheduler's slice is engine work counted at dispatch), and isolation would hand
  the engine frame, once delegated `allow="cross-origin-isolated"`, a `SharedArrayBuffer` and a 5 µs clock
  (measured in Chrome 155). COEP would refuse only cross-origin `no-cors` subresources without CORP, which
  this policy already refuses. COOP `same-origin` would sever the opener of a window an extension page opens,
  and none opens one with an opener: `domLink`'s links are `target=_blank` with no `opener` keyword, which
  HTML §4.6.5 "Following hyperlinks"' get an element's noopener makes noopener, and the zone opens tabs with
  `chrome.tabs.create`. Measured in Chrome 155 without COOP: such a link's page reads `window.opener` null,
  while a `rel=opener` link's and a `window.open`'s read it non-null.
- `popup.html` and `dev.html` require Trusted Types with no policy (`require-trusted-types-for 'script';
  trusted-types 'none'`), so every HTML sink throws when handed a string. Page-derived text reaches them only
  as text nodes and allowlisted attribute values built by `lib/dom-builder.js`, which parses no markup;
  `domLink` is its one writer of `href`, and only for an http(s) URL. A page-derived string can still read as
  spoofed text, or be a link the person might click.
- Page-claimed fields are labelled as claims: `_claimedOriginPair` and `PAGE_CLAIMED_ORIGINS_TITLE`
  (`lib/popup-reqlog.js`) for postMessage and MessageChannel origins.

## Verdicts

- Only firing proves a PoC, and the PoC is derived from the run (the real sink parse context, byte provenance
  through the real filter, and the path's value domain), never from a payload table. Absence of a PoC is a
  parked search, never a "safe" verdict.
- An open redirect is not a finding class: a redirect executes nothing, so there is nothing for the one oracle
  to fire (`engine/host/browser/core/frame/location.c`).

## Known residuals

Each residual states what is not covered, what would close it, and how its absence shows.

| Residual | Not covered | What closes it | How its absence shows |
|----------|-------------|----------------|-----------------------|
| Private network by name (write side unmitigated) | `_ipAddressSpace` classifies IP literals by Local Network Access's "Non-public IP address blocks" table and the names `localhost`, `*.localhost` and `*.local`; any other name is `public`. A name that resolves to a local or loopback address (an intranet name, `.internal`, `.lan`, a single-label host, `127.0.0.1.nip.io`) is therefore sent from a public page, including by the default arm for the page's own unpinned `fetch()`. The reply is unreadable unless that host answers `Access-Control-Allow-Origin` for the page or `*` (`_corsCheck`). No stable MV3 surface resolves a name before the connection: `chrome.dns` is Chrome Dev only, `webRequest` reports the address only on events after the request was sent, and blocking `webRequest` is policy-installed only. Whether Chrome's own Local Network Access check applies to this extension's offscreen fetches is unmeasured | Chrome's local-network gate shown, in real Chrome, to apply to this extension's fetches, or a resolver this zone can ask before connecting | a page analysed from a public origin causing a request to a host on the person's network |
| No ORB for a no-cors element's bytes | CORB applies to script-like destinations only, so a cross-origin `no-cors` image, style or font body of any type is delivered to the engine; page script cannot read it, but a compromised engine could | Chromium's ORB rules for the other no-cors destinations | a JSON or HTML body delivered for an `image` destination |
| A browser-reported local-scheme frame's address space | A local-scheme document the zone provisions takes its initiator's address space from the initiator's record. A local-scheme frame the person's browser loaded (`content.js` runs in a `data:`, `blob:` or `about:` frame under `match_origin_as_fallback`) reaches the zone as an ambient seed with no record of its initiator, so it gets a new container's space, public, where HTML §7.1.7 "Policy containers" and Local Network Access §3.5 give it a clone of its initiator's. Its requests to that initiator's private network are refused: a narrowing. No browser-stated fact names the initiator. `runtime.MessageSender` states the frame's own `url`, `origin`, `frameId` and `documentId`, and `webNavigation.getFrame`/`getAllFrames` add `parentFrameId` and `parentDocumentId`, read from Chromium's API schemas and not measured for such a frame. The parent is not the initiator when a sibling or an opener navigates the frame. The frame's origin does not fix the initiator's container either: FileAPI §8.3.2 "Access restrictions on blob URLs" exempts top-level navigations, so a public page can load a loopback origin's `blob:` URL and its `about:` children then carry that origin under the public page's container. Either fact would widen | a browser source that names a navigation's initiating document; the DevTools Protocol under the `debugger` permission is the unmeasured candidate, which this extension does not take | `blocked-local-network:<space>-from-public` on a request from a local-scheme frame of a loopback or local page |
| Credential lineage | the chokepoint sees the credential state of the request in front of it and nothing about where the address came from | a `credentialed` bit on the response the engine ingests, carried into the concolic value's source identity and composed at the park beside the provenance word | every request at an origin reading `lineage=unknown`, including addresses the bundle built from a logged-in reply |
| Authority in a path segment | `url-authority` matches capability-URL parameter names and the JWS prefix only; an opaque token in a path reads `unknown` | read the signal off the engine, whose park knows which source each segment came from | `url-authority=unknown` doing all the work at a widened origin whose addresses carry capability tokens |
| Engine-stated signals | `destination`, `provenance` and `witness` are the engine's words, so an engine that states `observed` or `unpinned` falsely for a request made on its own path reaches the default arms. A document's own drive and witness marks are not this case: the zone's record floors them. What fires is still an uncredentialed GET under every other gate | none in this design; `actor` and the document record are the parts that do not rest on the engine | requests firing by default at an unwidened origin whose provenance the run's own log contradicts |
| The control is the safety | with nothing refused at every setting, a person who ticks a row without reading it permits its consequence | the surface stating each row's consequence and reliability (built); nothing removes the person's choice | a widened origin firing requests its owner did not expect |
| Same-origin probe-hit fabrication | the marker is in the delivered address, so any script of the delivered origin that reads it can post it to the attacker page, and the post's origin is all the witness learns of its sender. Across sessions it is closed: each session's marker is minted for it and the finding's recipe re-fired under it | within one delivery, irreducible by this mechanism | a fired verdict for a sink that never fired, on a page that reads its own address |
| Hit attribution is not tied to the delivered document | `_recordProbeHit` attributes a post from the delivered origin; it does not establish that the posting window is the document `_recordProbeDelivery` latched | the witness comparing the message's `source` with the window the attacker page opened or embeds, which is held in that page's `MAIN` world | an attributed hit while a second document of the delivered origin holds the marker |
| A registered domain's message origin | a PoC whose message act's origin is `registered-domain` is stated as engine-fired, live-unverified, since no attacker site the person configured holds that name | the person's statement of a registered domain they hold, configured like the attacker site and opened at the act's origin | a PoC whose message act is `originOwned:"registered-domain"` answering `pocWhy` where `attacker-site` message PoCs beside it arm a Run button |
| Passive learning is page-claimed | `RESPONSE_BODY`, `CONTENT_FORM_SUBMIT` and the `sourceOrigin` / `targetOrigin` on `PM_RECV` / `MC_OPEN` records are built in the page's renderer, and any script there can dispatch the wrapper events, so a page can file records under any address or origin. They do not reach the engine as an `event.origin` | none at this layer; the popup labels them as claims (`_claimedOriginPair`) and refuses to reply to a non-origin (`_isRealTargetOrigin`) | records for an origin the person never visited, learned while on an unrelated page |
| Cross-origin child navigables load uncredentialed | `navigationCarriesSession` refuses the session cross-origin, because the chokepoint's credentialed gate asks whether the requesting principal may read the bytes, while a navigation's reader is another instance keyed on the response's origin | a document-load type in `safe-fetch.js` whose read principal is the response's own origin, not an `if` at the caller | cross-origin child documents loading in their logged-out form |
| Page requests are uncredentialed | `fetched` and `fetchedXhr` state `credentialed: false`, so the analysed page's own data requests see the logged-out reply. They already pass the page origin the credentialed SOP would need (`eng.origin`); the wrong origin would be `originOf(msg.sourceUrl)`, which gives a sandboxed iframe its embedder's | a per-origin credential decision over the request's own credentials mode | an app whose boot data differs by session analysed in its logged-out form |
| A credentialed request cannot carry a header list | `_credentialedOf` `CHECK`s the combination, because nothing states whose header list it is | an ownership statement carried from the site that knows, as `provenance` is | that `CHECK` firing |
| `same-origin` credentials mode where the zone is willing | `_credentialedOf` has no pre-request same-origin test, so it `CHECK_FAIL`s | the same-origin test on the request URL against `pageOrigin`, read before the wire | that `CHECK_FAIL` firing; every willing caller today states `include` |
| Whether a navigable is nested or auxiliary is the engine's word | the zone reads the create notice's parent field to choose §7.1.5's union over §7.3.1.7's popup rule. Every fact it could read the kind from instead (the parent and opener fields) is engine-stated too, because the analysed navigables exist only inside the engine. The creator's record bounds it: a frame stated as a popup sheds only what §7.3.1.7 lets a popup of that creator shed, which is nothing unless the creator's record has neither the sandboxed auxiliary navigation flag nor the sandbox-propagates flag, that is, unless every sandbox above the creator allowed `allow-popups-to-escape-sandbox`. The creator is itself the engine's word (the create notice's `creator`, checked only to be a document of the creating instance, per "Which document asked is the engine's word"), so the bound is the most permissive record among that instance's documents, and naming such a creator sheds its flags with no mislabel at all. The risk marks are not affected | a navigable kind and a creator the trusted zone observes, which needs the analysed frame tree to exist outside the engine | a frame's record without a flag the record of the document whose code created it carries |
| Which document asked is the engine's word | the asking document's name is engine-stated, so an engine can name any document of its own instance, and the floor for a request is the most permissive record among that instance's documents rather than their join. Documents of one agent cluster share one heap and call into each other's realms, so which of them made a request is a fact only that heap holds | none in this design; a name outside the instance is refused | a request firing under a record that the document whose code made it does not carry |
| A document the engine created in its own heap has its nearest provisioned ancestor's record | the zone never sees an in-heap creation's own words (a same-origin frame's sandbox attribute, a forced or driven navigation inside the instance), so such a document's requests are floored by its nearest provisioned ancestor's record and its own marks rest on the engine's per-request words | in-heap creations announced to the zone with their words, recorded as a provisioned document's are | an in-heap document's request firing at a default arm when the navigation that made its document was forced or driven |
| An auxiliary opened without `noopener` | it shares its opener's group but lands in another tab, so `clusterKeyOf` splits the pair; `MessageSender` carries no opener | a browser-stated opener fact joined to the opener's group | an opener and its popup analysed in two instances |
| Dev-build asserts on renderer-supplied input | `renderer-host.js`'s window handshake DCHECKs the frame's record. In dev a compromised renderer can make those handlers throw; in release a malformed reply reaches its consumers unvalidated | refuse a malformed record with the handshake's own error instead of asserting on it | a dev build throwing at those sites for a page's malformed reply |
| Channels CSP does not govern, after a sandbox escape | an escape into `renderer.html`'s realm has no `chrome.*`, no principal and no `fetch`; whether it can reach the network through a channel CSP does not cover (such as WebRTC) or by navigating its own frame is not measured in this tree. The offscreen's `frame-src 'self'` is the policy that would answer the navigation half | a measured negative in real Chrome with a positive control beside it | traffic from the engine frame's process that no `safeFetch` call accounts for |
| Two agent clusters in one OS process | each cluster's instance is its own sandboxed frame, realm and WASM memory, but Chrome chooses the frame's process and may host several engine frames in one: measured in Chrome 155 (headless), the frames of `excalidraw.com` and `app.excalidraw.com`, two clusters, ran in one renderer process, and killing that process ended both. The boundary between two clusters' heaps is then the WASM sandbox and the realm, not a process, so an escape from one engine's WASM memory reaches another cluster's heap, and one instance's crash, hang or memory exhaustion is every co-hosted instance's | a process per cluster that Chrome assigns on a key this zone controls, shown in real Chrome to put two clusters' frames in two processes with a positive control beside it; no MV3 surface for one is known to this tree (`chrome.processes` is absent) | one renderer process's death retiring several clusters' instances at once, each `renderer-unresponsive` |
| A seeded document is loaded a second time | An extension cannot read the body of a response the browser received, so the zone loads the address the person's browser navigated to again (`navigationLoad` from `AST_ANALYZE`, `observed`, same-origin credentialed), and the engine's run of the page sends its subresource loads and boot requests again. A server sees each such request twice; an address that is valid once (an OAuth authorization response's `code`, RFC 6749 §4.1.2 "Authorization Response"; a bot-challenge token) answers the second load differently or revokes what the first obtained. No cache or opt-in removes the second send | a transport that hands the zone the browser's own responses: the `debugger` permission's DevTools Protocol (`Network.getResponseBody`), which reaches little beyond what `<all_urls>` with `scripting` already does and is shown by its banner while attached; or a browser of this project's own, whose networking is its own so every response is its to read, at the price of the person browsing in it. Either feeds the same zone and engine | a seeded document whose second load answers an error, a challenge or a logged-out page where the person's tab shows the app |

## Attack scenarios

| Scenario | Outcome |
|----------|---------|
| A compromised renderer reads stored cross-site data | mitigated: state is in IndexedDB at the extension origin, `chrome.storage` is undefined, and content scripts have no read path |
| A renderer sends a command type (`GET_STATE`, `SEND_REQUEST`, `CLEAR_TAB`, `EGRESS_POLICY`) | mitigated: the router reaches `handlePopupMessage` only on `sender.origin === EXTENSION_ORIGIN` |
| A renderer forges `sender.id` | not a threat: it already holds it; the router decides on `sender.origin` and `sender.url` |
| A renderer states a principal, or a localhost address, to defeat the SSRF check | mitigated: no principal-shaped field is on the wire; every principal comes from `_browserFacts(sender)` |
| A renderer seeds a cross-origin address to spend the person's session at a host it names | mitigated: `CONTENT_SEED` is admitted only at the origin of `_browserFacts.url`, and `navigationCarriesSession` attaches cookies only same-origin with the browser-stated principal |
| A bundle imports `http://127.0.0.1/…` or an intranet IP from a public page | mitigated: `_ipAddressSpace` on the requested and landed host, for every block in Local Network Access's table |
| A page on the person's network reaches the machine's loopback | mitigated: loopback is less public than local, so `_lessPublicThan` refuses it |
| A bundle fetches an intranet DNS name, or a public name resolving to loopback, from a public page | partially mitigated: the reply is unreadable unless that host grants the page's origin or `*` (`_corsCheck`); the request is still sent (see the private-network-by-name residual) |
| A bundle reads a cross-origin reply its browser would refuse it | mitigated: a `cors` reply needs Fetch §4.10's grant, a `no-cors` `fetch()` is opaque, and a `same-origin` request to another origin is a network error; the origin judged is the host's record of the page, never one the engine states |
| A bundle imports a cross-origin HTML or JSON endpoint as a chunk | mitigated: the import's destination is script-like, so CORB refuses a non-JavaScript body at any status |
| A sub-frame in a tab whose top is `http://localhost/` reaches the person's intranet | mitigated: the SSRF principal is the frame's own `sender.url`, never `sender.tab.url` |
| A localhost page's analysis lends its origin to a public page's fetch | mitigated: the principal is per call, never a global |
| A page sandboxes its own iframe to read the embedder's credentialed API | mitigated: the credentialed-read principal is the requesting frame's `MessageSender.origin`, opaque-unique, and an opaque origin is same-origin with nothing |
| A seeded page's server redirects the cookie-bearing document load to another origin | mitigated: the credentialed SOP reads the landed origin (`blocked-cors-credentialed:`), and `bridge.js` refuses to seat a cross-origin response (`cross-origin-redirect:`) |
| The analyzer's own credentialed GET ends the person's session or destroys a resource | mitigated as a floor: a credentialed unsafe method is only the page's own act on its unforced run, and `_destructiveToken` refuses a listed path token before the request and before each redirect hop is sent, for any credentialed request that is not `observed`; an unmatched path is not thereby safe |
| A compromised renderer forges an operator's reply | not a threat: an operator send is the offscreen document's own fetch and never passes through the renderer |
| A compromised extension page sends as an observed frame | residual: the operator tier trusts every extension document, which can also state any `Origin` and `Referer`; the pages' Trusted Types policy and CSP bound it |
| A compromised renderer drives the socket, port or window send relays | not a threat: it cannot reach them, and the channel is the page's own |
| An automatic caller in the trusted zone makes an operator send or widens an origin | mitigated: the operator tier `CHECK`s an extension-document sender and `PAGE_CONTEXT_USER_INITIATED`, and `AST_EGRESS_POLICY` `CHECK`s the initiator; the automatic sweep is routed to `safeFetch` |
| A page widens its own origin for exploration | mitigated: `EGRESS_POLICY` is on the command surface the router gates on the extension origin |
| A grant for one origin fires requests at another | mitigated: the table is keyed by the serialized tuple origin and compared with the request URL's own `.origin` |
| A request arrives before the person's grants are restored | mitigated: `safeFetch` awaits the restore registered with `safeFetchEgressStating` |
| A grant from the single-switch control covers signals that did not exist when it was made | mitigated: the restore drops it and names it; an unnamed signal is not permitted |
| An uncredentialed request carries the person's authority in its address | partially mitigated: `url-authority=present` needs its own permission; a miss reads `unknown` |
| An address computed from a credentialed reply is fetched uncredentialed | not mitigated: `lineage` reads `unknown` for every request |
| A document of another origin posts the marker it read to the attacker page, or a document other than the armed attacker page relays one | mitigated: `_recordProbeHit` records it `attributed: false` with its reason |
| The delivered page posts the marker itself | residual, irreducible by this mechanism |
| A compromised renderer reaches `chrome.tabs.*` or `chrome.scripting` through the service worker | mitigated: the service worker serves only the extension origin and pins `__rpc` to `OFFSCREEN_HREF` by equality |
| A hole in that `__rpc` gate arms the live-verify injector in one of the person's tabs | mitigated: `scripting.exec` injects only into a tab `attackerPage.open` opened, a `CHECK` on the worker's record; no injector runs in a delivered document |
| A sandboxed extension page impersonates a trusted extension document | mitigated: its origin is `"null"`, which fails every document→document check |
| The bundle escapes the WASM sandbox into its host realm | out of model; the realm is `renderer.html` at a unique opaque origin with no `chrome.*`, no principal, no `connect-src`, no `SharedArrayBuffer` and a 100 µs clock, reachable to the trusted zone only through validated `content.mojom.Renderer` records. See the residual on channels CSP does not govern |
| A second instance is provisioned for an agent cluster that already has one | mitigated: `registerRenderer` refuses it with a `CHECK` in dev and release |
| Injected markup in the popup runs script or exfiltrates | mitigated: the popup parses no page-derived markup (Trusted Types with no policy throws at every HTML sink), and its CSP refuses inline script and off-origin images, styles and forms; spoofed text or an http(s) link remains possible |
