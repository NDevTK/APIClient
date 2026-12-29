// The documents of a page's frames that are of another origin, against real Chrome's over HTTP/1.1. One loopback server serves a page by the name
// localhost that holds frames of 127.0.0.1, of `data:` and `blob:` addresses and in sandboxes: some that refuse to be framed, some that fail, some with
// another frame inside. Each document says itself to the server what it finds: its origin, its windows, its size, its cookies and its
// storage, since no script of the page can see that. Chrome loads it headed from a fresh profile, then apiclient-host --seed on the same port,
// and what is compared is what each document said, the fields of each request, and which containers heard `load`. The same then for a page
// whose own policy puts it in a sandbox, with what it holds.
//
//   node testing/wire_frames_native.mjs --chrome <binary> --host <apiclient-host>
"use strict";
import { createServer } from 'node:http';
import { launchChrome } from './chrome_launch.mjs';
import { hostArguments, hostSession, report } from './host_session.mjs';

const args = hostArguments('wire_frames_native.mjs', ['chrome', 'host']);

/* What a document says of itself, by the name that it was given. PORT stands for the server's. */
const TELLS = `const said = [], own = document.currentScript.dataset.name, port = "PORT", top_ = "http://localhost:" + port;
const plain = (v) => String(v).replaceAll(port, "P").replace(/[0-9a-f]{8}-[0-9a-f-]{27}/g, "U");
const says = (what, f) => { try { const v = f(); said.push([what, plain(v)]); } catch (e) { said.push([what, e.name, e.message.replaceAll(port, "P")]); } };
// Of a window of its own origin it finds all properties, and those that nobody built differ.
const sees = (() => { try { return !!top.document; } catch { return false; } })();
says("origin", () => [origin, location.origin, plain(location.href).slice(0, 60)]);
says("domain", () => document.domain);
says("ancestors", () => location.ancestorOrigins.length + " " + [...location.ancestorOrigins]);
says("referrer", () => document.referrer);
says("base", () => plain(document.baseURI).slice(0, 60));
says("windows", () => [parent === self, top === self, parent === top, window.frameElement, parent.closed, self.length]);
says("around it", () => parent.document);
says("name", () => name);
const cookies = () => document.cookie.split("; ").filter((of) => !/^(own|wide)_/.test(of) || of.endsWith("_" + own + "=1")).sort();
says("cookie", cookies);
says("sets a cookie", () => { document.cookie = "own_" + own + "=1"; document.cookie = "wide_" + own + "=1; SameSite=None; Secure"; return cookies(); });
says("storage", () => { localStorage.setItem(own, 1); sessionStorage.setItem("s", 1); return [localStorage.getItem(own), sessionStorage.length]; });
says("secure", () => isSecureContext);
says("other windows", () => [parent.length, top.length, top[0] === top.plain, top.frames.length, 1 in top, "plain" in top, "nothing" in parent, !sees && Object.keys(top).length]);
says("no such window", () => top.nothing);
says("no such place", () => top[99]);
// How many of the frames are among them depends on how soon Chrome's processes hear of each other.
if (!sees) says("keys", () => Reflect.ownKeys(top).map(String).filter((of) => !/^\\d+$/.test(of)));
says("a wrong target", () => parent.postMessage(1, "nothing"));
const heard = [];
addEventListener("message", (e) => heard.push([JSON.stringify(e.data), e.origin.replaceAll(port, "P"), e.source === parent, e.source === top, e.ports.length].join()));
parent.postMessage({ who: own, when: new Date(5), bytes: new Uint8Array([1, 2]), map: new Map([[1, { own }]]), blob: new Blob(["xy"]) }, "*");
for (const n of [1, 2, 3]) top.postMessage({ who: own + " to top", n }, top_);
top.postMessage({ who: own + " to nobody" }, "http://wrong.test");
top.postMessage({ who: own + " to its own" });
addEventListener("load", () => setTimeout(() => { says("loaded", () => [document.readyState, matchMedia("(max-width: 320px)").matches, ...(top === self ? [] : [innerWidth, innerHeight, document.documentElement.clientWidth])]);
  // What is said again until it is loaded counts once.
  said.push(["hears", ...new Set(heard.sort())]);
  new Image().src = top_ + "/said?" + encodeURIComponent(JSON.stringify([own, said])); }, 1000));`;
const tells = (name) => `<script data-name="${name}" src="http://127.0.0.1:PORT/tells.js"></script>`;

const FRAMES = `<iframe name=plain src="http://127.0.0.1:PORT/frame?plain"></iframe>
<iframe class=wide src="http://127.0.0.1:PORT/frame?wide" referrerpolicy=no-referrer></iframe>
<iframe class=hidden src="http://127.0.0.1:PORT/frame?hidden"></iframe>
<iframe src="/moves?http://127.0.0.1:PORT/frame?moved"></iframe>
<iframe src="http://127.0.0.1:PORT/frame?nested&inner=http://localhost:PORT/frame?within"></iframe>
<iframe sandbox="allow-scripts" src="/frame?sandboxed"></iframe>
<iframe sandbox="allow-scripts allow-same-origin" src="http://127.0.0.1:PORT/frame?allowed"></iframe>
<iframe sandbox src="http://127.0.0.1:PORT/frame?still"></iframe>
<iframe sandbox="allow-scripts" srcdoc='${tells('srcdoc')}<img src="/image?srcdoc">'></iframe>
<iframe src='data:text/html,${tells('data')}'></iframe>
<iframe src="http://127.0.0.1:PORT/frame?refused&xfo=DENY"></iframe>
<iframe src="http://127.0.0.1:PORT/frame?ancestors&csp=frame-ancestors 'self'"></iframe>
<iframe src="http://127.0.0.1:PORT/frame?both&xfo=DENY&csp=frame-ancestors *"></iframe>
<iframe src="http://127.0.0.1:PORT/frame?empty&status=204"></iframe>
<iframe src="http://127.0.0.1:PORT/frame?policed&holds&csp=img-src 'self' http://localhost:PORT/said"></iframe>
<iframe src="/frame?alone&csp=sandbox allow-scripts"></iframe>
<iframe sandbox="allow-same-origin" src="/frame?quiet"></iframe>
<iframe src="http://127.0.0.1:PORT/frame?missing&status=404"></iframe>
<iframe src="/frame?near&csp=sandbox allow-scripts allow-same-origin"></iframe>
<iframe data-blob='${tells('blob')}<img src="http://localhost:PORT/image?blob"><iframe src="http://127.0.0.1:PORT/frame?deep"></iframe>'></iframe>
<iframe sandbox="allow-scripts" data-blob='${tells('blob alone')}<img src="http://localhost:PORT/image?blob_alone">'></iframe>
<iframe sandbox="allow-scripts allow-same-origin" data-blob='${tells('blob allowed')}'></iframe>`;

const PAGE = `<!doctype html><title>frames</title><body style="width: 700px">
<style>iframe { width: 310px; height: 120px; border: 3px solid } .hidden { display: none } .wide { width: 50%; height: 90px }</style>
<div></div>
<script>
const first = new Image(), heard = [], told = [];
const inner = (f) => { try { return f.contentWindow[0]; } catch { return undefined; } };
const place = (of) => of === null ? null : [...document.querySelectorAll("iframe")].findIndex((f) => f.contentWindow === of || inner(f) === of);
addEventListener("message", (e) => {
  const { who, n, when, bytes, map, blob } = e.data;
  told.push([who, n, place(e.source), e.origin.replaceAll("PORT", "P"), e.isTrusted, when?.getTime(), bytes?.join(), map && [...map].join(), blob?.size].join());
  if (n) return;
  e.source.postMessage({ back: who }, e.origin === "null" ? "*" : e.origin);
  e.source.postMessage("for nobody", "http://wrong.test");
});
first.onerror = () => {
  document.querySelector("div").innerHTML = FRAMES;
  const all = [...document.querySelectorAll("iframe")];
  all.forEach((f, i) => f.addEventListener("load", () => heard.push(i)));
  // The one that is near sets a cookie that the pictures of these are asked with.
  const blobs = () => { for (const f of all) if (f.dataset.blob) f.src = URL.createObjectURL(new Blob([f.dataset.blob], { type: "text/html" })); };
  all.find((f) => f.src.includes("?near")).addEventListener("load", blobs, { once: true });
  setInterval(() => all[4].contentWindow[0]?.postMessage("from above", "*"), 200);
  setTimeout(() => {
  const seen = all.map((f) => { try { return [f.contentDocument === null, f.contentWindow.closed, f.contentWindow.length].join(); } catch (e) { return e.name; } });
  fetch("/said?" + encodeURIComponent(JSON.stringify(["the page", [["heard load", heard.sort((a, b) => a - b)], ["hears", ...told.filter((of) => !of.includes("to top")).sort()], ["hears in order", ...told.filter((of) => of.includes("to top")).sort((a, b) => a.split(",")[0] < b.split(",")[0] ? -1 : a.split(",")[0] > b.split(",")[0] ? 1 : 0)], ["sees", seen], ["ancestors", location.ancestorOrigins.length]]])));
  }, 3500);
};
first.src = "http://127.0.0.1:PORT/image?first";
</script>`;

const FIELDS = /^(host|referer|origin|cookie|sec-fetch-.*|upgrade-insecure-requests|accept):/i;
let said = new Map(), asked = [], port;
const filled = (text) => text.replaceAll('PORT', port);
const server = createServer((req, res) => {
  const url = new URL(req.url, 'http://x'), get = (name) => url.searchParams.get(name);
  if (url.pathname === '/favicon.ico') { res.writeHead(404); return res.end(); }
  if (url.pathname === '/said') { const [who, what] = JSON.parse(decodeURIComponent(url.search.slice(1))); said.set(who, what); return res.end(); }
  if (url.pathname === '/tells.js') { res.writeHead(200, { 'content-type': 'text/javascript' }); return res.end(filled(TELLS)); }
  const fields = [];
  for (let i = 0; i < req.rawHeaders.length; i += 2) {
    const name = req.rawHeaders[i], value = req.rawHeaders[i + 1];
    // Which documents were there before is a race.
    fields.push(`${name}: ${name.toLowerCase() === 'cookie' ? value.split('; ').filter((of) => !of.startsWith('wide_')).sort().join('; ') : value}`);
  }
  for (const of of ['is asked', ...fields.filter((of) => FIELDS.test(of))]) asked.push([`${req.method} ${req.url}`, of].map((of) => of.replaceAll(port, 'P')));
  const who = req.headers.host.startsWith('localhost') ? 'top' : 'other';
  const head = { 'content-type': 'text/html', 'cache-control': 'no-store', 'set-cookie': [`lax_${who}=1`, `none_${who}=1; SameSite=None; Secure`] };
  if (url.pathname === '/') { res.writeHead(200, head); return res.end(filled(PAGE.replace('FRAMES', () => JSON.stringify(FRAMES).replaceAll('</', '<\\/')))); }
  if (url.pathname === '/moves') { res.writeHead(302, { location: req.url.slice('/moves?'.length) }); return res.end(); }
  if (url.pathname === '/image') { res.writeHead(404, { 'set-cookie': head['set-cookie'] }); return res.end(); }
  if (get('xfo')) head['x-frame-options'] = get('xfo');
  if (get('csp')) head['content-security-policy'] = get('csp');
  const own = [...url.searchParams.keys()][0];
  const held = `<iframe sandbox="allow-scripts" srcdoc='${tells(`${own} inside`)}<img src="/image?${own}_inside"><img src="http://localhost:PORT/image?${own}_other">'></iframe>`;
  const status = Number(get('status') ?? 200), inner = get('inner');
  res.writeHead(status, head);
  if (status === 204) return res.end();
  res.end(filled(`<!doctype html>${tells(own)}${inner ? `<iframe src="${inner}"></iframe>` : ''}${get('holds') === null ? '' : held}<img src="/image?${own}" onerror="new Image().src = '/image?${own}_ran'"><noscript><img src="/image?${own}_noscript"></noscript>`));
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
port = String(server.address().port);
/* Each address with how many documents of it say something, in any order. Of the first's a frame is refused, two have no document, and one
   runs no script. */
const SEEDS = [['/', 21], ['/frame?tab&holds&inner=http://localhost:PORT/frame?below&csp=sandbox%20allow-scripts', 3]];
const all = () => [...[...said].sort(([a], [b]) => (a < b ? -1 : 1)).flatMap(([who, what]) => what.map((of) => [who, ...of])), ...asked.map(([of, field]) => [of, ...field.split(/: (.*)/)]).toSorted()];
const key = (of) => JSON.stringify(of.slice(0, 2)), has = (list, of) => list.filter((one) => key(one) === key(of));
const rows = [];
let last;
for (const [address, count] of SEEDS) {
  const seed = filled(`http://localhost:PORT${address}`), ended = () => said.size === count;
  [said, asked] = [new Map(), []];
  const c = launchChrome(args.chrome, seed, ['--no-proxy-server']);
  for (const until = Date.now() + 20000; !ended() && Date.now() < until;) await new Promise((r) => setTimeout(r, 200));
  const chrome = all(), isThere = ended();
  await c.stop();
  [said, asked] = [new Map(), []];
  let host = null;
  last = await hostSession(args, seed, { done: () => { if (ended()) host ??= all(); return ended(); }, ms: 20000 });
  host ??= all();
  rows.push([`every document of ${address} said something in Chrome`, isThere, `${chrome.length} things`]);
  for (const of of new Map([...chrome, ...host].map((one) => [key(one), one])).values()) {
    const [want, got] = [chrome, host].map((list) => JSON.stringify(has(list, of)));
    rows.push([of.slice(0, 2).join(' ').slice(0, 90), want === got, want === got ? want.slice(0, 200) : `Chrome ${want}, host ${got}`]);
  }
}
server.close();
report(rows, last);
