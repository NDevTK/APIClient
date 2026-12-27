// HTML §7.1.4 "Agents and agent clusters": the documents of one origin in a page are in one agent, wherever their frames stand, against real
// Chrome's over HTTP/1.1. One loopback server serves a page by the name localhost that holds two frames of 127.0.0.1, one of its own with
// another of 127.0.0.1 inside, and one of 127.0.0.1 that has one of localhost inside: they reach each other's windows, documents and storage,
// go somewhere else and come back, and leave while the others stay. Each says itself to the server what it finds.
//
//   node testing/wire_clusters_native.mjs --chrome <binary> --host <apiclient-host>
"use strict";
import { createServer } from 'node:http';
import { launchChrome } from './chrome_launch.mjs';
import { hostArguments, hostSession, report } from './host_session.mjs';

const args = hostArguments('wire_clusters_native.mjs', ['chrome', 'host']);

/* What each document has. PORT stands for the server's. */
const COMMON = `const own = new URLSearchParams(location.search).get("n") ?? "top", A = "http://localhost:PORT", B = "http://127.0.0.1:PORT";
const said = [];
const says = (what, f) => { let v; try { v = f(); } catch (e) { v = e.name; } said.push([what, String(v).replaceAll("PORT", "P")]); };
const done = (of = own) => fetch("/said?" + encodeURIComponent(JSON.stringify([of, said.splice(0)])));
const later = (ms) => new Promise((r) => setTimeout(r, ms));
/* Waits until the server heard of all of these. */
const after = async (...names) => { while (!(await (await fetch("/has?" + names)).json())) await later(50); };
window.mark = "mark of " + own;
const seen = (w) => { try { return [w.mark, w.document.URL.split("?")[1], w.origin === origin, w.document.defaultView === w, w instanceof w.Window].join(); } catch (e) { return e.name; } };`;

const DOCUMENTS = {
  /* Two siblings of one origin, and what they do together. */
  one: `(async () => {
    await after("two loaded", "deep loaded", "inner loaded");
    const two = parent.frames[1], deep = parent.frames.near[0], inner = parent.frames[3][0];
    says("two", () => seen(two));
    says("deep", () => seen(deep));
    says("inner", () => seen(inner));
    says("top", () => seen(top));
    says("by name", () => parent.two === two && two.parent === parent && two.top === top && two !== self);
    says("a function of it", () => { two.told = []; two.tell("x"); return two.told; });
    says("nodes go over", () => { const p = two.document.createElement("p"); document.body.append(p); return [p.ownerDocument === document, p instanceof HTMLElement, p instanceof two.HTMLElement]; });
    says("its container", () => two.frameElement);
    localStorage.setItem("one", 1); sessionStorage.setItem("one", 1);
    says("stored at once", () => [two.localStorage.getItem("one"), two.sessionStorage.getItem("one"), deep.localStorage.getItem("one"), two.localStorage.length]);
    document.cookie = "by_one=1; SameSite=None; Secure";
    says("cookie at once", () => [document, two.document].map((of) => of.cookie.includes("by_one=1")));
    says("focus", () => [document.hasFocus(), document.activeElement.localName, two.document.hasFocus()]);
    const order = [];
    two.addEventListener("message", (e) => order.push([e.data, e.source === self, e.origin === origin, e.data === order.what].join()));
    addEventListener("message", (e) => order.push([e.data, e.source === two].join()));
    two.postMessage("to two", "*"); two.postMessage("to two as well", origin); postMessage("to itself"); two.setTimeout(() => postMessage("by a timer of two"));
    await later(200);
    says("messages", () => order.join(" | "));
    const c = new BroadcastChannel("c"), heard = []; c.onmessage = (e) => heard.push(e.data);
    two.said(); deep.said();
    await later(200);
    says("channel", () => heard.sort().join());
    await done();
  })();`,
  two: `window.tell = (x) => told.push(x, own); window.said_ = said; { const c = new BroadcastChannel("c"); window.said = () => c.postMessage(own); }
    addEventListener("storage", (e) => events.push([e.key, e.newValue].join())); const events = [];
    addEventListener("load", async () => { said.splice(0); says("ancestors", () => [...location.ancestorOrigins]);
      says("cookie", () => document.cookie.split("; ").sort()); says("referrer", () => document.referrer);
      await done(own + " loaded"); await after("one"); await later(100); says("storage events", () => events.sort().join(" ")); says("size", () => [innerWidth, innerHeight]); await done(own + " heard"); });`,
  /* Of the page's own origin, with one of the others inside. */
  near: `addEventListener("load", async () => { says("ancestors", () => [...location.ancestorOrigins]); await done("near loaded"); });`,
  /* The page's own origin inside of the other. */
  inner: `addEventListener("load", async () => {
      says("ancestors", () => [...location.ancestorOrigins]);
      says("top", () => [seen(top), top === parent.parent, seen(parent)]);
      says("into another", () => seen(top.near));
      says("cookie", () => document.cookie.split("; ").sort());
      says("top's cookie", () => top.document.cookie.split("; ").sort());
      sessionStorage.setItem("s", "of inner"); localStorage.setItem("s", "of inner");
      says("storage", () => [top.sessionStorage.getItem("s"), top.localStorage.getItem("s"), sessionStorage.length]);
      says("an own object", () => { top.given = { of: own }; return top.given.of; });
      await done("inner loaded"); });`,
  holds: `addEventListener("load", () => done("holds loaded"));`,
  /* Comes in the place of another, says whom it finds and goes. */
  third: `addEventListener("load", async () => { says("two", () => seen(parent.frames[1])); says("its own", () => [frameElement, name, document.referrer]); await done("third loaded"); });`,
};

const FRAMES = `<iframe name=one src="http://127.0.0.1:PORT/d?n=one" width=300 height=100></iframe>
<iframe name=two src="http://127.0.0.1:PORT/d?n=two" width=200 height=80></iframe>
<iframe name=near src="/d?n=near&in=http://127.0.0.1:PORT/d?n=deep"></iframe>
<iframe name=holds src="http://127.0.0.1:PORT/d?n=holds&in=http://localhost:PORT/d?n=inner"></iframe>`;

const PAGE = `<!doctype html><title>clusters</title><script>COMMON</script>
<body><div></div><script>
const loads = [];
(async () => {
  // The cookies of the other origin are there before any frame asks for a document.
  await new Promise((r) => { const i = new Image(); i.onerror = r; i.src = B + "/image"; });
  document.querySelector("div").innerHTML = FRAMES;
  const all = [...document.querySelectorAll("iframe")];
  all.forEach((f) => f.addEventListener("load", () => loads.push(f.name)));
  await after("one", "two heard", "deep heard", "near loaded", "inner loaded", "holds loaded");
  says("loads", () => loads.splice(0).sort());
  says("inner", () => [seen(frames[3][0]), window.given?.of, seen(frames.near), seen(frames.one)]);
  says("storage", () => [sessionStorage.getItem("s"), localStorage.getItem("s")]);
  const kept = frames[3][0];
  all[3].contentWindow.location = B + "/d?n=holds2";
  await after("holds2");
  await later(200);
  says("a window whose container went", () => [kept.closed, kept.parent, kept.given?.of]);
  says("it loads", () => loads.splice(0));
  // One of two leaves its origin and comes back, and the other stays.
  all[0].src = "/d?n=mine";
  await after("mine loaded"); await later(200);
  says("mine", () => seen(frames.one)); says("it loads too", () => loads.splice(0));
  all[0].src = B + "/d?n=third";
  await after("third loaded"); await later(200);
  says("third", () => seen(frames[0])); says("and that", () => loads.splice(0));
  frames.near[0].postMessage("reloads", "*");
  await after("deep reloaded"); await later(200);
  says("nothing of that is a load here", () => loads.splice(0));
  frames.two.postMessage("goes", "*");
  await after("two again"); await later(200);
  says("two went by itself", () => loads.splice(0));
  all[0].remove();
  frames[0].postMessage("stays", "*");
  await after("two stays");
  says("length", () => length);
  await done();
})();
</script>`;
DOCUMENTS.holds2 = `done();`;
DOCUMENTS.mine = `addEventListener("load", async () => { says("windows", () => [seen(parent), frameElement?.name, parent.frames.near.mark]); await done("mine loaded"); });`;
DOCUMENTS.two += `addEventListener("message", async (e) => { if (e.data === "goes") location = "/d?n=again"; if (e.data === "reloads") { sessionStorage.setItem("reloads", own); location.reload(); } });
  if (sessionStorage.getItem("reloads") === own) { says("others", () => [seen(parent.frames[0]), seen(top)]); says("referrer", () => document.referrer); done(own + " reloaded"); }`;
DOCUMENTS.deep = DOCUMENTS.two;
DOCUMENTS.again = `says("others", () => [seen(parent.frames[0]), seen(parent.near[0]), parent.frames[0].eval("mark")]); const third = parent.frames[0];
  addEventListener("load", () => done("two again"));
  addEventListener("message", async () => { says("one that went", () => [third.closed, third.parent, third.mark]); says("deep still", () => seen(parent.near[0])); await done("two stays"); });`;

let said = new Map(), asked = [], port;
const filled = (text) => text.replaceAll('COMMON', () => COMMON).replaceAll('PORT', port);
const server = createServer((req, res) => {
  const url = new URL(req.url, 'http://x'), get = (name) => url.searchParams.get(name);
  if (url.pathname === '/favicon.ico') { res.writeHead(404); return res.end(); }
  if (url.pathname === '/said') { const [who, what] = JSON.parse(decodeURIComponent(url.search.slice(1))); said.set(who, what); return res.end(); }
  if (url.pathname === '/has') return res.end(JSON.stringify(url.search.slice(1).split(',').every((of) => said.has(decodeURIComponent(of)))));
  const fields = ['referer', 'cookie', 'sec-fetch-site', 'sec-fetch-storage-access'].map((name) => [name, req.headers[name]?.split('; ').sort().join('; ')]);
  for (const [name, value] of fields) asked.push([`${req.url}`, `${name}: ${value}`].map((of) => of.replaceAll(port, 'P')));
  const who = req.headers.host.startsWith('localhost') ? 'a' : 'b';
  res.writeHead(200, { 'content-type': 'text/html', 'cache-control': 'no-store', 'set-cookie': [`lax_${who}=1`, `none_${who}=1; SameSite=None; Secure`] });
  if (url.pathname === '/') return res.end(filled(PAGE.replace('FRAMES', () => JSON.stringify(FRAMES))));
  if (url.pathname === '/image') return res.end();
  const inside = url.search.split('&in=')[1];
  res.end(filled(`<!doctype html><body><script>COMMON</script><script>${DOCUMENTS[get('n')]}</script>${inside ? `<iframe src="${inside}"></iframe>` : ''}`));
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
port = String(server.address().port);
const seed = `http://localhost:${port}/`;
const ended = () => said.has('top');
const all = () => [...[...said].sort(([a], [b]) => (a < b ? -1 : 1)).flatMap(([who, what]) => what.map((of) => [who, ...of])), ...asked.toSorted()];
const c = launchChrome(args.chrome, seed, ['--no-proxy-server']);
for (const until = Date.now() + 20000; !ended() && Date.now() < until;) await new Promise((r) => setTimeout(r, 200));
const chrome = all(), isThere = ended();
await c.stop();
if (!args.host) { for (const of of chrome) console.log(JSON.stringify(of)); process.exit(); }
[said, asked] = [new Map(), []];
let host = null;
const last = await hostSession(args, seed, { done: () => { if (ended()) host ??= all(); return ended(); }, ms: 25000 });
host ??= all();
server.close();

const rows = [['every document of Chrome said something', isThere, `${chrome.length} things`]];
const key = (of) => JSON.stringify(of.slice(0, 2)), has = (list, of) => list.filter((one) => key(one) === key(of));
for (const of of new Map([...chrome, ...host].map((one) => [key(one), one])).values()) {
  const [want, got] = [chrome, host].map((list) => JSON.stringify(has(list, of)));
  rows.push([of.slice(0, 2).join(' ').slice(0, 90), want === got, want === got ? want.slice(0, 200) : `Chrome ${want}, host ${got}`]);
}
report(rows, last);
