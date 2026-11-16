// testing/live_verify_session.cjs — a whole live-verify session in real Chrome, read from what the shipped path
// writes: the offscreen session (EXPLOIT_PROBE_STATUS) and the popup's verdict.
//
// Each case runs in a browser of its own over a fresh profile: popup.html's Verify click (EXPLOIT_PROBE_START),
// the person's "Open the attacker page" click (EXPLOIT_PROBE_ARM), the attacker tab's Run button, the browser's
// commit of the delivered page, the payload's post of its marker to the attacker page, the witness's PROBE_HIT
// and the popup's poll. The extension performs no act in the delivered page and runs no code there. Where a
// case says so, THIS TEST stands in for the person and performs the PoC's listed steps in the delivered page
// through puppeteer's Input domain, as the person's own input; that automation is the test's and never the
// extension's. The page's sinks run only under trusted input. The verify button carries the probe
// renderSecurityPanel writes for a finding of that shape, built in popup.html, so no engine build is needed.
// The attacker site is attacker.test, served here over a run key only this run's profile accepts.
//   click           the sink runs under a trusted click; the test performs the step: FIRED
//   click-waiting   the same PoC, its step not performed: WAITING ON THE PoC'S STEPS, no hit
//   close           the sink runs under a close request; the test presses Escape: FIRED
//   type            a user-input delivery, the sink is the typed value; the test types the stated text: FIRED
//   no-acts         the sink fires at load and the PoC lists no step: FIRED unaided
//   invented        armed negative control, the step's element is invented, so the person finds none: WAITING
//   query           the payload is the whole query, fired at load: FIRED
//   query-gated     the payload is the query, behind the fragment gate `#dev` the attack places beside it: FIRED
//   query-ungated   negative control: the same page, an attack without the gate: no hit
//   query-keyed     the payload is the query's `q` tuple, which its serializer percent-encodes: FIRED
//   name            the payload is the window's name, which the attack's open step states: FIRED
//   referrer        the payload is the referrer, the attacker page's own address the open step states: FIRED
// Each probe carries the engine's `poc` and `attack` as solver/solve.c and solver/attack.c write them for the
// case's page: the payload holds the witness (solver/solve.h) with the marker the extension minted, read from its
// `prefs` store, and the address places it as the engine's reads answer it (URL §1.3's fragment and special-query
// sets, URL §5.2 for a tuple), so the bytes Chrome receives are the record's and the extension composes none.
// Exit status 0 is every expectation met.
//
//   node testing/live_verify_session.cjs [extension-dir] [case...]
"use strict";
const fs = require("fs"), os = require("os"), path = require("path"), http = require("http"), https = require("https");
const tls = require("tls"), { execSync } = require("child_process");
const { launchChrome } = require("./harness.js");

const EXT = path.resolve(process.argv[2] || path.join(__dirname, "..", "extension"));
const SITE = "attacker.test";
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const PAGES = {
  "/click.html": `<button id=go style="position:absolute;left:40px;top:40px;width:120px;height:40px">go</button><div id=out></div>
<script>go.addEventListener("click",(e)=>{ if(!e.isTrusted) return; out.innerHTML=decodeURIComponent(location.hash.slice(1)); });</script>`,
  "/close.html": `<dialog id=d>modal</dialog><div id=out></div>
<script>d.showModal(); d.addEventListener("cancel",(e)=>{ if(!e.isTrusted) return; out.innerHTML=decodeURIComponent(location.hash.slice(1)); });</script>`,
  "/type.html": `<input id=q style="position:absolute;left:40px;top:40px"><div id=out style="position:absolute;top:100px"></div>
<script>q.addEventListener("input",(e)=>{ if(!e.isTrusted) return; out.innerHTML=q.value; });</script>`,
  "/load.html": `<button id=go>go</button><div id=out></div><script>out.innerHTML=decodeURIComponent(location.hash.slice(1));</script>`,
  "/query.html": `<div id=out></div><script>out.innerHTML=decodeURIComponent(location.search.slice(1));</script>`,
  "/gate.html": `<div id=out></div><script>if(location.hash==="#dev") out.innerHTML=decodeURIComponent(location.search.slice(1));</script>`,
  "/keyed.html": `<div id=out></div><script>out.innerHTML=new URLSearchParams(location.search).get("q");</script>`,
  "/name.html": `<div id=out></div><script>out.innerHTML=window.name;</script>`,
  "/referrer.html": `<div id=out></div><script>var r=document.referrer;out.innerHTML=decodeURIComponent(r.slice(r.indexOf("/",8)+1));</script>`,
};
/* The engine's payload under the extension's witness marker, and its bytes at each component (deliver_value's
   encode sets): the witness holds none of the fragment or special-query sets' code points. */
const witnessOf = (marker) => "void(top.opener||top).postMessage(" + marker + ",String.fromCharCode(42))";
const payloadOf = (marker) => "<img src=x onerror=" + witnessOf(marker) + ">";
const tails = (marker) => ({
  FRAG: "#%3Cimg%20src=x%20onerror=" + witnessOf(marker) + "%3E",
  QUERY: "?%3Cimg%20src=x%20onerror=" + witnessOf(marker) + "%3E",
  KEYED: "?" + new URLSearchParams({ q: payloadOf(marker) }).toString(),
  /* The attacker page's path as the engine delivers a referrer (document_metadata.c's encode set). */
  REFERRER: "%3Cimg%20src=x%20onerror=" + witnessOf(marker).replace(/\|/g, "%7C") + "%3E",
});
const FIRED = /^verify-result verify-hit \| FIRED IN THE DELIVERED DOCUMENT/;
const WAITING = /^verify-result verify-wait \| WAITING ON THE PoC'S STEPS/;
const hit = (st) => st.hits.length > 0 && st.hits.every((h) => h.attributed === true && typeof h.postedOrigin === "string");
const CLICK = { page: "/click.html", delivery: "address", deliveryPrefix: "#", tail: "FRAG",
                acts: [{ kind: "click", target: "#go", type: "click" }] };
const CASES = {
  click: Object.assign({ perform: true, expect: (st, v) => FIRED.test(v) && hit(st) }, CLICK),
  "click-waiting": Object.assign({ perform: false, expect: (st, v) => WAITING.test(v) && st.hits.length === 0 }, CLICK),
  close: { page: "/close.html", delivery: "address", deliveryPrefix: "#", tail: "FRAG", perform: true,
           acts: [{ kind: "close-request", target: "document", type: "close-request" }],
           expect: (st, v) => FIRED.test(v) && hit(st) },
  type: { page: "/type.html", delivery: "user-input", tail: null, perform: true, acts: [{ kind: "input", target: "#q", type: "input" }],
          expect: (st, v) => FIRED.test(v) && hit(st) && st.typed.text.includes(".postMessage(") },
  "no-acts": { page: "/load.html", delivery: "address", deliveryPrefix: "#", tail: "FRAG", perform: false,
               expect: (st, v) => FIRED.test(v) && hit(st) && st.acts === null },
  invented: { page: "/click.html", delivery: "address", deliveryPrefix: "#", tail: "FRAG", perform: true,
              acts: [{ kind: "click", target: "#invented", type: "click" }],
              expect: (st, v, done) => WAITING.test(v) && st.hits.length === 0 && done[0] === "no element #invented" },
  query: { page: "/query.html", delivery: "address", deliveryPrefix: "?", tail: "QUERY", perform: false,
           expect: (st, v) => FIRED.test(v) && hit(st) },
  "query-gated": { page: "/gate.html", delivery: "address", deliveryPrefix: "?", tail: "QUERY", suffix: "#dev", perform: false,
                   pinnedSources: [{ source: "location.hash", equals: "#dev", delivery: "address", deliveryPrefix: "#" }],
                   expect: (st, v) => FIRED.test(v) && hit(st) && st.delivered.url.endsWith("#dev") },
  "query-ungated": { page: "/gate.html", delivery: "address", deliveryPrefix: "?", tail: "QUERY", perform: false,
                     expect: (st, v) => !FIRED.test(v) && st.hits.length === 0 },
  "query-keyed": { page: "/keyed.html", delivery: "address", deliveryPrefix: "?", deliveryKey: "q", tail: "KEYED",
                   perform: false, expect: (st, v) => FIRED.test(v) && hit(st) },
  name: { page: "/name.html", delivery: "navigable-name", tail: null, named: true, perform: false,
          expect: (st, v) => FIRED.test(v) && hit(st) },
  referrer: { page: "/referrer.html", delivery: "referring-address", tail: null, referred: true, perform: false,
              expect: (st, v) => FIRED.test(v) && hit(st) },
};

/* The person's steps, performed by this test in the delivered page as the person's input, from the acts and
   typed text the session states. Answers what each step did. */
async function performSteps(page, st) {
  const done = [];
  for (let i = 0; i < st.acts.length; i++) {
    const a = st.acts[i];
    if (a.kind === "close-request") { await page.keyboard.press("Escape"); done.push("Escape"); continue; }
    if (!(await page.$(a.target))) { done.push("no element " + a.target); continue; }
    if (a.kind === "click") { await page.click(a.target); done.push("clicked " + a.target); continue; }
    if (a.kind === "input" && st.typed && st.typed.act === i) {
      await page.click(a.target);
      await page.keyboard.type(st.typed.text);
      done.push("typed into " + a.target);
      continue;
    }
    throw new Error("this test has no stand-in for the step " + JSON.stringify(a));
  }
  return done;
}

/* The attacker site's server: every name under it answers one page over a certificate minted for the name the
   client indicates, all over one run key. */
async function attackerSite(dir) {
  const key = path.join(dir, "key.pem");
  execSync(`openssl genpkey -algorithm EC -pkeyopt ec_paramgen_curve:P-256 -out ${JSON.stringify(key)}`, { stdio: "ignore" });
  const spki = execSync(`openssl pkey -in ${JSON.stringify(key)} -pubout -outform der | openssl dgst -sha256 -binary | ` +
                        `openssl enc -base64`).toString().trim();
  const certFor = (n) => execSync(`openssl req -x509 -new -key ${JSON.stringify(key)} -days 1 -subj "/CN=${n}" ` +
                                  `-addext "subjectAltName=DNS:${n}"`).toString();
  const pem = fs.readFileSync(key), ctxs = new Map();
  const ctxFor = (n) => { if (!ctxs.has(n)) ctxs.set(n, tls.createSecureContext({ key: pem, cert: certFor(n) })); return ctxs.get(n); };
  const server = https.createServer({ key: pem, cert: certFor(SITE),
                                      SNICallback: (n, cb) => cb(null, ctxFor(n === SITE || n.endsWith("." + SITE) ? n : SITE)) },
    (q, r) => { r.writeHead(200, { "content-type": "text/html; charset=utf-8", "cache-control": "no-store" });
                r.end("<!doctype html><title>attacker</title><p>attacker page"); });
  await new Promise((r) => server.listen(0, "127.0.0.1", r));
  return { server, spki };
}

async function runCase(name) {
  const c = CASES[name];
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "live-verify-session-"));
  const att = await attackerSite(dir);
  const vic = http.createServer((q, r) => {
    const body = PAGES[q.url.split(/[?#]/)[0]];
    r.writeHead(body ? 200 : 404, { "content-type": "text/html; charset=utf-8" });
    r.end(body ? "<!doctype html><title>victim</title>" + body : "not found");
  });
  await new Promise((r) => vic.listen(0, "127.0.0.1", r));
  const base = "http://127.0.0.1:" + vic.address().port, ap = att.server.address().port;
  const browser = await launchChrome({ headless: false, userDataDir: path.join(dir, "profile"), defaultViewport: null,
    protocolTimeout: 120000,
    args: ["--headless=new", "--no-sandbox", "--no-proxy-server", `--disable-extensions-except=${EXT}`, `--load-extension=${EXT}`,
           `--host-resolver-rules=MAP *.${SITE} 127.0.0.1:${ap}, MAP ${SITE} 127.0.0.1:${ap}`,
           `--ignore-certificate-errors-spki-list=${att.spki}`] });
  try {
    const sw = await browser.waitForTarget((t) => t.type() === "service_worker" && t.url().endsWith("/background.js"),
                                           { timeout: 20000 });
    const popup = await browser.newPage();
    await popup.goto(`chrome-extension://${new URL(sw.url()).host}/popup.html`);
    await popup.waitForFunction(() => typeof _handleVerify === "function", { timeout: 20000 });
    const send = (m) => popup.evaluate((m) => new Promise((r) => chrome.runtime.sendMessage(m, r)), m);
    let site = null;
    for (let i = 0; i < 40 && !(site && site.record); i++) {
      site = await send({ type: "ATTACKER_SITE", initiator: "user-initiated", site: SITE });
      if (!(site && site.record)) await sleep(500);
    }
    if (!(site && site.record)) throw new Error("the attacker site was not taken: " + JSON.stringify(site));
    /* The marker the offscreen minted into its `prefs` store at load, read from the same origin's IndexedDB. */
    let marker = null;
    for (let i = 0; i < 40 && marker === null; i++) {
      marker = await popup.evaluate(() => new Promise((res, rej) => {
        const r = indexedDB.open("apiclient-frontier");
        r.onerror = () => rej(r.error);
        r.onsuccess = () => {
          const g = r.result.transaction("prefs").objectStore("prefs").get("witnessMarker");
          g.onsuccess = () => { r.result.close(); res(g.result === undefined ? null : g.result); };
          g.onerror = () => rej(g.error);
        };
      }));
      if (marker === null) await sleep(250);
    }
    if (!/^[1-9][0-9]{14}$/.test(String(marker))) throw new Error("no witness marker in the prefs store: " + marker);
    const probe = { poc: payloadOf(marker), source: c.named ? "window.name" : c.referred ? "{document.referrer}" : "{hash}", sinkName: "innerHTML", sourceUrl: base + c.page,
                    pageUrl: base + c.page, findingId: "live-verify-session-" + name, delivery: c.delivery,
                    attack: [{ step: "open", address: base + c.page + (c.tail ? tails(marker)[c.tail] : "") +
                                                (c.suffix || ""),
                               ...(c.named ? { name: payloadOf(marker) } : {}),
                               ...(c.referred ? { referrer: "https://" + SITE + "/" + tails(marker).REFERRER } : {}) }] };
    if (c.acts) probe.acts = c.acts;
    if (c.deliveryPrefix) probe.deliveryPrefix = c.deliveryPrefix;
    if (c.deliveryKey) probe.deliveryKey = c.deliveryKey;
    if (c.pinnedSources) probe.pinnedSources = c.pinnedSources;
    /* The session id is the START reply's, recorded as it passes; nothing else in the popup changes. */
    await popup.evaluate(() => {
      const orig = chrome.runtime.sendMessage.bind(chrome.runtime);
      chrome.runtime.sendMessage = (m, cb) => orig(m, (r) => {
        if (m && m.type === "EXPLOIT_PROBE_START" && r) window.__liveVerifySession = r.sessionId;
        if (cb) cb(r);
      });
    });
    await popup.evaluate((probe) => {
      const card = document.createElement("div"), btn = document.createElement("button"), res = document.createElement("div");
      card.className = "card"; btn.className = "verify-btn"; res.className = "verify-result";
      btn.textContent = "Verify in real Chrome";
      btn.dataset.probe = JSON.stringify(probe);
      btn.addEventListener("click", (ev) => { _handleVerify(ev.currentTarget); });
      card.append(btn, res);
      document.body.prepend(card);
    }, probe);
    await popup.click(".card .verify-btn");
    await popup.waitForFunction(() => document.querySelector(".card .verify-open-btn") !== null ||
                                      /^not deliverable/.test(document.querySelector(".card .verify-result").textContent),
                                { timeout: 20000 });
    const why = await popup.$eval(".card .verify-result", (e) => e.textContent);
    if (/^not deliverable/.test(why)) return { verdict: why, st: null, done: [], hooked: null };
    const attT = browser.waitForTarget((t) => t.type() === "page" && t.url().startsWith("https://" + SITE), { timeout: 30000 });
    await popup.click(".card .verify-open-btn");
    const attacker = await (await attT).page();
    await attacker.waitForSelector("#__apiclient_poc_overlay button", { timeout: 30000 });
    const vicT = browser.waitForTarget((t) => t.type() === "page" && t.url().startsWith(base), { timeout: 30000 });
    await attacker.click("#__apiclient_poc_overlay button");
    const victim = await (await vicT).page();
    await victim.waitForFunction(() => document.readyState === "complete", { timeout: 30000 });
    const sid = await popup.evaluate(() => window.__liveVerifySession);
    let st = null;
    for (let i = 0; i < 40 && !(st && st.delivered); i++) { await sleep(250); st = await send({ type: "EXPLOIT_PROBE_STATUS", sessionId: sid }); }
    const done = c.perform ? await performSteps(victim, st) : [];
    let verdict = "";
    for (let i = 0; i < 24 && !/verify-hit|verify-miss/.test(verdict); i++) {
      await sleep(500);
      verdict = await popup.$eval(".card .verify-result", (e) => e.className + " | " + e.textContent);
    }
    st = await send({ type: "EXPLOIT_PROBE_STATUS", sessionId: sid });
    /* No extension hook in the delivered page: its own world holds no witness function. */
    const hooked = await victim.evaluate(() => typeof window.apiclientsink);
    return { verdict, st, done, hooked };
  } finally {
    await browser.close();
    att.server.close();
    vic.close();
    fs.rmSync(dir, { recursive: true, force: true });
  }
}

(async () => {
  const names = process.argv.length > 3 ? process.argv.slice(3) : Object.keys(CASES);
  let bad = 0;
  for (const name of names) {
    if (!CASES[name]) throw new Error("no case " + name + "; the cases are " + Object.keys(CASES).join(", "));
    const { verdict, st, done, hooked } = await runCase(name);
    const ok = CASES[name].undeliverable ? CASES[name].expect(st, verdict, done)
      : !!st && !st.error && st.delivered !== null && hooked === "undefined" && CASES[name].expect(st, verdict, done);
    if (!ok) bad += 1;
    console.log(`${ok ? "ok  " : "FAIL"} ${name}: ${verdict.slice(0, 110)}`);
    console.log(`     the test as the person: ${JSON.stringify(done)}; hits ` +
                `${JSON.stringify(st && st.hits ? st.hits.map((h) => [h.attributed, h.postedOrigin, h.mismatch]) : st)}`);
  }
  console.log(`live_verify_session: ${bad === 0 ? "ok" : bad + " case(s) failed"}`);
  process.exit(bad === 0 ? 0 : 1);
})().catch((e) => { console.error("live_verify_session: FATAL", e); process.exit(2); });
