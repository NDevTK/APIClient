// The windows that a page opens and the page that opened them, against real Chrome's. One loopback server serves a page by the name a.localhost, on
// which the person clicks. Each click opens a window of the same origin or of b.localhost, by a script or a link, with a name or without, and the two
// say what they find of each other: `opener`, `closed`, names, storage, messages, who may have whom go where, and who closes what. Chrome is
// driven by its DevTools protocol, and apiclient-host by a window without a screen.
//
//   node testing/window_openers_native.mjs --chrome <binary> [--host <apiclient-host>] [--only <step>]
"use strict";
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { launchChrome } from './chrome_launch.mjs';
import { desktop } from './windows_pointer.mjs';
import { hostArguments, hostSession, killsLate, report } from './host_session.mjs';
import { TOP } from './window_places.mjs';

const args = hostArguments('window_openers_native.mjs', ['chrome'], ' [--host <apiclient-host>] [--only <step>]');

/* What each document has. PORT stands for the server's. */
const COMMON = `const own = new URLSearchParams(location.search).get("n") ?? "top", A = "http://a.localhost:PORT", B = "http://b.localhost:PORT";
const said = [];
const says = (what, f) => { let v; try { v = f(); } catch (e) { v = e.name + (e instanceof DOMException || e instanceof Error ? "" : " of another window"); } said.push([what, String(v).replaceAll("PORT", "P")]); };
const done = (of = own) => fetch(origin + "/said?" + encodeURIComponent(JSON.stringify([of, said.splice(0)])));
const later = (ms) => new Promise((r) => setTimeout(r, ms));
/* Waits until the server heard of all of these. */
const after = async (...names) => { while (!(await (await fetch(origin + "/has?" + names)).json())) await later(50); };
const until = async (f) => { for (let i = 0; i < 60 && !f(); i++) await later(50); };
addEventListener("error", (e) => fetch(origin + "/said?" + encodeURIComponent(JSON.stringify([own + " threw", [["it", String(e.message)]]]))));
window.mark = "mark of " + own;
const seen = (w) => { try { return w === null ? null : [w.mark, w.document.URL.split("?")[1], w.name].join(); } catch (e) { return e.name; } };
const about = (w) => [w.closed, w.opener === self, w.parent === w, w.top === w, w.length, w === w.window];`;

/* What the page does by each click, one below the other. */
const STEPS = {
  near: `sessionStorage.setItem("k", "before"); const w = open("/d?n=near", "one");
    says("at once", () => [...about(w), w.name, w.location.href, w.document.body.childNodes.length, w.origin === origin, w.sessionStorage.getItem("k"), w.document.referrer, w.document.readyState, w instanceof w.Window]);
    says("it has the page", () => [w.document.hasFocus(), document.visibilityState, navigator.userActivation.isActive]);
    sessionStorage.setItem("k", "behind");
    await after("near"); says("there", () => [...about(w), seen(w), w.document.title, w.told()]);
    says("storage", () => [sessionStorage.getItem("k"), w.sessionStorage.getItem("k"), localStorage.getItem("l")]);
    const seen_as = []; addEventListener("visibilitychange", () => seen_as.push(document.visibilityState));
    w.close(); says("closes", () => w.closed); await until(() => document.visibilityState === "visible"); await later(200);
    says("closed", () => [w.closed, w.opener, w.parent, w.top, w.document?.URL.length]); says("seen again", () => seen_as);`,
  far: `const heard = []; addEventListener("message", (e) => { heard.push([e.data, e.source === w, e.origin].join()); if (e.data === "hello") w.postMessage("and you", B); }); const w = open(B + "/d?n=far", "two");
    says("at once", () => [...about(w), w.name, w.location.href]);
    await after("far"); says("there", () => [...about(w), Object.keys(w).length]); says("its document", () => w.document); says("its name", () => w.name);
    await until(() => heard.length > 3); says("heard", () => heard.join(" | ")); await until(() => w.closed);
    says("closed by itself", () => [w.closed, w.opener]);`,
  blank: `const w = open("", "three"); says("at once", () => [...about(w), w.document.URL, w.document.readyState]);
    w.document.write("<title>written</title><p>hi</p><script>opener.wrote = [typeof opener.says, location.href]</" + "script>"); w.document.close();
    says("written", () => [w.document.title, w.document.body.textContent, wrote, w.document.URL]);
    await later(200); w.location = B + "/d?n=later"; await after("later"); await later(200);
    says("there", () => [...about(w)]); says("its document", () => w.document); w.location.replace("/d?n=back"); await after("back"); await later(200);
    says("back", () => [seen(w), ...about(w)]); w.close(); await until(() => document.visibilityState === "visible"); says("closed", () => w.closed);`,
  name: `const w = open("/d?n=first", "same"); await after("first"); await later(200); w.told = "here"; says("by its name", () => [open("", "same") === w, w.told]);
    const link = document.createElement("a"); link.href = "/d?n=second"; link.target = "same"; document.body.append(link); link.click(); await after("second"); await later(200);
    says("a link", () => [seen(w), typeof w.told]); w.name = "other"; says("named again", () => [open("", "other") === w, w.name]); w.close();
    await until(() => document.visibilityState === "visible");`,
  opener: `const link = document.createElement("a"); link.href = "/d?n=linked"; link.target = "_blank"; link.rel = "opener"; document.body.append(link); link.click(); await after("linked"); await until(() => document.visibilityState === "visible");
    says("it closed itself", () => typeof linked);`,
  alone: `const link = document.createElement("a"); link.href = "/d?n=unlinked"; link.target = "_blank"; document.body.append(link); link.click(); await after("unlinked"); await until(() => document.visibilityState === "visible");`,
  noopener: `says("gives", () => open("/d?n=noopener", "four", "noopener")); await after("noopener"); await until(() => document.visibilityState === "visible");`,
  noreferrer: `says("gives", () => open("/d?n=noreferrer", "", "noreferrer,width=300")); await after("noreferrer"); await until(() => document.visibilityState === "visible");`,
  twice: `const all = [open("", "five"), open("", "six")]; says("one act", () => all.map((w) => w && w.name)); all[0].close(); await until(() => document.visibilityState === "visible");`,
  disowned: `const w = open("/d?n=disowned"); await after("disowned"); says("here", () => about(w)); w.close(); await until(() => document.visibilityState === "visible"); says("closed", () => w.closed);`,
  apart: `const w = open("/d?n=apart&coop=same-origin", "seven"); says("at once", () => w.closed); await after("apart"); await later(300); says("there", () => [w.closed, w.opener, seen(w)]); await until(() => document.visibilityState === "visible");`,
  sent: `const w = open("/sent?to=way&coop=same-origin", "eleven"); await after("way"); await later(300); says("there", () => [w.closed, w.opener, seen(w)]); await until(() => document.visibilityState === "visible");`,
  sends: `const w = open("/sent?to=last", "twelve"); await after("last"); await later(300); says("there", () => [w.closed, w.opener, seen(w)]); await until(() => document.visibilityState === "visible");`,
  keeps: `const w = open("/d?n=kept", "nine"), got = []; w.mine = 1; w.onload = () => got.push("onload"); for (const name of ["DOMContentLoaded", "load"]) w.addEventListener(name, () => got.push(name));
    await after("kept"); await later(300); says("its window", () => [w.mine, w.mark, got]);
    const went = []; w.addEventListener("pagehide", () => went.push("pagehide")); w.document.addEventListener("visibilitychange", () => went.push("hidden")); w.location = "/d?n=kept again"; await after("kept again"); says("the one before went", () => went);
    await later(300); says("the next one's", () => [w.mine, w.mark, got]);
    w.close(); await until(() => document.visibilityState === "visible");`,
  changes: `const f = document.createElement("iframe"), all = []; document.body.append(f); const left = f.contentWindow; left.addEventListener("pagehide", () => { for (const w of [left, self]) all.push(w.open("", "")); });
    await new Promise((r) => { f.onload = r; f.srcdoc = "x"; }); says("while a frame hears that it goes", () => all.map(String)); f.remove();
    const w = open("", "ten"), got = []; w.mine = 1; w.onload = () => got.push("onload"); w.location = "/d?n=changed"; await after("changed"); await later(300); says("its window", () => [w.mine, w.mark, got]);
    w.close(); await until(() => document.visibilityState === "visible");`,
  leads: `const w = open(B + "/d?n=leads"); await after("leads"); await until(() => location.hash === "#led"); says("led", () => location.hash); await until(() => w.closed); says("closed", () => w.closed);`,
  stores: `const heard = []; const hears = (e) => heard.push([e.key, e.oldValue, e.newValue, new URL(e.url).search, e.storageArea === localStorage].join()); addEventListener("storage", hears); document.cookie = "mine=1";
    open("/d?n=stores", "", "noopener"); await after("stores"); await until(() => document.visibilityState === "visible"); await later(200);
    says("heard", () => heard.join(" | ")); says("has", () => [localStorage.getItem("other"), localStorage.getItem("gone"), sessionStorage.getItem("other")]); says("cookies", () => document.cookie.split("; ").sort());
    await fetch("/d?n=first&cookie=by_a_reply"); says("a cookie of a reply", () => document.cookie.includes("by_a_reply=1")); removeEventListener("storage", hears);`,
  frame: `const f = document.createElement("iframe"); f.src = B + "/d?n=inframe"; f.style.cssText = "position:absolute;left:0;top:0;width:300px;height:900px;z-index:9;border:0"; document.body.append(f); await after("inframe"); await done("frame there");
    await after("offrame"); says("the window of a frame", () => frames.length); await until(() => document.visibilityState === "visible"); await after("inframe over"); f.remove();`,
};
/* Those behind a step without a click of the person at the page itself, and where the next click is to be. */
const DOCUMENTS = {
  top: `says("without an act", () => open("/d?n=never")); says("its own", () => [opener, name, window.closed, history.length]); localStorage.setItem("l", "v"); done();
    document.addEventListener("click", async (e) => { const step = e.target.id; if (!STEPS_[step]) return; said.splice(0); try { await STEPS_[step](); } catch (e) { says("it threw", () => e); } await later(300); says("over", () => [document.visibilityState, document.hasFocus()]); await done(step + " over"); });`,
  near: `document.title = "near's"; window.told = () => own; says("finds", () => [seen(opener), opener.parent === opener, name, document.referrer, sessionStorage.getItem("k"), history.length, opener.opener, parent === self]);
    addEventListener("load", async () => { sessionStorage.setItem("k", "its own"); await done(); });`,
  far: `addEventListener("message", (e) => { opener.postMessage("heard " + [e.data, e.source === opener, e.origin], "*"); });
    says("finds", () => [opener.closed, opener.length, opener.opener, opener.top === opener, name, document.referrer, history.length]); says("its document", () => opener.document); says("its location", () => opener.location.href);
    addEventListener("load", async () => { await done(); opener.postMessage("hello", "*"); await later(2500); opener.postMessage("goes", "*"); await later(300); close(); opener.postMessage("closing " + closed, "*"); });`,
  kept: `addEventListener("load", () => done());`,
  'kept again': `addEventListener("load", () => done());`,
  changed: `addEventListener("load", () => done());`,
  later: `says("finds", () => [opener.closed, name, document.referrer]); addEventListener("load", () => done());`,
  back: `says("finds", () => [seen(opener), name]); addEventListener("load", () => done());`,
  first: `says("finds", () => [seen(opener), name]); addEventListener("load", () => done());`,
  second: `says("finds", () => [seen(opener), name]); addEventListener("load", () => done());`,
  linked: `opener.linked = 1; says("finds", () => [seen(opener), name, sessionStorage.getItem("k")]); addEventListener("load", async () => { await done(); await later(200); close(); });`,
  unlinked: `says("finds", () => [opener, name, sessionStorage.getItem("k"), document.referrer]); addEventListener("load", async () => { await done(); await later(200); close(); });`,
  noopener: `says("finds", () => [opener, name, document.referrer, history.length]); addEventListener("load", async () => { await done(); await later(200); close(); });`,
  noreferrer: `says("finds", () => [opener, name, document.referrer]); addEventListener("load", async () => { await done(); await later(200); close(); });`,
  disowned: `says("finds", () => seen(opener)); opener = null; says("none", () => [opener, Object.getOwnPropertyDescriptor(window, "opener")?.writable]); delete window.opener; says("none still", () => opener); addEventListener("load", () => done());`,
  apart: `says("finds", () => [opener, name, document.referrer]); addEventListener("load", async () => { await done(); await later(500); close(); });`,
  way: `says("finds", () => [opener, name, document.referrer]); addEventListener("load", async () => { await done(); await later(500); close(); });`,
  last: `says("finds", () => [opener, name, document.referrer]); addEventListener("load", async () => { await done(); await later(500); close(); });`,
  leads: `addEventListener("load", async () => { await done(); says("goes", () => { opener.location = A + "/#led"; return "went"; }); await later(500); close(); });`,
  stores: `says("finds", () => [localStorage.getItem("l"), document.cookie]); localStorage.setItem("gone", 1); localStorage.setItem("other", 2); localStorage.setItem("other", 3); localStorage.removeItem("gone"); sessionStorage.setItem("other", 1); document.cookie = "theirs=2"; addEventListener("load", async () => { await done(); await later(200); close(); });`,
  inframe: `document.addEventListener("click", async () => { const w = open(B + "/d?n=offrame", "eight"); says("at once", () => [...about(w), w.name]); await after("offrame"); says("there", () => [...about(w), seen(w)]); w.close(); await later(300); says("closed", () => w.closed); await done("inframe over"); }); addEventListener("load", () => done());`,
  offrame: `says("finds", () => [seen(opener), opener.parent === opener, opener.parent.opener, name]); addEventListener("load", () => done());`,
};

const HIGH = 40, names = Object.keys(STEPS).filter((name) => !args.only || args.only.split(',').includes(name));
let said = new Map(), port;
const filled = (text) => text.replaceAll('PORT', port);
const PAGE = () => `<!doctype html><title>top</title><body style="margin:0">${names.map((name) => `<div id="${name}" style="height:${HIGH}px;width:300px"></div>`).join('')}<script>${COMMON}
const STEPS_ = { ${names.map((name) => `${name}: async () => { ${STEPS[name].replaceAll('</script', '<\\/script')} }`).join(',\n')} };
${DOCUMENTS.top}</script>`;
const server = createServer((req, res) => {
  const url = new URL(req.url, 'http://x'), get = (name) => url.searchParams.get(name);
  if (url.pathname === '/favicon.ico') { res.writeHead(404); return res.end(); }
  if (url.pathname === '/said') { const [who, what] = JSON.parse(decodeURIComponent(url.search.slice(1))); said.set(who, what); return res.end(); }
  if (url.pathname === '/has') return res.end(JSON.stringify(url.search.slice(1).split(',').every((of) => said.has(decodeURIComponent(of)))));
  // It states a policy that its target does not, or the target does one that it does not.
  if (url.pathname === '/sent') { res.writeHead(302, { location: `/d?n=${get('to')}${get('coop') ? '' : '&coop=same-origin'}`, ...(get('coop') && { 'cross-origin-opener-policy': get('coop') }) }); return res.end(); }
  res.writeHead(200, { 'content-type': 'text/html', 'cache-control': 'no-store', ...(get('cookie') && { 'set-cookie': `${get('cookie')}=1` }), ...(get('coop') && { 'cross-origin-opener-policy': get('coop') }) });
  res.end(filled(url.pathname === '/' ? PAGE() : `<!doctype html><body><script>${COMMON}</script><script>${DOCUMENTS[get('n')]}</script>`));
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
port = String(server.address().port);
const seed = `http://a.localhost:${port}/`;
const nap = (ms) => new Promise((r) => setTimeout(r, ms));
const heard = async (who, ms = 12000) => { for (const until = Date.now() + ms; !said.has(who) && Date.now() < until;) await nap(50); return said.has(who); };
const all = () => [...said].flatMap(([who, what]) => what.map((of) => [who, ...of]));
/* Goes through the steps, with a click of whoever `click` does it by. */
const goes = async (click) => {
  if (!await heard('top', 20000)) return;
  // Chrome lets no act reach a page before its first picture.
  await nap(1500);
  for (const [i, name] of names.entries()) {
    await nap(300);
    await click(50, HIGH * i + 15);
    if (name === 'frame' && await heard('frame there')) { await nap(700); await click(60, 200); }
    if (!await heard(`${name} over`)) said.set(`${name} over`, [['it ended', 'no']]);
  }
};

const devtools = 9300 + (process.pid % 500);
const leaves = process.platform === 'win32' ? await desktop() : () => {};
const c = launchChrome(args.chrome, seed, ['--no-proxy-server', '--host-resolver-rules=MAP * 127.0.0.1', '--site-per-process', `--remote-debugging-port=${devtools}`,
  // A window of Windows that another one covers is hidden to its page, and no two of the test's stand side by side.
  '--disable-features=CalculateNativeWinOcclusion']);
let page = null;
for (let i = 0; !page && i < 100; i++) {
  await nap(200);
  try { page = (await (await fetch(`http://127.0.0.1:${devtools}/json`)).json()).find((of) => of.type === 'page' && of.url === seed); } catch { /* it is not up yet */ }
}
const socket = new WebSocket(page.webSocketDebuggerUrl), waits = new Map();
await new Promise((r) => { socket.onopen = r; });
let count = 0;
socket.onmessage = ({ data }) => { const { id, result } = JSON.parse(data); waits.get(id)?.(result); };
socket.onclose = () => { for (const told of waits.values()) told(null); };
const send = (method, params = {}) => new Promise((r) => { waits.set(++count, r); socket.send(JSON.stringify({ id: count, method, params })); });
await goes(async (x, y) => {
  await send('Page.bringToFront');
  for (const type of ['mouseMoved', 'mousePressed', 'mouseReleased']) await send('Input.dispatchMouseEvent', { type, x, y, ...(type !== 'mouseMoved' && { button: 'left', clickCount: 1 }) });
});
const chrome = all();
socket.close();
await c.stop();
leaves();
if (!args.host) { for (const of of chrome) console.log(JSON.stringify(of)); process.exit(); }

said = new Map();
const { spawn } = await import('node:child_process');
const profile = mkdtempSync(join(tmpdir(), 'openers-'));
const env = Object.fromEntries(Object.entries(process.env).filter(([k]) => !/^https?_proxy$/i.test(k)));
const host = spawn(args.host, ['--user-data-dir', profile, '--host-resolver-rules', 'MAP * 127.0.0.1', '--disable-solver', '--scripted-window', '-', '--seed', seed], { stdio: ['pipe', 'ignore', 'pipe'], env });
let text = '';
host.stderr.on('data', (d) => { text += d; });
host.stdin.on('error', () => { /* it ended, which `close` reads */ });
const ended = new Promise((r) => host.on('close', (code, signal) => r(signal ?? String(code))));
await goes(async (x, y) => { host.stdin.write(`move ${x} ${TOP + y}\npress\nrelease\n`); });
// Its windows close with the script, which each system has, as it has no signal.
host.stdin.end();
const kill = killsLate(host, 20000);
const code = await ended;
clearTimeout(kill);
server.close();
rmSync(profile, { recursive: true, force: true });
if (args.log) writeFileSync(args.log, text);
const found = all();

const rows = [['every step in Chrome came to its end', names.every((name) => !chrome.some(([who, what]) => who === `${name} over` && what === 'it ended')), `${chrome.length} things`]];
const key = (of) => JSON.stringify(of.slice(0, 2)), has = (list, of) => list.filter((one) => key(one) === key(of));
for (const of of new Map([...chrome, ...found].map((one) => [key(one), one])).values()) {
  const [want, got] = [chrome, found].map((list) => JSON.stringify(has(list, of).map((one) => one[2])));
  rows.push([of.slice(0, 2).join(' ').slice(0, 90), want === got, want === got ? want.slice(0, 200) : `Chrome ${want}, host ${got}`]);
}
report(rows, { text, code });
