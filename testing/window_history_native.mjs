// The one session history of a page and of the frames in it, against real Chrome's. One loopback server serves each case by the name a.localhost,
// with frames of the same origin and of b.localhost. Scripts of the page and of its frames go elsewhere or make entries, the person presses the
// Back and Forward buttons, and each document says what it finds: that it was loaded, `popstate`, `hashchange`, `history.length` and
// `history.state`. Both browsers are pressed as a person does it: Chrome's window on an X server, and apiclient-host's by --scripted-window.
//
//   node testing/window_history_native.mjs --chrome <binary> --host <apiclient-host> [--only <case,case>]
"use strict";
import { spawn } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { chromeWindow } from './chrome_window.mjs';
import { hostArguments, killsLate, report } from './host_session.mjs';
import { BACK, FORWARD, TOP, click, command, go } from './window_places.mjs';

const args = hostArguments('window_history_native.mjs', ['chrome', 'host'], ' [--only <case,case>]');
const SIZE = [900, 520], SPOT = [600, 440];
/* Where Chrome 159 has its buttons in a window that begins at the corner of the screen, from where its page begins and from the upper edge. */
const CHROME = { BACK: [23, 63], FORWARD: [57, 63] };
const nap = (ms) => new Promise((r) => setTimeout(r, ms));

/* What each document says of itself, and what it does that it is sent. */
const TELLS = `const own = new URLSearchParams(location.search), n = own.get("n") ?? "top", v = own.get("v") ?? "1";
const says = (what) => { fetch("/said", { method: "POST", keepalive: true, body: JSON.stringify(n + v + location.hash + " " + what + " " + history.length + " " + JSON.stringify(history.state)) }); };
addEventListener("load", () => setTimeout(() => says("loaded")));
addEventListener("popstate", (e) => says("popstate " + JSON.stringify(e.state)));
addEventListener("hashchange", () => says("hashchange"));
addEventListener("message", (e) => { try { eval(e.data); } catch (x) { says("threw " + x.message); } });`;
/* The page around all does what the server answers, one after the other. */
const DOES = `(async () => { for (;;) { const code = await (await fetch("/next")).text(); try { (0, eval)(code); } catch (e) { says("threw " + e.message); } } })();`;

/* The step that has a script run in a frame. */
const run = (frame, code) => `document.getElementById("${frame}").contentWindow.postMessage(${JSON.stringify(code)}, "*")`;
const to = (n, v) => `location = "/f?n=${n}&v=${v}"`;
const NEAR = '<iframe id=near src="A/f?n=near&v=1"></iframe>', FAR = '<iframe id=far src="B/f?n=far&v=1"></iframe>';
const PUSH = (n) => `history.pushState(${n}, "", "#${n}")`;

/* The markup of each case and its steps: a script, BACK, FORWARD, a CLICK of the person in the page, or an address that they type. The person
 * clicks before each script of the first ones: their Back passes over what nobody asked for, which the last ones are about. */
const ACTED = {
  near: [NEAR, run('near', to('near', 2)), 'BACK', 'FORWARD', 'BACK'],
  far: [FAR, run('far', to('far', 2)), 'BACK', 'FORWARD', 'BACK'],
  near_hash: [NEAR, run('near', 'location.hash = "x"'), 'BACK', 'FORWARD'],
  far_hash: [FAR, run('far', 'location.hash = "x"'), 'BACK', 'FORWARD'],
  near_push: [NEAR, run('near', 'history.pushState({ a: 1 }, "", "#p")'), 'BACK', 'FORWARD'],
  far_push: [FAR, run('far', 'history.pushState({ a: 1 }, "", "#p")'), 'BACK', 'FORWARD'],
  src: [NEAR + FAR, 'near.src = "A/f?n=near&v=2"', 'far.src = "B/f?n=far&v=2"', 'BACK', 'BACK', 'FORWARD', 'FORWARD'],
  cross: [NEAR, 'near.src = "B/f?n=far&v=2"', 'BACK', 'FORWARD', 'BACK'],
  replace: [NEAR + FAR, run('near', 'location.replace("/f?n=near&v=2")'), run('far', 'location.replace("/f?n=far&v=2")')],
  removed: [NEAR, run('near', to('near', 2)), 'near.remove()', 'BACK', 'FORWARD'],
  removed_far: [FAR, run('far', to('far', 2)), 'far.remove()', 'BACK', 'FORWARD'],
  after_removed: [NEAR + FAR, run('near', to('near', 2)), 'near.remove()', run('far', to('far', 2)), 'BACK', 'BACK', 'FORWARD', 'FORWARD', 'document.body.insertAdjacentHTML("beforeend", \'<iframe id=near src="A/f?n=near&v=2"></iframe>\')', 'BACK'],
  moved: [NEAR, run('near', to('near', 2)), 'document.body.append(near)', 'BACK', 'FORWARD'],
  mixed: [NEAR, run('near', to('near', 2)), 'history.pushState(7, "", "#top")', run('near', to('near', 3)), 'BACK', 'BACK', 'BACK', 'FORWARD', 'FORWARD', 'FORWARD'],
  truncated: [NEAR + FAR, run('near', to('near', 2)), run('far', to('far', 2)), 'BACK', 'BACK', run('far', to('far', 3)), 'BACK'],
  leaves: [NEAR + FAR, run('near', to('near', 2)), run('far', to('far', 2)), 'location = "/?n=other"', 'BACK', 'BACK', 'BACK', 'FORWARD', 'FORWARD', 'FORWARD'],
  reload: [NEAR + FAR, run('near', to('near', 2)), run('far', to('far', 2)), 'location.reload()', 'BACK', 'BACK'],
  reload_frame: [NEAR, run('near', to('near', 2)), run('near', 'location.reload()'), 'BACK'],
  own_back: [NEAR + FAR, run('near', to('near', 2)), run('far', to('far', 2)), run('near', 'history.back()'), run('far', 'history.back()'), 'history.forward()', 'history.go(1)'],
  two: [NEAR + FAR, run('near', to('near', 2)), run('far', to('far', 2)), 'history.go(-2)', 'history.go(2)'],
  blank: ['<iframe id=e></iframe>', 'e.src = "A/f?n=near&v=2"', 'e.src = "B/f?n=far&v=2"', 'BACK', 'FORWARD'],
  srcdoc: ['<iframe id=near srcdoc="<p>one"></iframe>', 'near.src = "A/f?n=near&v=2"; near.removeAttribute("srcdoc")', 'BACK', 'FORWARD'],
  added: ['', 'document.body.insertAdjacentHTML("beforeend", \'<iframe id=near src="A/f?n=near&v=2"></iframe>\')', 'near.contentWindow.location = "/f?n=near&v=3"', 'BACK', 'FORWARD', 'location = "/?n=other"', 'BACK'],
  nested: ['<iframe id=outer src="A/f?n=outer&v=1&in"></iframe>', 'outer.contentWindow.frames[0].location = "/f?n=inner&v=2"', 'outer.contentWindow.location = "/f?n=outer&v=2"', 'BACK', 'BACK', 'FORWARD'],
  nested_far: ['<iframe id=outer src="B/f?n=outer&v=1&in"></iframe>', run('outer', 'frames[0].location = "A/f?n=inner&v=2"'), run('outer', to('outer', 2)), 'BACK', 'BACK', 'FORWARD'],
  same: [NEAR, run('near', to('near', 1)), run('near', to('near', 2)), run('near', to('near', 2)), 'BACK'],
  states: [NEAR + FAR, 'history.replaceState("a", "")', run('far', 'history.pushState("f", "", "#f")'), run('near', to('near', 2)), 'history.replaceState("b", "")', run('far', 'history.replaceState("g", "")'), 'BACK', 'BACK', 'FORWARD', 'FORWARD'],
  state_left: [NEAR + FAR, run('near', 'history.pushState({ a: 1 }, "", "#p")'), run('far', 'history.pushState({ b: 1 }, "", "#q")'), 'location = "/?n=other"', 'BACK', 'BACK', 'BACK'],
  none: [NEAR + FAR, run('near', 'location = "/none"'), run('far', 'location = "/none"'), run('near', 'location = "about:blank"'), 'BACK'],
  at_once: [NEAR + FAR, run('near', 'for (let i = 1; i < 4; i++) history.pushState(i, "")'), run('near', 'history.back(); history.back()'), run('near', 'history.forward(); history.forward()'), run('near', 'history.back(); history.forward()')],
  first: ['<iframe id=e></iframe>', 'e.contentWindow.history.pushState(1, "")', 'e.src = "A/f?n=near&v=2"'],
  led: [FAR, 'far.contentWindow.location.replace("B/f?n=far&v=2")', 'far.contentWindow.location = "B/f?n=far&v=3"', 'BACK'],
  sandboxed: ['<iframe id=near sandbox="allow-scripts" src="B/f?n=near&v=1"></iframe><iframe id=far src="B/f?n=far&v=1"></iframe>', PUSH(1), run('far', to('far', 2)), run('near', 'history.back()'), run('near', 'history.pushState(1, "")'), run('near', 'history.back()'), run('near', 'history.go(-2)')],
  many: [NEAR, run('near', 'for (let i = 0; i < 60; i++) history.pushState(i, "")'), run('near', to('near', 2)), 'history.go(-3)', 'history.go(-60)', 'history.go(-46)'],
};
const PASSED = {
  not_asked: ['', '/?n=b', PUSH(1), PUSH(2), 'BACK', 'FORWARD'],
  asked: ['', '/?n=b', 'CLICK', PUSH(1), PUSH(2), 'BACK', 'BACK', 'FORWARD', 'BACK'],
  asked_late: ['', '/?n=b', PUSH(1), PUSH(2), 'CLICK', 'BACK', 'BACK', 'BACK'],
  leaves_by_itself: ['', '/?n=b', 'location = "/?n=c"', 'BACK', 'FORWARD'],
  leaves_twice: ['', '/?n=b', 'CLICK', 'location = "/?n=c"', 'location = "/?n=d"', 'BACK', 'BACK'],
  other_origin: ['', '/?n=b', 'CLICK', 'location = "B/?n=c"', 'location = "/?n=d"', 'BACK', 'BACK'],
  went_back: ['', '/?n=b', 'CLICK', PUSH(1), 'BACK', PUSH(3), 'BACK'],
  frame_by_itself: ['', '/?s=near', run('near', to('near', 2)), 'BACK', 'FORWARD'],
  frame_asked: ['', '/?s=near', 'CLICK', run('near', to('near', 2)), 'BACK', 'BACK'],
};
const CASES = Object.fromEntries([
  ...Object.entries(ACTED).map(([name, [markup, ...steps]]) => [name, [markup, ...steps.flatMap((step) => (/^(BACK|FORWARD)$/.test(step) ? [step] : ['CLICK', step]))]]),
  ...Object.entries(PASSED),
]);
/* The person closes the window and has the tabs of it again, AGAIN: no Chrome beside it, and what the documents say is what they say in `state_left`. */
CASES.last_session = [NEAR + FAR, 'CLICK', run('near', to('near', 2)), 'CLICK', run('far', 'history.pushState({ b: 1 }, "", "#q")'), 'AGAIN', 'BACK', 'BACK'];
const AGAIN = ['far1#q loaded 3 {"b":1}, near2 loaded 3 null, top1 loaded 3 null, top1 stands 3 null', 'far1 hashchange 3 null, far1 popstate null 3 null, top1 stands 3 null', 'near1 loaded 3 null, top1 stands 3 null'];
const names = Object.keys(CASES).filter((name) => !args.only || args.only.split(',').includes(name));

/** What a browser's documents said behind each step of each case, by its server. `does(step)` does one of the person's, and `begins(address)` has
 *  the browser show a first page in a tab without a history. */
async function drives({ begins, does, names }) {
  let said = [], waits = null, port = 0;
  const filled = (text) => text.replaceAll('"A/', `"http://a.localhost:${port}/`).replaceAll('"B/', `"http://b.localhost:${port}/`).replaceAll('\\"A/', `\\"http://a.localhost:${port}/`);
  const server = createServer((req, res) => {
    const url = new URL(req.url, 'http://x'), get = (name) => url.searchParams.get(name);
    if (url.pathname === '/said') { let body = ''; req.on('data', (d) => { body += d; }).on('end', () => { said.push(JSON.parse(body)); res.end(); }); return; }
    if (url.pathname === '/next') { waits = res; return; }
    if (url.pathname === '/favicon.ico') { res.writeHead(404); res.end(); return; }
    said.push(`${req.method} ${req.url}`);
    if (url.pathname === '/none') { res.writeHead(204); res.end(); return; }
    res.writeHead(200, { 'content-type': 'text/html', 'cache-control': 'no-cache' });
    const is_top = url.pathname === '/', inner = url.searchParams.has('in') ? '<iframe src="/f?n=inner&v=1"></iframe>' : '';
    res.end(`<!doctype html><title>of the case</title><body>${is_top ? filled(CASES[get('s')]?.[0] ?? '') : inner}<script>${TELLS}${is_top ? DOES : ''}</script>`);
  });
  await new Promise((r) => server.listen(0, '127.0.0.1', r));
  port = server.address().port;
  /* Until nobody said anything for a while. */
  const quiet = async () => { for (let last = -1, i = 0; last !== said.length && i < 40; i++) { last = said.length; await nap(400); } };
  const all = {};
  for (const name of names) {
    const home = `http://a.localhost:${port}`;
    [said, waits] = [[], null];
    await begins(`${home}/?s=${name}`);
    for (let i = 0; !waits && i < 200; i++) await nap(100);
    await quiet();
    const rows = [['is there', said]];
    for (const step of CASES[name].slice(1)) {
      said = [];
      if (/^(BACK|FORWARD|CLICK|AGAIN|\/.*)$/.test(step)) await does(step, home); else { const at = waits; waits = null; at?.end(filled(step)); }
      if (step === 'CLICK') { await nap(200); continue; }
      await quiet();
      for (let i = 0; !waits && i < 50; i++) await nap(100);
      const at = waits; waits = null; at?.end('says("stands")');
      for (let i = 0; !said.some((of) => / stands /.test(of)) && i < 50; i++) await nap(100);
      rows.push([step, said]);
    }
    all[name] = rows.map(([step, of]) => [step, of.toSorted().join(', ')]);
  }
  server.close();
  server.closeAllConnections();
  return all;
}

async function chromes() {
  const w = await chromeWindow(args.chrome, SIZE, ['--disable-features=BackForwardCache']);
  const press = async (x, y) => { await w.pointer.move(x, y); await nap(80); await w.pointer.button(1, true); await nap(40); await w.pointer.button(1, false); };
  const all = await drives({
    names: names.filter((of) => of !== 'last_session'),
    begins: async (address) => { await w.send('Page.navigate', { url: 'about:blank' }); await nap(500); await w.send('Page.resetNavigationHistory'); await w.send('Page.navigate', { url: address }); },
    does: (step, home) => (step === 'CLICK' ? press(w.corner[0] + SPOT[0], w.corner[1] + SPOT[1]) : CHROME[step] ? press(w.corner[0] + CHROME[step][0], CHROME[step][1]) : w.send('Page.navigate', { url: home + step })),
  });
  await w.stop();
  return all;
}

const profiles = [], last = { code: '0', text: '' };
let host = null;
const env = Object.fromEntries(Object.entries(process.env).filter(([k]) => !/^https?_proxy$/i.test(k)));
function starts(profile, seed) {
  const own = spawn(args.host, ['--user-data-dir', profile, '--host-resolver-rules', 'MAP * 127.0.0.1', '--disable-solver', '--scripted-window', '-', ...seed], { stdio: ['pipe', 'ignore', 'pipe'], env });
  own.stderr.on('data', (d) => { last.text = (last.text + d).slice(-100000); });
  own.stdin.on('error', () => { /* it ended, which `close` reads */ });
  own.ended = new Promise((r) => own.on('close', (code, signal) => r(signal ?? String(code))));
  host = own;
}
async function ends() {
  host.stdin.end('close\n');
  const kill = killsLate(host, 20000), code = await host.ended;
  clearTimeout(kill);
  if (code !== '0') last.code = code;
}
async function hosts() {
  const write = (acts) => host.stdin.write(`${acts.join('\n')}\n`);
  const again = async (home) => {
    await ends();
    starts(profiles.at(-1), ['--restore-last-session', '--seed', `${home}/f?n=b`]);
    await nap(2500);
    write(command('key 1 Digit1 49'));
  };
  const all = await drives({
    names,
    begins: async (address) => {
      if (host) await ends();
      profiles.push(mkdtempSync(join(tmpdir(), 'history-')));
      starts(profiles.at(-1), ['--seed', address]);
    },
    does: async (step, home) => (step === 'AGAIN' ? again(home) : write(step === 'BACK' ? BACK : step === 'FORWARD' ? FORWARD : step === 'CLICK' ? click(SPOT[0], TOP + SPOT[1]) : go(home + step))),
  });
  await ends();
  return all;
}

const [chrome, found] = await Promise.all([chromes(), hosts()]);
for (const of of profiles) rmSync(of, { recursive: true, force: true });
/* Chrome's tab begins with an `about:blank`, which counts as one until there are as many as there may be. */
const less = (text) => text.replace(/ (\d+) (?=\S+(?:, |$))/g, (_, count) => ` ${count === '50' ? 50 : count - 1} `);
const rows = [];
for (const [i, want] of names.includes('last_session') ? AGAIN.entries() : []) {
  const [step, said] = found.last_session.at(i - 3), got = said.split(', ').filter((of) => !/^GET|^b1/.test(of)).join(', ');
  rows.push([`last_session: ${step}`, got === want, got === want ? got : `${want} is wanted; host ${got}`]);
}
for (const name of Object.keys(chrome)) {
  for (const [i, [step, want]] of chrome[name].entries()) {
    const [of, got] = [less(want), found[name][i][1]];
    rows.push([`${name}: ${step.slice(0, 70)}`, of === got, of === got ? got : `Chrome ${of}; host ${got}`]);
  }
}
report(rows, last);
