// testing/live_verify_session.cjs — a whole live-verify session in real Chrome, read from what the shipped path
// writes: the offscreen session (EXPLOIT_PROBE_STATUS) and the popup's verdict.
//
// Each case runs in a browser of its own over a fresh profile, on the extension's built engine. The test opens
// the victim page in a tab, so the extension seeds and analyses it as it would for the person, and waits for the
// finding the engine fires. The popup renders that finding's card from GET_STATE, and the test clicks its Verify
// (EXPLOIT_PROBE_START: the session mints its marker and fires the finding's recipe in an instance of its own),
// then the person's "Open the attacker page" click (EXPLOIT_PROBE_ARM), the attacker tab's Run button, the
// browser's commit of the delivered page, the payload's post of the session's marker to the attacker page, the
// witness's PROBE_HIT and the popup's poll. The extension performs no act in the delivered page and runs no code
// there. Where a case says so, THIS TEST stands in for the person and performs the PoC's listed steps in the
// delivered page through puppeteer's Input domain, as the person's own input; that automation is the test's and
// never the extension's. The attacker site is attacker.test, served here over a run key only this run's profile
// accepts.
//   click          the sink runs under a trusted click; the test performs the step: FIRED
//   click-waiting  the same PoC, its step not performed: WAITING ON THE PoC'S STEPS, no hit
//   close          the sink runs under a close request; the test presses Escape: FIRED
//   type           a user-input delivery, the sink is the typed value; the test types the stated text: FIRED
//   no-acts        the sink fires at load and the PoC lists no step: FIRED unaided
//   frame          the sink fires in a same-origin iframe's load handler once the frame stands at its address, so
//                  the re-fire answers the frame's document load from its recipe: FIRED unaided
//   two-sessions   the no-acts finding verified twice: both FIRED, under two markers, and a post of the first
//                  session's marker from the delivered page (the test standing in for a page that kept it) is
//                  no hit of the second
//   invented       invented negative control: a card naming a recipe digest no finding has: not deliverable, no hit
//   query          the payload is the whole query, fired at load: FIRED
//   query-keyed    the payload is the query's `q` tuple, which its serializer percent-encodes: FIRED
//   name           the payload is the window's name, which the attack's open step states: FIRED
//   referrer       the payload is the referrer, the attacker page's own address the open step states: FIRED
//   message        the payload is a message's data, which the attack's post step states and Run posts: FIRED
//   click-message  the message renders only after a trusted click; the test performs the click, then clicks the
//                  attacker page's button for the post due after that step: FIRED
//   request        a request-class finding: the page fetches the address its fragment names, and the hit is
//                  webRequest's record of the delivered document's request to the attacker site: FIRED
//   request-img, request-beacon, request-script, request-es
//                  the same through an image load, a beacon, a script load and an EventSource: FIRED, each hit
//                  of that webRequest type
//   script         an eval finding at the attacker's answer to a script request: the page loads a script from the
//                  address its fragment names, the attacker page hands the attacker site's server the PoC's serve
//                  act, and the program the server answers it with posts the marker: FIRED
//   reply          an innerHTML finding at the attacker's answer to a fetch: the page fetches the address its
//                  fragment names and writes a field of the JSON reply into markup, which the server's answer
//                  from the PoC's serve act breaks out of: FIRED
// A failing case prints the offscreen document's and the popup's console errors beside its verdict, and an abort of
// the verify's start ends its wait. Exit status 0 is every expectation met.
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
  "/frame.html": `<div id=out></div><iframe id=f src="/frame-inner.html"></iframe>
<script>f.onload=()=>{ if(f.contentDocument.URL.endsWith("/frame-inner.html")) out.innerHTML=decodeURIComponent(location.hash.slice(1)); };</script>`,
  "/frame-inner.html": `<p>inner</p>`,
  "/query.html": `<div id=out></div><script>out.innerHTML=decodeURIComponent(location.search.slice(1));</script>`,
  "/keyed.html": `<div id=out></div><script>out.innerHTML=new URLSearchParams(location.search).get("q");</script>`,
  "/name.html": `<div id=out></div><script>out.innerHTML=window.name;</script>`,
  "/referrer.html": `<div id=out></div><script>var r=document.referrer;out.innerHTML=decodeURIComponent(r.slice(r.indexOf("/",8)+1));</script>`,
  "/message.html": `<div id=out></div><script>addEventListener("message",(e)=>{ out.innerHTML=e.data; });</script>`,
  "/click-message.html": `<button id=go style="position:absolute;left:40px;top:40px;width:120px;height:40px">go</button><div id=out></div>
<script>var armed=false; go.addEventListener("click",(e)=>{ if(e.isTrusted) armed=true; });
addEventListener("message",(e)=>{ if(armed) out.innerHTML=e.data; });</script>`,
  "/request.html": `<div id=out></div><script>fetch(decodeURIComponent(location.hash.slice(1)));</script>`,
  "/request-img.html": `<div id=out></div><script>new Image().src = decodeURIComponent(location.hash.slice(1));</script>`,
  "/request-beacon.html": `<div id=out></div><script>navigator.sendBeacon(decodeURIComponent(location.hash.slice(1)));</script>`,
  "/request-script.html": `<div id=out></div><script>var s = document.createElement("script");
s.src = decodeURIComponent(location.hash.slice(1)); document.head.appendChild(s);</script>`,
  "/request-es.html": `<div id=out></div><script>new EventSource(decodeURIComponent(location.hash.slice(1)));</script>`,
  "/reply.html": `<div id=out></div><script>fetch(decodeURIComponent(location.hash.slice(1))).then((r) => r.json())
.then((j) => { out.innerHTML = j.msg; });</script>`,
};
const FIRED = /^verify-result verify-hit \| FIRED IN THE DELIVERED DOCUMENT/;
const WAITING = /^verify-result verify-wait \| WAITING ON THE PoC'S STEPS/;
const hit = (st) => st.hits.length > 0 && st.hits.every((h) => h.attributed === true && typeof h.postedOrigin === "string");
const CLICK = { page: "/click.html" };
const LOAD = { page: "/load.html", perform: false, expect: (st, v) => FIRED.test(v) && hit(st) && st.acts === null };
/* A request-class case: every hit is webRequest's record of the delivered document's request, of `type`. */
const REQUEST = (page, type) => ({ page, sink: "request", perform: false, expect: (st, v) => FIRED.test(v) && hit(st) &&
                                     st.hits.every((h) => !!h.request && h.request.type === type) });
const CASES = {
  click: Object.assign({ perform: true, expect: (st, v) => FIRED.test(v) && hit(st) }, CLICK),
  "click-waiting": Object.assign({ perform: false, expect: (st, v) => WAITING.test(v) && st.hits.length === 0 }, CLICK),
  close: { page: "/close.html", perform: true, expect: (st, v) => FIRED.test(v) && hit(st) },
  type: { page: "/type.html", perform: true, expect: (st, v) => FIRED.test(v) && hit(st) && st.typed.text.includes(".postMessage(") },
  "no-acts": LOAD,
  frame: { page: "/frame.html", perform: false, expect: (st, v) => FIRED.test(v) && hit(st) && st.acts === null },
  "two-sessions": Object.assign({}, LOAD, { sessions: 2 }),
  invented: { page: "/load.html", perform: false, recipeDigest: "0".repeat(64), undeliverable: true,
              expect: (st, v) => /^not deliverable/.test(v) && /no record of the finding's recipe/.test(v) },
  query: { page: "/query.html", perform: false, expect: (st, v) => FIRED.test(v) && hit(st) },
  "query-keyed": { page: "/keyed.html", perform: false, expect: (st, v) => FIRED.test(v) && hit(st) },
  name: { page: "/name.html", perform: false, expect: (st, v) => FIRED.test(v) && hit(st) },
  referrer: { page: "/referrer.html", perform: false, expect: (st, v) => FIRED.test(v) && hit(st) },
  message: { page: "/message.html", perform: false, expect: (st, v) => FIRED.test(v) && hit(st) && st.acts === null },
  "click-message": { page: "/click-message.html", perform: true, posts: true,
                     expect: (st, v, done) => FIRED.test(v) && hit(st) && st.acts.length === 1 &&
                                              done.includes("posted after step 1") },
  request: REQUEST("/request.html", "xmlhttprequest"),
  "request-img": REQUEST("/request-img.html", "image"),
  "request-beacon": REQUEST("/request-beacon.html", "ping"),
  "request-script": REQUEST("/request-script.html", "script"),
  script: { page: "/request-script.html", sink: "eval", perform: false, expect: (st, v) => FIRED.test(v) && hit(st) },
  reply: { page: "/reply.html", sink: "innerHTML", perform: false, expect: (st, v) => FIRED.test(v) && hit(st) },
  /* Chrome 155 reports an EventSource's request as webRequest type `xmlhttprequest` (measured). */
  "request-es": REQUEST("/request-es.html", "xmlhttprequest"),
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

/* The attacker site's server: every name under it answers over a certificate minted for the name the client
   indicates, all over one run key. It meets the requirement lib/attacker-site.js's ATTACKER_SITE_SERVE_PATH
   states: a serve act posted there is held, and a request it names is answered with its body. A navigation gets
   the attacker page; any other request 404, which a server holding no act for it answers. */
async function attackerSite(dir) {
  const key = path.join(dir, "key.pem");
  execSync(`openssl genpkey -algorithm EC -pkeyopt ec_paramgen_curve:P-256 -out ${JSON.stringify(key)}`, { stdio: "ignore" });
  const spki = execSync(`openssl pkey -in ${JSON.stringify(key)} -pubout -outform der | openssl dgst -sha256 -binary | ` +
                        `openssl enc -base64`).toString().trim();
  const certFor = (n) => execSync(`openssl req -x509 -new -key ${JSON.stringify(key)} -days 1 -subj "/CN=${n}" ` +
                                  `-addext "subjectAltName=DNS:${n}"`).toString();
  const pem = fs.readFileSync(key), ctxs = new Map(), serves = new Map();
  const ctxFor = (n) => { if (!ctxs.has(n)) ctxs.set(n, tls.createSecureContext({ key: pem, cert: certFor(n) })); return ctxs.get(n); };
  const server = https.createServer({ key: pem, cert: certFor(SITE),
                                      SNICallback: (n, cb) => cb(null, ctxFor(n === SITE || n.endsWith("." + SITE) ? n : SITE)) },
    (q, r) => {
      const cors = { "access-control-allow-origin": q.headers.origin || "*", "access-control-allow-credentials": "true",
                     "cache-control": "no-store" };
      if (q.method === "POST" && q.url === "/apiclient/serve") {
        let b = "";
        q.on("data", (d) => { b += d; });
        q.on("end", () => {
          const act = JSON.parse(b);
          serves.set(act.method + " " + act.url, act.body);
          r.writeHead(204, { "cache-control": "no-store" });
          r.end();
        });
        return;
      }
      const key = q.method + " https://" + q.headers.host + q.url;
      if (serves.has(key)) {
        r.writeHead(200, Object.assign({ "content-type": "text/javascript" }, cors));
        return r.end(serves.get(key));
      }
      if (q.headers["sec-fetch-dest"] === "document") {
        r.writeHead(200, { "content-type": "text/html; charset=utf-8", "cache-control": "no-store" });
        return r.end("<!doctype html><title>attacker</title><p>attacker page");
      }
      r.writeHead(404, cors);
      r.end();
    });
  await new Promise((r) => server.listen(0, "127.0.0.1", r));
  return { server, spki };
}

async function runCase(name, logs) {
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
    protocolTimeout: 600000,
    args: ["--headless=new", "--no-sandbox", "--no-proxy-server", `--disable-extensions-except=${EXT}`, `--load-extension=${EXT}`,
           `--host-resolver-rules=MAP *.${SITE} 127.0.0.1:${ap}, MAP ${SITE} 127.0.0.1:${ap}`,
           `--ignore-certificate-errors-spki-list=${att.spki}`] });
  try {
    const sw = await browser.waitForTarget((t) => t.type() === "service_worker" && t.url().endsWith("/background.js"),
                                           { timeout: 20000 });
    /* The offscreen document's console and the popup's errors, printed beside a failing case's verdict: they
       name the invariant an abort in either realm stopped at, which the popup's result line cannot. */
    const extHost = new URL(sw.url()).host;
    let offT = null;
    for (let i = 0; i < 40 && !offT; i++) {
      offT = browser.targets().find((t) => t.url() === `chrome-extension://${extHost}/ast-worker.html`) || null;
      if (!offT) await sleep(250);
    }
    if (!offT) throw new Error("the offscreen document (ast-worker.html) never came up");
    const offscreen = await offT.asPage();
    offscreen.on("console", (m) => { if (m.type() === "error") logs.push("offscreen error: " + m.text()); });
    offscreen.on("pageerror", (e) => logs.push("offscreen pageerror: " + e.message));
    const popup = await browser.newPage();
    popup.on("pageerror", (e) => logs.push("popup pageerror: " + e.message));
    popup.on("console", (m) => { if (m.type() === "error") logs.push("popup error: " + m.text()); });
    await popup.goto(`chrome-extension://${extHost}/popup.html`);
    await popup.waitForFunction(() => typeof _handleVerify === "function", { timeout: 20000 });
    const send = (m) => popup.evaluate((m) => new Promise((r) => chrome.runtime.sendMessage(m, r)), m);
    let site = null;
    for (let i = 0; i < 40 && !(site && site.record); i++) {
      site = await send({ type: "ATTACKER_SITE", initiator: "user-initiated", site: SITE });
      if (!(site && site.record)) await sleep(500);
    }
    if (!(site && site.record)) throw new Error("the attacker site was not taken: " + JSON.stringify(site));
    /* The victim page, opened as the person opens it: the extension seeds it and the engine analyses it. */
    const vtab = await browser.newPage();
    await vtab.goto(base + c.page);
    let state = null, ready = false;
    for (let i = 0; i < 240 && !ready; i++) {
      await sleep(500);
      state = await send({ type: "GET_STATE" });
      ready = !!state && state.securityFindings.some((f) => typeof f.pageUrl === "string" && f.pageUrl.startsWith(base + c.page) &&
        f.securitySinks.some((k) => typeof k.poc === "string" && typeof k.recipeDigest === "string" &&
                                    (!c.sink || k.sink === c.sink)));
    }
    if (!ready) return [{ verdict: "the engine fired no finding with a recipe on " + c.page, st: null, done: [], hooked: null }];
    /* The analysed tab goes, so the only page at the victim's address is the one the attacker page opens. */
    await vtab.close();
    /* The session id is the START reply's, recorded as it passes; nothing else in the popup changes. */
    await popup.evaluate(() => {
      const orig = chrome.runtime.sendMessage.bind(chrome.runtime);
      chrome.runtime.sendMessage = (m, cb) => orig(m, (r) => {
        if (m && m.type === "EXPLOIT_PROBE_START" && r) window.__liveVerifySession = r.sessionId;
        if (cb) cb(r);
      });
    });
    const out = [];
    for (let k = 0; k < (c.sessions || 1); k++) {
      /* The finding's card, rendered by the panel from the popup's own state; the invented control names a
         recipe digest no finding has. */
      await popup.evaluate((state, page, invented, sink) => {
        state.securityFindings = state.securityFindings.filter((f) => typeof f.pageUrl === "string" && f.pageUrl.startsWith(page));
        /* A page with findings of two classes (a script load is a request and a script finding) keeps the case's. */
        if (sink) for (const f of state.securityFindings) f.securitySinks = f.securitySinks.filter((k) => k.sink === sink);
        if (invented) for (const f of state.securityFindings) for (const s of f.securitySinks) if (s.recipeDigest) s.recipeDigest = invented;
        tabData = state; _lastSecFp = null; renderSecurityPanel();
        /* The panel's card itself, moved to the top of the page so the person can see and click it. */
        const card = document.querySelector("#security-findings .verify-btn").closest(".card");
        card.id = "lv-card";
        document.body.prepend(card);
      }, state, base + c.page, c.recipeDigest || null, c.sink || null);
      await popup.bringToFront();
      await popup.click("#lv-card .verify-btn");
      /* An abort of the verify's own start leaves the card building, so its error ends the wait too; the popup's
         other panels report their own errors, which are no answer about this card. */
      const startAbort = (l) => l.startsWith("popup ") && l.includes("EXPLOIT_PROBE_START");
      const before = logs.filter(startAbort).length;
      let built = false, aborted = false;
      for (let i = 0; i < 500 && !built && !aborted; i++) {
        await sleep(1000);
        built = await popup.evaluate(() => document.querySelector("#lv-card .verify-open-btn") !== null ||
                                           /^not deliverable/.test(document.querySelector("#lv-card .verify-result").textContent));
        aborted = logs.filter(startAbort).length > before;
      }
      if (!built) {
        out.push({ verdict: aborted ? "the popup aborted building the delivery" : "the delivery was never built",
                   st: null, done: [], hooked: null });
        continue;
      }
      const why = await popup.$eval("#lv-card .verify-result", (e) => e.textContent);
      if (/^not deliverable/.test(why)) { out.push({ verdict: why, st: null, done: [], hooked: null }); continue; }
      const attT = browser.waitForTarget((t) => t.type() === "page" && t.url().startsWith("https://" + SITE), { timeout: 30000 });
      await popup.bringToFront();
      await popup.click("#lv-card .verify-open-btn");
      const attacker = await (await attT).page();
      await attacker.waitForSelector("#__apiclient_poc_overlay button", { timeout: 30000 });
      const vicT = browser.waitForTarget((t) => t.type() === "page" && t.url().startsWith(base),
                                         { timeout: 30000 });
      await attacker.click("#__apiclient_poc_overlay button");
      const victim = await (await vicT).page();
      await victim.waitForFunction(() => document.readyState === "complete", { timeout: 30000 });
      const sid = await popup.evaluate(() => window.__liveVerifySession);
      let st = null;
      for (let i = 0; i < 40 && !(st && st.delivered); i++) { await sleep(250); st = await send({ type: "EXPLOIT_PROBE_STATUS", sessionId: sid }); }
      const done = c.perform ? await performSteps(victim, st) : [];
      /* The posts due after the person's steps, from the attacker page's buttons, clicked by the test as the person,
         who switches to that page first: the delivered window is in front after the steps, and an element handle
         of the hidden attacker page is never evaluated (a protocol timeout, measured in Chrome 155). */
      if (c.posts) await attacker.bringToFront();
      if (c.posts)
        for (const b of await attacker.$$("#__apiclient_poc_overlay button[data-act=post]")) {
          const after = await b.evaluate((e) => e.dataset.after);
          await b.click();
          done.push("posted after step " + after);
        }
      /* A page that kept an earlier session's marker posts it to this session's attacker page: the test stands in
         for that page, in the delivered document, and the post must be no hit. */
      if (k > 0) {
        await victim.evaluate((m) => { (opener || parent).postMessage(Number(m), "*"); }, out[0].st.witnessMarker);
        done.push("posted session 1's marker");
      }
      let verdict = "";
      for (let i = 0; i < 24 && !/verify-hit|verify-miss/.test(verdict); i++) {
        await sleep(500);
        verdict = await popup.$eval("#lv-card .verify-result", (e) => e.className + " | " + e.textContent);
      }
      await sleep(1000);
      st = await send({ type: "EXPLOIT_PROBE_STATUS", sessionId: sid });
      /* No extension hook in the delivered page: its own world holds no witness function. */
      const hooked = await victim.evaluate(() => typeof window.apiclientsink);
      out.push({ verdict, st, done, hooked });
      await attacker.close();
      await victim.close();
    }
    return out;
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
    const logs = [];
    const runs = await runCase(name, logs), c = CASES[name];
    let ok = runs.length === (c.sessions || 1) && runs.every(({ verdict, st, done, hooked }) => c.undeliverable
      ? c.expect(st, verdict, done)
      : !!st && !st.error && st.delivered !== null && hooked === "undefined" && c.expect(st, verdict, done));
    /* Two sessions fire under two markers, each of the witness class, and the replayed one is no hit. */
    if (ok && runs.length > 1)
      ok = runs.every((r) => /^[1-9][0-9]{14}$/.test(r.st.witnessMarker)) &&
           new Set(runs.map((r) => r.st.witnessMarker)).size === runs.length &&
           runs[1].st.hits.length === runs[0].st.hits.length;
    if (!ok) bad += 1;
    for (const { verdict, st, done } of runs) {
      console.log(`${ok ? "ok  " : "FAIL"} ${name}: ${ok ? verdict.slice(0, 110) : verdict}`);
      console.log(`     marker ${st && st.witnessMarker}; the test as the person: ${JSON.stringify(done)}; hits ` +
                  `${JSON.stringify(st && st.hits ? st.hits.map((h) => [h.attributed, h.postedOrigin, h.mismatch].concat(h.request ? [h.request.type] : [])) : st)}` +
                  (ok || !st ? "" : `; pocJs ${st.pocJs}`));
    }
    if (!ok) for (const l of logs.slice(-60)) console.log("     " + l.slice(0, 4000));
  }
  console.log(`live_verify_session: ${bad === 0 ? "ok" : bad + " case(s) failed"}`);
  process.exit(bad === 0 ? 0 : 1);
})().catch((e) => { console.error("live_verify_session: FATAL", e); process.exit(2); });
