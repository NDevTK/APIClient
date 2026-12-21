/* The differential oracle's Chrome half: what a page can observe when the followed Chrome loads it logged out.
 *   node testing/census/chrome_observe.cjs <out-dir> <loads> <id> <url>
 * The browser is Chrome for Testing at CENSUS_CHROME (default the followed version's install), driven over CDP by
 * Playwright: this is the project's own test, never live verify. Each load is a fresh context (no cookies,
 * storage or cache), one navigation, then a wait for network quiet: QUIET_MS without a request starting or
 * finishing, cut at MAX_MS (a wall backstop, reported as `endedBy: "backstop"`). Nothing is clicked or typed.
 * A person's Chrome is not headless and not automated, so the context's user agent is the headful one and Blink's
 * AutomationControlled feature is off (navigator.webdriver false); the values read back state both.
 * One JSON file per load, `<out-dir>/<id>/chrome-<n>.json`: the request list in order (method, identity.cjs's
 * identity, resource type, CDP initiator type), the main frame's DOM mutations as a MutationObserver installed
 * before any page script sees them, console messages, page errors, and values read back after the cut. Request
 * bodies and cookie values are never kept. testing/census/oracle.mjs reads the same files (`requests`, `nav`,
 * `crashed`, `document`). */
'use strict';

const fs = require('node:fs');
const path = require('node:path');
const os = require('node:os');
const { chromium } = require('playwright');
const { describeUrl } = require('../realsite/identity.cjs');

const [outDir, loadsArg, id, url] = process.argv.slice(2);
const loads = Number(loadsArg);
if (!outDir || !(loads > 0) || !/^[a-z0-9-]+$/.test(id || '') || !URL.canParse(url || '')) {
  console.error('usage: node testing/census/chrome_observe.cjs <out-dir> <loads> <id> <url>');
  process.exit(2);
}
const CHROME = process.env.CENSUS_CHROME || `/opt/chrome-for-testing-${
  require('../../engine/followed_chromium.json').fullVersion}/chrome`;
const QUIET_MS = Number(process.env.QUIET_MS || 8000);
const MAX_MS = Number(process.env.MAX_MS || 60000);
/* The mutation log keeps every record's identity in a per-kind count and the first MUTATION_HEAD records in
   order, so the first divergence point is readable without holding a large app's whole log. */
const MUTATION_HEAD = Number(process.env.MUTATION_HEAD || 400);
const TEXT_MAX = 400;
/* Chrome's own user agent with the headless product token a person's Chrome does not send. */
const HEADFUL_UA = (browser) => `Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/${browser.version().split('.')[0]}.0.0.0 Safari/537.36`;

/* Runs in the page before its own scripts, in every frame; only the main frame records. The log lives on a
   property the page cannot enumerate, under a name the page does not know. */
function installObserver(head) {
  if (window.top !== window) return;
  const log = { head: [], counts: Object.create(null), total: 0 };
  const name = (n) => {
    if (!n) return null;
    if (n.nodeType === 1) return n.localName + (n.id ? '#' + n.id : '');
    return n.nodeName;
  };
  const kindOf = (r) => r.type + ' ' + name(r.target) + (r.type === 'attributes' ? ' @' + r.attributeName : '');
  const push = (records) => {
    for (const r of records) {
      log.total++;
      const k = kindOf(r);
      log.counts[k] = (log.counts[k] || 0) + 1;
      if (log.head.length < head) {
        log.head.push({ type: r.type, target: name(r.target), attribute: r.attributeName || null,
                        added: Array.from(r.addedNodes || [], name).slice(0, 8),
                        removed: Array.from(r.removedNodes || [], name).slice(0, 8) });
      }
    }
  };
  const mo = new MutationObserver(push);
  mo.observe(document, { childList: true, subtree: true, attributes: true, characterData: true });
  Object.defineProperty(window, '__census1MutationLog', { value: { log, flush: () => push(mo.takeRecords()) },
                                                          enumerable: false });
}

function initiatorOf(i) {
  if (!i) return null;
  const top = i.stack && i.stack.callFrames && i.stack.callFrames[0];
  const at = top ? describeUrl(top.url).identity + ':' + top.lineNumber + ':' + top.columnNumber
           : i.url ? describeUrl(i.url).identity + (i.lineNumber !== undefined ? ':' + i.lineNumber : '') : null;
  return { type: i.type, at, fn: top ? top.functionName : null };
}

async function oneLoad(browser, n) {
  const context = await browser.newContext({ userAgent: HEADFUL_UA(browser) });
  await context.addInitScript(`(${installObserver})(${MUTATION_HEAD})`);
  const page = await context.newPage();
  const cdp = await context.newCDPSession(page);
  await cdp.send('Network.enable');
  /* The main-frame target's own account of who asked, keyed by method and full URL, in arrival order. */
  const initiators = new Map();
  cdp.on('Network.requestWillBeSent', (e) => {
    const k = e.request.method + ' ' + e.request.url;
    if (!initiators.has(k)) initiators.set(k, []);
    initiators.get(k).push(initiatorOf(e.initiator));
  });

  const t0 = Date.now();
  const requests = [], errors = [], consoleMessages = [], sockets = [];
  let last = t0, inflight = 0;
  context.on('request', (r) => {
    last = Date.now(); inflight++;
    let frameUrl = null, mainFrame = null;
    try { const f = r.frame(); frameUrl = f.url(); mainFrame = f === page.mainFrame(); } catch { /* a worker's request has no frame */ }
    requests.push({ order: requests.length, atMs: last - t0, method: r.method(), raw: r.url(),
                    resourceType: r.resourceType(), navigation: r.isNavigationRequest(),
                    serviceWorker: r.serviceWorker() !== null, frameUrl, mainFrame,
                    redirectedFrom: r.redirectedFrom() ? r.redirectedFrom().url() : null,
                    hasBody: r.postDataBuffer() !== null, _r: r });
  });
  const settle = (r, how) => {
    last = Date.now(); inflight--;
    const row = requests.find((x) => x._r === r);
    if (row) row.outcome = how;
  };
  context.on('requestfinished', (r) => settle(r, 'finished'));
  context.on('requestfailed', (r) => settle(r, 'failed: ' + (r.failure() ? r.failure().errorText : '?')));
  context.on('response', (resp) => {
    const row = requests.find((x) => x._r === resp.request());
    if (row) { row.status = resp.status(); row.contentType = resp.headers()['content-type'] || null; }
  });
  page.on('pageerror', (e) => errors.push({ atMs: Date.now() - t0, message: String(e && e.message || e).slice(0, TEXT_MAX),
                                            stack: String(e && e.stack || '').slice(0, TEXT_MAX) }));
  page.on('console', (m) => consoleMessages.push({ atMs: Date.now() - t0, type: m.type(), text: m.text().slice(0, TEXT_MAX),
                                                   at: m.location() && m.location().url ? describeUrl(m.location().url).identity : null }));
  let crashed = false;
  page.on('crash', () => { crashed = true; });
  page.on('websocket', (ws) => { last = Date.now(); sockets.push({ atMs: last - t0, url: describeUrl(ws.url()).identity }); });

  let nav;
  try {
    const resp = await page.goto(url, { waitUntil: 'load', timeout: MAX_MS });
    nav = resp ? { status: resp.status(), finalUrl: describeUrl(page.url()).identity } : { status: null };
  } catch (e) { nav = { error: String(e && e.message || e).split('\n')[0] }; }
  const loadMs = Date.now() - t0;
  let endedBy = 'quiet';
  for (;;) {
    const now = Date.now();
    if (crashed) { endedBy = 'crash'; break; }
    if (now - last >= QUIET_MS) break;
    if (now - t0 >= MAX_MS) { endedBy = 'backstop'; break; }
    await new Promise((ok) => setTimeout(ok, 250));
  }
  const docOrigin = (() => { try { return new URL(page.url()).origin; } catch { return null; } })();
  const document_ = await page.evaluate(() => {
    const m = window.__census1MutationLog;
    if (m) m.flush();
    let storageKeys = null;
    try { storageKeys = Object.keys(localStorage).sort(); } catch (e) { storageKeys = { threw: String(e && e.name) }; }
    return {
      title: document.title.slice(0, 200),
      location: location.href,
      readyState: document.readyState,
      referrer: document.referrer,
      /* Cookie names only: a value is a session or a cache-buster and differs per load. */
      cookieNames: document.cookie ? document.cookie.split('; ').map((c) => c.split('=')[0]).sort() : [],
      localStorageKeys: storageKeys,
      navigator: { userAgent: navigator.userAgent, language: navigator.language, languages: [...navigator.languages],
                   platform: navigator.platform, webdriver: navigator.webdriver, cookieEnabled: navigator.cookieEnabled,
                   hardwareConcurrency: navigator.hardwareConcurrency, onLine: navigator.onLine },
      elements: document.getElementsByTagName('*').length,
      scriptSrc: Array.from(document.querySelectorAll('script[src]')).map((s) => s.src),
      inlineScripts: document.querySelectorAll('script:not([src])').length,
      frames: Array.from(document.querySelectorAll('iframe')).map((f) => f.src),
      serviceWorker: !!(navigator.serviceWorker && navigator.serviceWorker.controller),
      mutations: m ? m.log : null,
    };
  }).catch((e) => ({ evalThrew: String(e && e.message || e).split('\n')[0] }));
  const cursor = new Map();
  const rows = requests.map((x) => {
    const d = describeUrl(x.raw);
    const k = x.method + ' ' + x.raw;
    const list = initiators.get(k);
    const ix = cursor.get(k) || 0; cursor.set(k, ix + 1);
    return { order: x.order, atMs: x.atMs, method: x.method, identity: d.identity, origin: d.origin, path: d.path,
             query: d.query, resourceType: x.resourceType, navigation: x.navigation, serviceWorker: x.serviceWorker,
             mainFrame: x.mainFrame, frame: x.frameUrl ? describeUrl(x.frameUrl).identity : null,
             sameOriginToDocument: d.origin !== null && d.origin === docOrigin,
             redirectedFrom: x.redirectedFrom ? describeUrl(x.redirectedFrom).identity : null,
             /* Absent when the main-frame target did not see the request (another frame's process, a worker). */
             initiator: list && list[ix] ? list[ix] : null,
             hasBody: x.hasBody, status: x.status === undefined ? null : x.status,
             contentType: x.contentType === undefined ? null : x.contentType,
             outcome: x.outcome === undefined ? 'pending at the cut' : x.outcome };
  });
  await context.close();
  return { id, url, load: n, started: new Date(t0).toISOString(), nav, loadMs, endedBy, crashed, quietMs: QUIET_MS,
           maxMs: MAX_MS, windowMs: Date.now() - t0, inflightAtCut: inflight, docOrigin, load1: os.loadavg()[0],
           document: document_, sockets, errors, console: consoleMessages, requests: rows };
}

(async () => {
  const dir = path.join(outDir, id);
  fs.mkdirSync(dir, { recursive: true });
  const proxy = process.env.HTTPS_PROXY ? { server: process.env.HTTPS_PROXY } : undefined;
  const browser = await chromium.launch({ executablePath: CHROME, headless: true, proxy,
                                          args: ['--disable-blink-features=AutomationControlled'] });
  const version = browser.version();
  try {
    for (let n = 0; n < loads; n++) {
      const r = await oneLoad(browser, n);
      r.chrome = version;
      fs.writeFileSync(path.join(dir, `chrome-${n}.json`), JSON.stringify(r, null, 1));
      const muts = r.document.mutations ? r.document.mutations.total : 'n/a';
      console.log(`${id} load ${n}: chrome ${version} nav=${JSON.stringify(r.nav)} requests=${r.requests.length} ` +
                  `mutations=${muts} console=${r.console.length} errors=${r.errors.length} ended=${r.endedBy} ` +
                  `window=${r.windowMs}ms load1=${r.load1.toFixed(2)}`);
    }
  } finally { await browser.close(); }
})().catch((e) => { console.error(e && e.stack || e); process.exit(1); });
