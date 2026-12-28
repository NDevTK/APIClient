// What MessagePorts bring that documents of different origins have, against real Chrome's. One loopback server serves a page by the name localhost
// and two frames of 127.0.0.1. They send each other ports: with messages that wait, of the page's own and of each other, through ports, on to
// a worker, and once started. The page posts 24 MB to a port that starts late, and 6000 messages to a frame that is busy, which is far more than
// may be on its way at once: all of them come, in their order. Each document tells the server what it heard. Chrome loads the page headed from a fresh profile, then
// apiclient-host --seed on the same port, and what each heard is compared.
//
//   node testing/wire_ports_native.mjs --chrome <binary> --host <apiclient-host>
"use strict";
import { createServer } from 'node:http';
import { launchChrome } from './chrome_launch.mjs';
import { hostArguments, hostSession, report } from './host_session.mjs';

const args = hostArguments('wire_ports_native.mjs', ['chrome', 'host']);

/* `hears(port, name)` notes what comes to a port, as `shown` writes it. A document says its notes, by their names, once it was quiet
   and has the many messages and the much that are for it. */
const COMMON = `const heard = {}; let last = Date.now(), whole = [];
const shown = (v) => v instanceof MessagePort ? "port" : v instanceof ArrayBuffer ? "buffer " + new Uint8Array(v) : v && typeof v === "object" ? Object.entries(v).map(([k, of]) => k + ":" + shown(of)).join() : String(v);
const notes = (name, what) => { last = Date.now(); (heard[name] ??= []).push(what); };
const of = (e) => [shown(e.data), e.origin.replaceAll("PORT", "P"), e.source === null, e.ports.length, e.data && e.data.port ? e.data.port === e.ports[0] : "", e.isTrusted, Object.isFrozen(e.ports)].join(" ");
const hears = (port, name) => { port.onmessage = (e) => { notes(name, of(e)); if (e.data && e.data.then) hears(e.ports[0], e.data.then); if (e.data && e.data.answer) port.postMessage(name + " answers " + e.data.answer); }; };
const began = Date.now(), owed = () => ME === "left" && !(heard.many && heard.much) && Date.now() - began < 25000;
const ends = setInterval(() => { if (Date.now() - last > 3000 && !owed()) { clearInterval(ends); new Image().src = "http://localhost:PORT/said?" + encodeURIComponent(JSON.stringify([ME, Object.entries(heard).sort(([a], [b]) => a < b ? -1 : 1)])); } }, 100);
`;
const PAGE = `<!doctype html><title>ports</title><body><script>const ME = "page"; COMMON
let left, right, count = 0;
const buffer = new Uint8Array([1, 2, 3]).buffer;
addEventListener("message", (e) => {
  const { name, port } = e.data;
  notes("page from " + name, [e.origin.replaceAll("PORT", "P"), e.source !== null, e.ports.length, port === e.ports[0]].join(" "));
  if (name === "left waits") {
    hears(port, "the page's of left");
    port.postMessage("from the page"); port.postMessage(buffer, [buffer]); port.postMessage({ answer: "one" });
    notes("detached", buffer.byteLength);
    const c = new MessageChannel(); hears(c.port1, "the page's through a port");
    port.postMessage({ then: "left's through a port", port: c.port2 }, [c.port2]); c.port1.postMessage({ answer: "two" });
  }
  if (name === "right for left") { left.postMessage({ is: "right's", port }, "*", [port]); }
  if (name === "right started") {
    whole = []; let was = port; port.onmessage = (e) => { whole.push(e.data); if (e.data === 9) { was.onmessage = null; left.postMessage({ is: "started", port: was, whole }, "*", [was]); } };
  }
  if (name === "right closed") { port.onmessage = (e) => { notes("the page's of closed", e.data); port.postMessage("for nobody"); }; }
  if (name === "left is there" || name === "right is there") { if (++count === 2) begins(); }
});
const begins = () => {
  const c = new MessageChannel(); c.port1.postMessage("by the page before");
  left.postMessage({ is: "the page's for both", port: c.port2 }, "*", [c.port2]); right.postMessage({ is: "the page's for both", port: c.port1 }, "*", [c.port1]);
  const d = new MessageChannel(); hears(d.port1, "the page's of the worker"); d.port1.postMessage({ answer: "three" });
  left.postMessage({ is: "for the worker", port: d.port2 }, "*", [d.port2]);
  const e = new MessageChannel(); right.postMessage({ is: "a pair", ports: [e.port1, e.port2] }, "*", [e.port1, e.port2]);
  const f = new MessageChannel(); right.postMessage({ is: "for another origin", port: f.port2 }, "http://wrong.test", [f.port2]); f.port1.postMessage("for nobody");
  const g = new MessageChannel(), frame = document.createElement("iframe"); frame.src = "http://127.0.0.1:PORT/goes"; hears(g.port1, "the page's of one that goes");
  frame.onload = () => { frame.contentWindow.postMessage({ port: g.port2 }, "*", [g.port2]); g.port1.postMessage({ answer: "four" }); setTimeout(() => { frame.remove(); g.port1.postMessage("for nobody"); }, 700); };
  document.body.append(frame);
  setTimeout(() => {
    const h = new MessageChannel(), much = "x".repeat(1 << 20); left.postMessage({ is: "much", port: h.port2 }, "*", [h.port2]);
    for (let i = 0; i < 24; i++) h.port1.postMessage(i + " " + much);
    for (let i = 0; i < 6000; i++) left.postMessage({ is: "one of many", i, text: much.slice(0, 500) }, "*");
  }, 2000);
};
</script><iframe src="http://127.0.0.1:PORT/left"></iframe><iframe src="http://127.0.0.1:PORT/right"></iframe><script>[left, right] = [frames[0], frames[1]];</script>`;
const FRAMES = {
  left: `const own = new MessageChannel(); own.port1.postMessage("early one"); own.port1.postMessage({ early: "two" });
top.postMessage({ name: "left waits", port: own.port2 }, "*", [own.port2]); own.port1.postMessage("late"); hears(own.port1, "left's own");
const worker = new Worker("/worker.js"); worker.onmessage = (e) => notes("left's of the worker", shown(e.data));
let many = 0;
addEventListener("message", ({ data: { is, port, whole, i, text } }) => {
  if (is === "one of many") { if (i !== many++ || text.length !== 500) notes("many", "at " + i); if (many === 6000) notes("many", many); return; }
  if (is === "much") {
    for (const until = Date.now() + 700; Date.now() < until;);
    let count = 0; setTimeout(() => { port.onmessage = ({ data }) => { if (parseInt(data) !== count++ || data.length < 1 << 20) notes("much", "at " + count); if (count === 24) notes("much", count); }; }, 700);
    return;
  }
  if (is === "for the worker") return worker.postMessage({ port }, [port]);
  if (is === "started") { port.onmessage = (e) => { whole.push(e.data); if (e.data === 60) notes("a started port", whole.join() === [...Array(61).keys()].join()); }; return; }
  hears(port, "left's " + is); port.postMessage("by left"); port.postMessage({ answer: "left" });
});`,
  right: `const sends = (name) => { const c = new MessageChannel(); top.postMessage({ name, port: c.port2 }, "*", [c.port2]); return c.port1; };
const other = sends("right for left"); hears(other, "right's for left"); other.postMessage("by right"); other.postMessage({ answer: "right" });
const started = sends("right started"); let n = 0; const next = setInterval(() => { started.postMessage(n); if (n++ === 60) clearInterval(next); }, 5);
const closed = sends("right closed"); closed.postMessage("before it closed"); closed.close(); closed.postMessage("behind that");
addEventListener("message", ({ data: { is, port, ports } }) => {
  if (is === "a pair") { hears(ports[0], "one of a pair"); hears(ports[1], "the other"); ports[0].postMessage({ answer: "by one" }); return; }
  hears(port, "right's " + is); port.postMessage("by right"); port.postMessage({ answer: "right" });
});`,
  goes: 'addEventListener("message", ({ data: { port } }) => hears(port, "goes"));',
};
const WORKER = 'onmessage = ({ data: { port } }) => { port.onmessage = ({ data }) => { postMessage(["heard", JSON.stringify(data)].join()); port.postMessage("the worker answers"); }; port.postMessage("by the worker"); };';

let said = new Map(), port;
const server = createServer((req, res) => {
  const url = new URL(req.url, 'http://x'), name = url.pathname.slice(1);
  if (name === 'said') { const [who, what] = JSON.parse(decodeURIComponent(url.search.slice(1))); said.set(who, what); return res.end(); }
  if (name === 'favicon.ico') { res.writeHead(404); return res.end(); }
  if (name === 'worker.js') { res.writeHead(200, { 'content-type': 'text/javascript' }); return res.end(WORKER); }
  res.writeHead(200, { 'content-type': 'text/html', 'cache-control': 'no-store' });
  const is = name === '' ? PAGE : `<!doctype html><script>const ME = "${name}"; COMMON${FRAMES[name]}${name === 'goes' ? '' : `\ntop.postMessage({ name: "${name} is there" }, "*");`}</script>`;
  return res.end(is.replace('COMMON', () => COMMON).replaceAll('PORT', port));
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
port = String(server.address().port);
const seed = `http://localhost:${port}/`;
const ended = () => ['page', 'left', 'right'].every((who) => said.has(who));
const all = () => [...said].filter(([who]) => who !== 'goes').flatMap(([who, what]) => what.map(([of, heard]) => [`${who}: ${of}`, heard])).sort(([a], [b]) => (a < b ? -1 : 1));
const c = launchChrome(args.chrome, seed, ['--no-proxy-server']);
for (const until = Date.now() + 30000; !ended() && Date.now() < until;) await new Promise((r) => setTimeout(r, 200));
const chrome = all(), isThere = ended();
await c.stop();
said = new Map();
let host = null;
const last = await hostSession(args, seed, { done: () => { if (ended()) host ??= all(); return ended(); }, ms: 40000 });
host ??= all();
server.close();

const rows = [['all of Chrome said something', isThere, `${chrome.length} ports`]];
for (const name of new Set([...chrome, ...host].map(([name]) => name))) {
  const [want, got] = [chrome, host].map((list) => JSON.stringify(list.find(([of]) => of === name)?.[1] ?? null));
  rows.push([name, want === got, want === got ? want.slice(0, 200) : `Chrome ${want}, host ${got}`]);
}
report(rows, last);
