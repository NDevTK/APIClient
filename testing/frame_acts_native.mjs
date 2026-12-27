// Where the focus and the keys go among documents of different origins, against real Chrome's. One loopback server serves a page by the name a.test
// with frames of b.test and c.test, and in the former one of d.test. Scripts of each move the focus, then the person types and goes on with Tab.
// Each document notes the events that it hears and what it says of the focus after each step, and tells the server, which compares what each
// noted. Chrome is driven by its DevTools protocol, and apiclient-host by a window without a screen.
//
//   node testing/frame_acts_native.mjs --chrome <binary> --host <apiclient-host>
"use strict";
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { launchChrome } from './chrome_launch.mjs';
import { hostArguments, hostSession, report } from './host_session.mjs';

const args = hostArguments('frame_acts_native.mjs', ['chrome', 'host']);

/* `run` of a message is what a document is to do, and `state` has it note how it is, and those in it. */
const NOTES = `let noted = [];
const notes = (what) => { noted.push(what); };
const id = (t) => t === window ? "window" : t === document ? "document" : t ? t.localName + (t.id ? "#" + t.id : "") : "none";
for (const kind of ["keydown", "keypress", "keyup", "input", "change", "focus", "focusin", "blur", "focusout", "click"])
  addEventListener(kind, (e) => notes([kind, id(e.target), id(e.relatedTarget), e.key ?? "", e.isTrusted].join(" ")), true);
addEventListener("message", ({ data: { run, state } }) => {
  if (run) (0, eval)(run);
  if (state) {
    if (state === "it begins") noted = [];
    notes(["--", state, id(document.activeElement), document.hasFocus(), navigator.userActivation.hasBeenActive].join(" "));
    for (const f of document.querySelectorAll("iframe")) f.contentWindow.postMessage({ state }, "*");
    if (state === "the end") setTimeout(() => fetch("http://a.test:PORT/said", { method: "POST", mode: "no-cors", body: JSON.stringify([NAME, noted]) }), 300);
  }
});`;
const PAGES = {
  page: `<!doctype html><title>acts</title><body style="margin:0"><script>NOTES</script><input id=a><iframe id=f src="http://b.test:PORT/frame"></iframe><iframe id=g src="http://c.test:PORT/other"></iframe><input id=z><script>
const [f, g] = document.querySelectorAll("iframe"), runs = (f, run) => f.contentWindow.postMessage({ run }, "*");
const STEPS = [
  ["it begins", () => {}],
  ["a frame", () => runs(f, 'document.querySelector("#i").focus()')],
  ["one in it", () => runs(f, 'document.querySelector("#n").contentWindow.postMessage({ run: "document.querySelector(\\\\"#k\\\\").focus()" }, "*")')],
  ["the page", () => document.querySelector("#a").focus()],
  ["focus of a frame", () => f.focus()],
  ["focus of a window", () => g.contentWindow.focus()],
  ["focus of its parent", () => runs(g, "parent.focus()")],
  ["blur of a frame", () => f.blur()],
  ["focus and window.focus", () => { f.focus(); setTimeout(focus, 150); }],
  ["a frame inside", () => runs(f, 'document.querySelector("#n").focus()')],
  ["a frame again", () => runs(f, 'document.querySelector("#i").focus()')],
];
let next = 0;
const steps = () => {
  const [name, does] = STEPS[next++] ?? [];
  if (!does) return fetch("/ready");
  does(); setTimeout(() => { postMessage({ state: name }, "*"); setTimeout(steps, 200); }, 400);
};
addEventListener("load", () => setTimeout(steps, 500));
addEventListener("keyup", (e) => { if (e.key === "q") postMessage({ state: "the end" }, "*"); });
</script>`,
  frame: `<!doctype html><script>NOTES</script><input id=i><iframe id=n src="http://d.test:PORT/nested"></iframe><input id=j>`,
  nested: '<!doctype html><script>NOTES</script><button id=k>k</button>',
  other: '<!doctype html><script>NOTES</script><p>nothing to stop at</p>',
};
/* What the person does, as the script of a window has it. */
const KEYS = { Tab: 9, Enter: 13, Shift: 16 };
const ACTS = ['key y', 'key Tab', 'key Enter', 'key Tab', 'key Tab', 'key x', 'down Shift', 'key Tab', 'up Shift', 'key Tab', 'key q'];
const act = (of) => { const [kind, key] = of.split(' '); return { kind, key, code: key in KEYS ? (key === 'Shift' ? 'ShiftLeft' : key) : `Key${key.toUpperCase()}`, number: KEYS[key] ?? key.toUpperCase().charCodeAt(0), text: key === 'Enter' ? '\r' : key in KEYS ? '' : key }; };

let said = new Map(), isReady = false, port;
const server = createServer((req, res) => {
  const body = [];
  req.on('data', (of) => body.push(of)).on('end', () => {
    const name = req.url.slice(1) || 'page';
    if (name === 'said') { const [who, what] = JSON.parse(Buffer.concat(body)); said.set(who, what); return res.end(); }
    if (name === 'ready') isReady = true;
    if (!(name in PAGES)) { res.writeHead(404); return res.end(); }
    res.writeHead(200, { 'content-type': 'text/html', 'cache-control': 'no-store' });
    return res.end(PAGES[name].replace('NOTES', () => NOTES).replaceAll('NAME', JSON.stringify(name)).replaceAll('PORT', port));
  });
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
port = String(server.address().port);
const seed = `http://a.test:${port}/`;
const nap = (ms) => new Promise((r) => setTimeout(r, ms)), ended = () => said.size === Object.keys(PAGES).length;
const until = async (what, ms) => { for (const end = Date.now() + ms; !what() && Date.now() < end;) await nap(100); return what(); };

/* Chrome's page by its DevTools protocol. */
const devtools = 20000 + (process.pid % 20000);
const c = launchChrome(args.chrome, 'about:blank', ['--no-proxy-server', '--host-resolver-rules=MAP * 127.0.0.1', '--site-per-process', `--remote-debugging-port=${devtools}`]);
let target = null;
await until(() => { fetch(`http://127.0.0.1:${devtools}/json`).then((r) => r.json()).then((all) => { target ??= all.find((of) => of.type === 'page'); }, () => {}); return target; }, 30000);
const socket = new WebSocket(target.webSocketDebuggerUrl);
await new Promise((r) => { socket.onopen = r; });
let count = 0;
const waits = new Map();
socket.onmessage = ({ data }) => { const { id, result } = JSON.parse(data); waits.get(id)?.(result); };
const send = (method, params = {}) => new Promise((r) => { waits.set(++count, r); socket.send(JSON.stringify({ id: count, method, params })); });
await send('Page.bringToFront');
await send('Page.navigate', { url: seed });
await until(() => isReady, 30000);
let isShifted = false;
for (const { kind, key, code, number, text } of ACTS.map(act)) {
  for (const type of kind === 'key' ? ['keyDown', 'keyUp'] : [kind === 'down' ? 'keyDown' : 'keyUp']) {
    if (key === 'Shift') isShifted = type === 'keyDown';
    await send('Input.dispatchKeyEvent', { type, key, code, windowsVirtualKeyCode: number, modifiers: isShifted ? 8 : 0, ...(type === 'keyDown' && text ? { text } : {}) });
    await nap(300);
  }
}
await until(ended, 10000);
const chrome = said, isThere = ended();
await c.stop();

[said, isReady] = [new Map(), false];
const dir = mkdtempSync(join(tmpdir(), 'frame-acts-')), script = join(dir, 'script');
const lines = ACTS.map(act).flatMap(({ kind, key, code, number, text }) => (kind === 'key' ? ['down', 'up'] : [kind]).flatMap((half) => [`${half} ${key} ${code} ${number} ${text.replace('\r', '\\r')}`.trim(), 'wait 300']));
// The keys go to the page once the panel beside it is shut.
writeFileSync(script, ['wait 1000', 'key F12 F12 123', 'wait 13000', ...lines, 'wait 60000'].join('\n') + '\n');
const last = await hostSession(args, seed, { done: ended, ms: 60000, extra: ['--scripted-window', script] });
server.close();
rmSync(dir, { recursive: true, force: true });

const rows = [['each document of Chrome noted something', isThere, `${chrome.size} documents`]];
for (const name of Object.keys(PAGES)) {
  const [want, got] = [chrome, said].map((of) => of.get(name) ?? []);
  const at = want.findIndex((of, i) => of !== got[i]);
  const differs = at < 0 && want.length === got.length ? null : Math.max(at, 0);
  rows.push([name, differs === null, differs === null ? `${want.length} notes` : `from ${differs}: Chrome ${JSON.stringify(want.slice(differs, differs + 12))}, host ${JSON.stringify(got.slice(differs, differs + 12))}`]);
}
report(rows, last);
