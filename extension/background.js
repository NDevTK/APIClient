// background.js — STATELESS service worker. The learning brain (globalStore,
// discovery, AST merge, request log, popup handlers) lives in the OFFSCREEN
// document (offscreen-brain.js, loaded by ast-worker.html) where it has a stable
// lifetime + IndexedDB. The SW holds NO state — it is evicted freely. Its only
// jobs:
//   1. own the offscreen document's lifecycle (create it; wake it on startup),
//   2. forward browser events the offscreen can't observe (tab removal, the webRequest events of a document's
//      fetch() and XMLHttpRequest traffic, and a live-verify document's other requests) to the brain,
//   3. perform privileged chrome.tabs.* calls the offscreen can't, as RPC, and own the live-verify attacker
//      tab: it opens the address the offscreen judged and keeps, in memory only, which tabs it opened for it,
//   4. relay the webRequest events of the offscreen document's own sends, which it makes (lib/wire.js) and
//      cannot observe (wire-events.js).
// The popup talks to the brain directly over chrome.runtime.sendMessage (a
// broadcast reaches the offscreen); the SW stays out of those messages.

importScripts("check.js", "worker-seal.js", "speak-as-rule.js", "wire-events.js");

const EXT_ORIGIN = "chrome-extension://" + chrome.runtime.id;
const OFFSCREEN_URL = "ast-worker.html";
/* THE OFFSCREEN DOCUMENT'S ADDRESS, ASKED OF THE API THAT OWNS IT rather than concatenated here.
   `chrome.runtime.getURL()` is documented as the conversion of a packaged resource's relative path to its
   fully-qualified URL, and `MessageSender.url` is documented as "the URL of the page or frame that opened
   the connection" — so these are the same string from the same authority, and the __rpc pin below can be an
   EQUALITY. It was a `startsWith` of a hand-built `EXT_ORIGIN + "/" + OFFSCREEN_URL`, which is a prefix
   standing where an identity belongs: every future packaged page whose name merely BEGINS with this one's
   would inherit the most privileged surface this extension has (chrome.tabs.*, chrome.scripting in the MAIN
   world of any tab), and nothing about adding such a file would say so. */
const OFFSCREEN_HREF = chrome.runtime.getURL(OFFSCREEN_URL);
/* The offscreen document admits a browser event only from this script's URL (offscreen-brain.js's
   SERVICE_WORKER_HREF), which it cannot read off the manifest itself. */
DCHECK(self.location.href === chrome.runtime.getURL("background.js"),
       "the service worker runs as " + self.location.href + ", and offscreen-brain.js's SERVICE_WORKER_HREF " +
       "names background.js, so every __evt this worker sends would be refused");

// ─── Offscreen lifecycle ──────────────────────────────────────────────────────
/* The offscreen document is the zone's brain, and it exists whenever this worker runs: the worker creates it
   at its own start. runtime.onInstalled and onStartup do not fire on every browser start (measured in
   Chrome 155: a worker started with neither, and no document came up), and content scripts message the
   brain directly, so nothing else would create it. Checks and creations run one at a time, so two
   callers never both create. */
let _offscreenChain = Promise.resolve();
function ensureOffscreen() {
  const next = _offscreenChain.then(async () => {
    const existing = await chrome.runtime.getContexts({ contextTypes: ["OFFSCREEN_DOCUMENT"] });
    if (existing.length > 0) return;
    await chrome.offscreen.createDocument({
      url: OFFSCREEN_URL,
      reasons: ["WORKERS"],
      justification: "API discovery + JavaScript analysis brain (IndexedDB + Web Worker)",
    });
  });
  // The next check waits for this one either way; this one's failure reaches its own caller through `next`.
  _offscreenChain = next.then(() => undefined, () => undefined);
  return next;
}
ensureOffscreen().catch((e) => console.error("[bg] the offscreen document could not be created:", e && e.message || e));

// Forward a message to the offscreen brain, ensuring it exists first.
function toBrain(m) {
  ensureOffscreen()
    .then(() => chrome.runtime.sendMessage(m).catch((e) => {
      // The brain isn't listening (race during offscreen-document boot, or it
      // crashed). The dispatch silently failing leaves the SW thinking the
      // message was delivered. Surface the message type + error so a lost
      // event (NAV, TAB_REMOVED, content-shipped script) is diagnosable.
      console.debug("[bg:toBrain] sendMessage failed type=%s: %s", m && m.type, e && e.message || e);
    }))
    .catch((e) => console.warn("[bg:toBrain] ensureOffscreen failed type=%s: %s", m && m.type, e && e.message || e));
}

// ─── Browser events the offscreen can't observe → forward to the brain ────────
// Tab-close, which frees per-tab transient state and is carried by no document message, and the commits of
// documents a live-verify attacker tab made (below). Other navigation is not forwarded: the brain prioritizes
// by each document's own CONTENT_SEED arrival, not a tab-level main-frame guess.
chrome.tabs.onRemoved.addListener((tabId) => {
  _attackerTabs.delete(tabId);
  _attackerOpened.delete(tabId);
  toBrain({ __evt: "TAB_REMOVED", tabId: tabId });
});
/* The live-verify delivery's witness is the browser's commit of a document a live-verify attacker tab made: the
   top-level document of a tab it opened (webNavigation's onCreatedNavigationTarget names the opener), or a frame
   of the attacker tab itself. Only those commits are relayed, with the browser's url and documentId, so nothing
   runs in the delivered document for it. `_attackerOpened` maps each such tab to the attacker tab that opened
   it, in this worker's memory as `_attackerTabs` is. */
const _attackerOpened = new Map();
chrome.webNavigation.onCreatedNavigationTarget.addListener((d) => {
  if (_attackerTabs.has(d.sourceTabId)) _attackerOpened.set(d.tabId, d.sourceTabId);
});
chrome.webNavigation.onCommitted.addListener((d) => {
  const opener = d.frameId === 0 ? _attackerOpened.get(d.tabId) : _attackerTabs.has(d.tabId) ? d.tabId : undefined;
  if (opener === undefined) return;
  toBrain({ __evt: "DELIVERY_COMMITTED", ev: { ev: "onCommitted", tabId: d.tabId, frameId: d.frameId,
                                               documentId: d.documentId, url: d.url, attackerTabId: opener } });
});

/* The webRequest events of a document's fetch() and XMLHttpRequest traffic (type `xmlhttprequest`), relayed one
   by one to lib/web-request.js. An event with no tab or no documentId is not a document's request (the
   offscreen's own safeFetch, another service worker), and is not relayed. The relays run through one chain, so
   the offscreen receives them in the browser's order, which lib/web-request.js's ordinals rest on. Request body
   bytes cross as base64, since chrome.runtime messages do not carry an ArrayBuffer. */
const _WR_FILTER = { urls: ["<all_urls>"], types: ["xmlhttprequest"] };
let _wrChain = Promise.resolve();
function _wrB64(buf) {
  const u = new Uint8Array(buf);
  let bin = "";
  for (let i = 0; i < u.length; i += 8192) bin += String.fromCharCode.apply(null, u.subarray(i, i + 8192));
  return btoa(bin);
}
function _wrRelay(name) {
  return (d) => {
    if (d.tabId < 0 || !d.documentId) return;
    const ev = { ev: name, requestId: d.requestId, documentId: d.documentId, tabId: d.tabId, frameId: d.frameId,
                 type: d.type, url: d.url, method: d.method };
    if (d.requestBody) {
      ev.requestBody = d.requestBody.raw
        ? { raw: d.requestBody.raw.map((p) => (p.bytes ? { b64: _wrB64(p.bytes) } : { file: p.file })) }
        : d.requestBody.formData ? { formData: d.requestBody.formData } : { error: d.requestBody.error };
    }
    for (const k of ["requestHeaders", "responseHeaders", "statusCode", "statusLine", "redirectUrl", "error"])
      if (d[k] !== undefined) ev[k] = d[k];
    const m = { __evt: "WEB_REQUEST", ev };
    _wrChain = _wrChain.then(() => ensureOffscreen()).then(() => chrome.runtime.sendMessage(m)).catch((e) =>
      console.warn("[bg:webRequest] relay failed for %s %s: %s", name, d.url, e && e.message || e));
  };
}
chrome.webRequest.onBeforeRequest.addListener(_wrRelay("onBeforeRequest"), _WR_FILTER, ["requestBody"]);
chrome.webRequest.onSendHeaders.addListener(_wrRelay("onSendHeaders"), _WR_FILTER, ["requestHeaders", "extraHeaders"]);
chrome.webRequest.onHeadersReceived.addListener(_wrRelay("onHeadersReceived"), _WR_FILTER,
                                                ["responseHeaders", "extraHeaders"]);
chrome.webRequest.onBeforeRedirect.addListener(_wrRelay("onBeforeRedirect"), _WR_FILTER, ["responseHeaders"]);
chrome.webRequest.onCompleted.addListener(_wrRelay("onCompleted"), _WR_FILTER, ["responseHeaders"]);
chrome.webRequest.onErrorOccurred.addListener(_wrRelay("onErrorOccurred"), _WR_FILTER);
/* A request-class finding's witness through every other door (an image, a script, a beacon, a WebSocket, an
   EventSource): the onBeforeRequest of a subresource request made by a document a live-verify attacker tab made
   (a tab it opened, or a frame of its own), relayed through the chain above with the browser's documentId, so the
   brain attributes it by document exactly as it attributes a fetch(). fetch() and XMLHttpRequest traffic arrives
   by the relay above, and a navigation names no document of its own in onBeforeRequest. webRequest only
   observes, and no other tab's traffic leaves here. */
const _PROBE_RELAYED_ELSEWHERE = new Set(["xmlhttprequest", "main_frame", "sub_frame"]);
chrome.webRequest.onBeforeRequest.addListener((d) => {
  if (d.tabId < 0 || !d.documentId || _PROBE_RELAYED_ELSEWHERE.has(d.type)) return;
  if (!(_attackerOpened.has(d.tabId) || (_attackerTabs.has(d.tabId) && d.frameId !== 0))) return;
  const m = { __evt: "PROBE_REQUEST", ev: { ev: "onBeforeRequest", requestId: d.requestId, documentId: d.documentId,
                                            tabId: d.tabId, frameId: d.frameId, type: d.type, url: d.url,
                                            method: d.method } };
  _wrChain = _wrChain.then(() => ensureOffscreen()).then(() => chrome.runtime.sendMessage(m)).catch((e) =>
    console.warn("[bg:webRequest] probe relay failed for %s: %s", d.url, e && e.message || e));
}, { urls: ["<all_urls>"] });

// ─── Privileged chrome.* RPC for the offscreen brain ──────────────────────────
// The brain runs in a document and can't call chrome.tabs.*; it sends a {__rpc} message and the SW performs
// the call. chrome.scripting.executeScript injects a FUNCTION, which can't cross a message boundary, so the
// live-verify injector lives here and the brain selects it by name, passing only serializable args. The
// table holds exactly the injectors something calls: every entry is MAIN-world execution in a tab the
// offscreen names, so an entry with no caller is privilege held open for nothing.
// The attacker document is a real registrable origin the trusted zone opens as an ordinary tab, with the
// payload evaluated there rather than served from there, so nothing is hosted and `event.origin` reads that
// document's own address.
// WHICH WORLD EACH HALF RUNS IN IS MEASURED AND NOT CHOSEN. In real Chrome at `https://example.com`, with an
// invented-capability control beside each reading: the ISOLATED world reports `self.origin` as the document's
// and has `chrome.runtime.sendMessage`, and `new Function` THROWS there — `EvalError`, naming this EXTENSION's
// own `script-src`, which governs an isolated world and carries no `unsafe-eval`. The MAIN world evaluates
// fine (the page's CSP governs, and this one has none) and has no `chrome.runtime` at all. So the two
// capabilities the delivery needs are in two different worlds, and the split below is forced rather than
// preferred: the MAIN world evaluates and dispatches a CustomEvent, and content.js's ISOLATED world relays it,
// a `document` event rather than a `window.postMessage` so no page handler sees a `message` event that was not
// the page's. The witness listens in the ISOLATED world for the one `message` the delivered page posts back.
/* The live-verify attacker document is an ordinary tab, opened at the address the offscreen named for the
   person's Verify act (offscreen-brain.js _attackerPageAddress: the attacker site the person configured, or a
   constant launcher), and the payload is evaluated in it rather than served from it. A page CSP without 'unsafe-eval' would refuse
   that, which the site's configuration check reports and `pocAttackerButton` reports as an EvalError. A message
   PoC's page is opened at the origin its acts post from, under the same site. */
/* The tabs `attackerPage.open` opened that are still open: the only tabs `scripting.exec` arms. It is this
   worker's memory, so an eviction empties it and an injection after one is refused, never widened. */
const _attackerTabs = new Set();
const _PROBE_INJECTORS = {
  /* The attacker document's Run button, in the MAIN world of a registrable origin. The person's click is the
     activation HTML §7.2.2.1 "Opening and closing windows" needs past a popup blocker. It evaluates `pocJs`, the
     engine's payload as `buildLiveDelivery` placed it, unaltered, so the thing run is the thing verified. The
     marker rides inside the payload, which posts it back to this window (`pocAttackerWitness`); this document
     is an untrusted third-party page, so what it states is page-claimed and the trusted zone decides delivery
     from the browser's commit. A second injection replaces the overlay, since a tab holds one live verify. An
     `EvalError` (an attacker origin whose CSP has no 'unsafe-eval') is reported as its own state, a policy
     refusal and not a delivery that failed to fire. */
  pocAttackerButton: (pocJs, marker) => {
    const ID = "__apiclient_poc_overlay";
    const prev = document.getElementById(ID);
    if (prev) prev.remove();
    const box = document.createElement("div");
    box.id = ID;
    box.setAttribute("style", "position:fixed;inset:auto 12px 12px auto;z-index:2147483647;max-width:420px;"
      + "background:#0d1117;color:#c9d1d9;border:1px solid #30363d;border-radius:8px;padding:10px 12px;"
      + "font:12px/1.45 -apple-system,'Segoe UI',sans-serif;box-shadow:0 6px 24px rgba(0,0,0,.5)");
    const hdr = document.createElement("div");
    hdr.setAttribute("style", "font-size:10px;text-transform:uppercase;letter-spacing:.4px;color:#8b949e;margin-bottom:6px");
    hdr.textContent = "attacker page — live verify (" + String(self.origin) + ")";
    const btn = document.createElement("button");
    btn.setAttribute("style", "background:#238636;color:#fff;border:0;border-radius:4px;padding:5px 12px;"
      + "font-size:12px;cursor:pointer");
    btn.textContent = "\u25B6 Run PoC";
    const status = document.createElement("span");
    status.setAttribute("style", "margin-left:8px;font-size:11px;color:#8b949e");
    status.textContent = "your click is the user gesture window.open needs";
    const row = document.createElement("div");
    row.appendChild(btn); row.appendChild(status);
    box.appendChild(hdr); box.appendChild(row);
    (document.body || document.documentElement).appendChild(box);
    btn.addEventListener("click", () => {
      btn.disabled = true;
      status.textContent = "running\u2026";
      let threw = null, errName = null, opened;
      try { opened = (0, eval)(pocJs); }
      catch (err) { threw = (err && err.message) || String(err); errName = (err && err.name) || null; }
      /* READ BY IDENTITY ONLY. A successful open answers a CROSS-ORIGIN WindowProxy whose members are
         HTML §7.2.1 "Security infrastructure for Window, WindowProxy, and Location objects"' fixed
         cross-origin list and whose anything-else is a SecurityError, so touching it would throw here and
         report a delivery that happened as one that broke. `undefined` is not a shape the window open steps
         return: it is this function's statement that the payload it was handed is no longer a single
         expression whose value says anything. */
      const handle = opened === undefined ? "none" : opened === null ? "null" : "window";
      status.textContent = threw === null
        ? "delivery ran \u2014 the extension's panel reports whether a document received it"
        : "the delivery threw before it completed: " + threw;
      document.dispatchEvent(new CustomEvent("__uasr_poc_ran", { detail: {
        marker: marker, ran: threw === null, error: threw, errorName: errName,
        handle: handle, attackerOrigin: String(self.origin),
      } }));
    });
    return { armed: true, attackerOrigin: String(self.origin) };
  },
  /* The firing witness, in this attacker document's ISOLATED world: the payload, when it runs in the delivered
     document, posts the witness marker, a Number (solver/solve.h), to the window that opened or embeds it, which
     is this one, and HTML §9.3.3 "Posting messages" stamps the event with the poster's origin. A trusted
     `message` event whose data is the marker is relayed as PROBE_HIT under the session's id with that origin; the
     page's own script can dispatch a MessageEvent, but not a trusted one. Nothing runs in the delivered document
     for it. */
  pocAttackerWitness: (session, marker) => {
    if (self.__apiclientWitness) removeEventListener("message", self.__apiclientWitness);
    self.__apiclientWitness = (e) => {
      if (!e.isTrusted || e.data !== Number(marker)) return;
      chrome.runtime.sendMessage({ type: "PROBE_HIT", hit: { id: session, origin: String(e.origin) } });
    };
    addEventListener("message", self.__apiclientWitness);
    return { armed: true };
  },
  /* The PoC's `open` act, on the attacker page that made the first delivery: a button whose click (the victim's,
     which is the transient activation HTML §7.3.1.7 "Navigable target names"' rules for choosing a navigable
     need past a popup blocker, and consume) opens the exact delivered address again in a new window, as the
     first delivery's `window.open(address, "_blank")` did. The browser's commit of the document it makes is
     the delivery's evidence (offscreen _recordProbeDelivery); the handle is kept as the window later posts go
     to, and is not read. */
  pocAttackerOpen: (address) => {
    const box = document.getElementById("__apiclient_poc_overlay");
    if (!box) return { armed: false };
    const btn = document.createElement("button");
    btn.dataset.act = "open";
    btn.setAttribute("style", "margin-top:6px;background:#1f6feb;color:#fff;border:0;border-radius:4px;"
      + "padding:5px 12px;font-size:12px;cursor:pointer");
    btn.textContent = "\u25B6 Open the page again";
    box.appendChild(btn);
    btn.addEventListener("click", () => {
      btn.disabled = true;
      self.__apiclientVictim = window.open(address, "_blank");
    }, { once: true });
    return { armed: true };
  },
  /* One post of the engine's attack due after the person's `after`-th step (offscreen _armRun): a button whose
     click posts `data`, the engine's bytes, to the victim window the attacker page made last, naming the victim's
     origin `target` as the target origin (HTML §9.3.3 "Posting messages"). */
  pocAttackerPost: (data, target, after) => {
    const box = document.getElementById("__apiclient_poc_overlay");
    if (!box) return { armed: false };
    const btn = document.createElement("button");
    btn.dataset.act = "post";
    btn.dataset.after = String(after);
    btn.setAttribute("style", "margin-top:6px;margin-left:6px;background:#8957e5;color:#fff;border:0;"
      + "border-radius:4px;padding:5px 12px;font-size:12px;cursor:pointer");
    btn.textContent = "\u25B6 Post the message due after step " + after;
    box.appendChild(btn);
    btn.addEventListener("click", () => {
      btn.disabled = true;
      self.__apiclientVictim.postMessage(data, target);
    }, { once: true });
    return { armed: true };
  },
};
/* The world each injector runs in: every one runs in an attacker tab, and none in a document it delivers to. */
const _PROBE_INJECTOR_WORLD = { pocAttackerButton: "MAIN", pocAttackerWitness: "ISOLATED", pocAttackerOpen: "MAIN",
                                pocAttackerPost: "MAIN" };

/* One cookie RFC 6265bis §5.7 kept, written to the person's default jar: {refused: null} once written (or, for
   an expiry already past, once the cookie it replaces is evicted), or {refused: the browser's reason}. */
const _COOKIE_SET_KEYS = ["url", "name", "value", "path", "secure", "httpOnly", "sameSite", "domain",
                          "expirationDate", "partitionKey"];
async function _cookiesSet(d) {
  CHECK(!!d && Object.keys(d).every((k) => _COOKIE_SET_KEYS.indexOf(k) >= 0) && /^https?:/.test(d.url) &&
        typeof d.name === "string" && typeof d.value === "string" && typeof d.path === "string" &&
        d.path[0] === "/" && typeof d.secure === "boolean" && typeof d.httpOnly === "boolean" &&
        ["strict", "lax", "no_restriction", "unspecified"].indexOf(d.sameSite) >= 0 &&
        (d.domain === undefined || typeof d.domain === "string") &&
        (d.expirationDate === undefined || typeof d.expirationDate === "number") &&
        (d.partitionKey === undefined || (typeof d.partitionKey.topLevelSite === "string" &&
                                          typeof d.partitionKey.hasCrossSiteAncestor === "boolean")),
        "cookies.set was asked for a cookie lib/cookie-store.js's storage model did not shape — it states every " +
        "field chrome.cookies.set reads, and the store is the person's default one");
  try { await chrome.cookies.set(d); return { refused: null }; }
  catch (e) { return { refused: String((e && e.message) || e) }; }
}

/* net::registry_controlled_domains::GetDomainAndRegistry(host, INCLUDE_PRIVATE_REGISTRIES), on which Chrome's
   cookie jar and SchemefulSite are built, from chrome.publicSuffix. getDomain composes it from the same call
   (extensions/renderer/api/public_suffix_util.cc, Chrome 155), with three answers GetDomainAndRegistry does
   not give, each null here: an IP literal, a host that is itself a known suffix (a wildcard rule's parent
   included), and a single-label unknown host, which allowUnknownSuffix answers with the host itself. */
function _registrableDomain(host) {
  const ps = chrome.publicSuffix;
  if (ps.getKnownSuffix(host) === host) return null;
  const d = ps.getDomain(host, { allowUnknownSuffix: true });
  if (d === null || (d === host && host.indexOf(".") < 0)) return null;
  return d;
}

/* `site.registrableDomains`: each host's registrable domain or null, and the browser's full version they are
   Chrome's for, which the zone keys its memo by (the user agent string carries only the major version). */
async function _siteRegistrableDomains(hosts) {
  CHECK(Array.isArray(hosts) && hosts.every((h) => typeof h === "string"),
        "site.registrableDomains was asked for something that is not a list of hosts");
  CHECK(typeof chrome.publicSuffix === "object", "chrome.publicSuffix is absent — it exists from Chrome 153, " +
        "which manifest.json's minimum_chrome_version states");
  const { uaFullVersion } = await navigator.userAgentData.getHighEntropyValues(["uaFullVersion"]);
  CHECK(typeof uaFullVersion === "string" && uaFullVersion !== "",
        "the service worker's user agent data names no full browser version");
  const domains = {};
  for (const h of hosts) domains[h] = _registrableDomain(h);
  return { version: uaFullVersion, domains };
}

async function _swRpc(msg) {
  const api = msg.api, args = msg.args || [];
  switch (api) {
    case "tabs.sendMessage": return chrome.tabs.sendMessage(...args);
    case "attackerPage.open": {
      /* The decision is the offscreen's (the person's act and the attacker site live there); this CHECK is
         defence in depth, holding the open to an https page with no userinfo, port or fragment. */
      const url = args[0] && args[0].url;
      const u = typeof url === "string" && URL.canParse(url) ? new URL(url) : null;
      CHECK(u !== null && u.href === url && u.protocol === "https:" && u.username === "" && u.password === "" &&
            u.port === "" && u.hash === "",
            "attackerPage.open was asked to open " + JSON.stringify(url) + ", which is not an https page address " +
            "with no userinfo, port or fragment");
      const tab = await chrome.tabs.create({ url, active: true });
      CHECK(!!tab && typeof tab.id === "number", "chrome.tabs.create answered no tab id for the attacker page");
      _attackerTabs.add(tab.id);
      return { id: tab.id, status: tab.status, url };
    }
    case "tabs.query": return chrome.tabs.query(...args);
    case "tabs.get": return chrome.tabs.get(...args);
    case "webNavigation.getAllFrames": return chrome.webNavigation.getAllFrames(...args);
    // The cookies a send that speaks as a document carries (lib/request-identity.js), and the ones its reply
    // stores (lib/cookie-store.js); the offscreen document is the only sender these arms serve.
    case "cookies.getAll": return chrome.cookies.getAll(...args);
    case "cookies.getPartitionKey": return chrome.cookies.getPartitionKey(...args);
    case "cookies.set": return _cookiesSet(args[0]);
    // The browser's registrable domains, which the zone's sites are (lib/site.js).
    case "site.registrableDomains": return _siteRegistrableDomains(args[0]);
    // The declarativeNetRequest rules the zone's sends speak as documents with (speak-as-rule.js).
    case "speakAs.update": return speakAsUpdate(args[0]);
    case "speakAs.clearFamily": return speakAsClearFamily();
    case "speakAs.installed": return speakAsInstalledIds();
    // chrome.storage.session.* RPC handlers removed — the brain no longer
    // mirrors request logs to session storage (the offscreen document's
    // stable lifetime makes the in-memory log authoritative). If a caller
    // accidentally still issues a storage.session.* RPC the unknown-api
    // throw below will surface it as a diagnostic — better than silently
    // doing nothing.
    // A network send is not an RPC arm: the offscreen document makes it
    // (lib/wire.js), and this worker relays its webRequest events (wire-events.js).
    // Exploit-probe injection: run a named, predefined injector (above) in the attacker tab, in the world the
    // injector names. Returns the per-frame InjectionResult array (its `.result` values are serializable).
    case "scripting.exec": {
      const o = args[0] || {};
      const fn = _PROBE_INJECTORS[o.op];
      if (!fn) throw new Error("unknown scripting op: " + o.op);
      CHECK(o.allFrames === undefined, "scripting.exec was asked for allFrames — it injects the top frame only, "
                                       + "and the one caller arms the attacker document, which is that frame");
      CHECK(_attackerTabs.has(o.tabId),
            "scripting.exec was asked to arm tab " + o.tabId + ", which is not a tab attackerPage.open opened and "
            + "that is still open — the injectors run only in the attacker page this worker created");
      const world = _PROBE_INJECTOR_WORLD[o.op];
      CHECK(world === "MAIN" || world === "ISOLATED", "the injector " + o.op + " names no world it runs in");
      const results = await chrome.scripting.executeScript({ target: { tabId: o.tabId }, world, func: fn,
                                                             args: o.args || [] });
      return (results || []).map((r) => ({ frameId: r && r.frameId, result: r ? r.result : undefined }));
    }
    default: throw new Error("unknown rpc api: " + api);
  }
}

chrome.runtime.onMessage.addListener((msg, sender, sendResponse) => {
  // The SW services EXTENSION-PAGE senders only (popup, offscreen). Our content
  // scripts message the offscreen brain DIRECTLY — chrome.runtime.sendMessage
  // broadcasts to every extension context, so the offscreen receives them with
  // the real, browser-verified sender (tab/frame/url). The SW never sees, relays,
  // or launders page data, so it can't turn a web renderer's message into a
  // trusted extension-origin one. onMessage only ever delivers from this
  // extension's own contexts (external senders go to onMessageExternal), so
  // sender.id is not a trust signal — sender.ORIGIN is (browser-set + unforgeable,
  // and "null" for a sandboxed extension page, which must NOT be trusted as one).
  // An exact origin match beats a URL prefix: chrome-extension://<id> is the origin,
  // while sender.url is the document URL (kept below only to PIN the offscreen doc).
  if (sender.id !== chrome.runtime.id) return;
  if (!msg || typeof msg !== "object") return;
  const fromExtPage = sender.origin === EXT_ORIGIN;
  if (!fromExtPage) return;   // content-script (web renderer) message: handled by the offscreen directly

  // Privileged chrome.* RPC — accepted ONLY from the offscreen brain. (The popup
  // is also extension-origin but never uses __rpc; pinning it to the offscreen
  // URL means even a popup-context compromise can't reach chrome.tabs.* /
  // chrome.scripting.exec / chrome.* fetch through this relay.)
  if (msg.__rpc) {
    if (sender.url === OFFSCREEN_HREF) {
      _swRpc(msg).then((r) => sendResponse({ ok: true, result: r }))
        .catch((e) => sendResponse({ ok: false, error: String((e && e.message) || e) }));
      return true;
    }
    return; // __rpc from a non-offscreen extension page: refuse
  }

  // Any other extension-page message (the popup's GET_STATE etc.) is handled by
  // the brain, which receives the same broadcast directly. The SW's only job is
  // to make sure the brain is alive to receive it.
  ensureOffscreen().catch((e) => {
    // The popup just asked the brain for state and we couldn't even WAKE the
    // offscreen document — the popup will time out waiting for the broadcast
    // reply. Surface so the boot gap is diagnosable; the popup user otherwise
    // sees "loading…" forever with no console signal.
    console.warn("[bg:onMessage] ensureOffscreen failed for popup request:", e && e.message || e);
  });
});
