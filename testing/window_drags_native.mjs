// What the person drags in a page, against real Chrome's window: an element, a link, a selected text, in the page and in a frame of it, over what takes
// it and what does not, into a field and into a text that is written in. Each document says which events it hears of the drag and of the pointer, with
// what they carry, and Chrome says what the host is to say. Escape, which gives a drag up, has no Chrome beside it.
//
//   node testing/window_drags_native.mjs --chrome <binary> --host <apiclient-host> [--only <case,case>]
"use strict";
import { spawn } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { chromeWindow } from './chrome_window.mjs';
import { hostArguments, killsLate, report } from './host_session.mjs';
import { TOP } from './window_places.mjs';

const args = hostArguments('window_drags_native.mjs', ['chrome', 'host'], ' [--only <case,case>]');
const SIZE = [700, 500];
const nap = (ms) => new Promise((r) => setTimeout(r, ms));

const STYLE = `<style>body { margin: 0; font: 16px Arial } div, p, input, a, img, iframe { position: absolute; margin: 0 } #a, #b, #c { width: 100px; height: 60px; background: #ccf }
#a { left: 20px; top: 20px } #b { left: 200px; top: 20px } #c { left: 380px; top: 20px } #l { left: 20px; top: 120px } #i { left: 200px; top: 110px; width: 60px; height: 40px }
#t { left: 20px; top: 180px } #f { left: 300px; top: 180px; width: 150px } #e { left: 300px; top: 230px; width: 200px; height: 40px } iframe { left: 20px; top: 300px; width: 250px; height: 150px; border: 0 }</style>`;
/* Each event of a drag, of the pointer behind the press, and of what is written, with the clock that all documents have. */
const TELLS = `const own = location.pathname === "/f" ? "frame" : "page", lines = [];
const at = (of) => of ? of.id || of.nodeName : "";
const has = (of) => of ? [of.effectAllowed, of.dropEffect, [...of.types].join("+"), of.items.length, of.getData("text/plain")].join("|") : "";
const says = (line) => lines.push([performance.timeOrigin + performance.now(), own + " " + line]);
setInterval(() => { if (lines.length) navigator.sendBeacon("/said", JSON.stringify(lines.splice(0))); }, 50);
for (const kind of "pointerdown mousedown pointermove mousemove pointerup mouseup click pointercancel pointerout pointerover pointerleave pointerenter mouseout mouseover mouseleave mouseenter".split(" "))
  addEventListener(kind, (e) => says([kind, at(e.target), e.clientX + "," + e.clientY, e.buttons, at(e.relatedTarget)].join(" ")), true);
for (const kind of "dragstart drag dragenter dragover dragleave drop dragend".split(" "))
  addEventListener(kind, (e) => { says([kind, at(e.target), e.clientX + "," + e.clientY, e.buttons, has(e.dataTransfer), at(e.relatedTarget), e.cancelable].join(" ")); globalThis.does?.[kind]?.(e); }, true);
for (const kind of ["beforeinput", "input"]) addEventListener(kind, (e) => says([kind, at(e.target), e.inputType, e.data].join(" ")), true);
onmessage = (e) => (0, eval)(e.data);`;
const PAGE = `<!doctype html><title>drags</title>${STYLE}<div id=a draggable=true>A</div><div id=b>B</div><div id=c>C</div><a id=l href="/there?x=1&y=2">a link <b>here</b></a><img id=i alt=pic src="/i.svg">
<p id=t>some text to select</p><input id=f value=field><div id=e contenteditable>edit</div><iframe src="/f"></iframe><script>${TELLS}</script>`;
const FRAME = `<!doctype html>${STYLE}<div id=a draggable=true>A</div><div id=b>B</div><script>${TELLS}</script>`;

const TAKES = 'does = { dragover(e) { if (e.target.id === "b") e.preventDefault(); } }';
const MOVES = 'does = { dragstart(e) { e.dataTransfer.setData("text/plain", "mine"); e.dataTransfer.setData("x/y", "z"); e.dataTransfer.effectAllowed = "copyMove"; }, dragover(e) { if (e.target.id === "b") { e.preventDefault(); e.dataTransfer.dropEffect = "move"; } }, drop(e) { e.preventDefault(); } }';
/* What the page is told first, and then the ways of the pointer: places, DOWN and UP. */
const CASES = {
  near: ['', [[40, 40], 'DOWN', [42, 40], [43, 42], 'UP']],
  nobody: ['', [[40, 40], 'DOWN', [50, 45], [150, 50], [210, 50], [220, 50], [395, 50], [400, 50], 'UP', [405, 60]]],
  takes: [TAKES, [[40, 40], 'DOWN', [50, 45], [210, 50], [220, 50], [225, 50], 'UP', [230, 60]]],
  moves: [MOVES, [[40, 40], 'DOWN', [50, 45], [210, 50], [220, 50], [225, 50], 'UP', [230, 60]]],
  refuses: ['does = { dragstart(e) { e.preventDefault(); } }', [[40, 40], 'DOWN', [50, 45], [60, 45], [210, 50], 'UP', [230, 60]]],
  wrong: ['does = { dragstart(e) { e.dataTransfer.effectAllowed = "link"; }, dragover(e) { e.preventDefault(); e.dataTransfer.dropEffect = "copy"; } }', [[40, 40], 'DOWN', [50, 45], [210, 50], [220, 50], [225, 50], 'UP', [230, 60]]],
  link: [TAKES, [[40, 130], 'DOWN', [50, 130], [210, 50], [220, 50], [225, 50], 'UP']],
  link_in_field: ['', [[40, 130], 'DOWN', [50, 130], [330, 190], [335, 190], [336, 190], 'UP']],
  text: ['getSelection().setBaseAndExtent(t.firstChild, 5, t.firstChild, 9)', [[70, 190], 'DOWN', [75, 190], [330, 190], [332, 190], [334, 190], 'UP']],
  text_of_field: ['f.focus(); f.setSelectionRange(0, 3)', [[308, 192], 'DOWN', [318, 192], [310, 240], [312, 240], [313, 240], 'UP']],
  within_field: ['f.focus(); f.setSelectionRange(0, 2)', [[308, 192], 'DOWN', [318, 192], [334, 192], [336, 192], [337, 192], 'UP']],
  into_frame: ['does = { dragover(e) { e.preventDefault(); } }', [[40, 40], 'DOWN', [50, 45], [50, 420], [55, 420], [56, 420], [230, 40], [231, 40], [232, 40], 'UP']],
  out_of_frame: [TAKES, [[60, 340], 'DOWN', [70, 340], [210, 50], [220, 50], [225, 50], 'UP']],
  scrolls: ['document.body.insertAdjacentHTML("beforeend", "<div id=s style=\'left: 520px; top: 20px; width: 120px; height: 100px; overflow: auto\'><div id=n style=\'width: 90px; height: 170px\'></div></div>"); does = { dragend() { says("scrolled " + s.scrollTop); } }', [[40, 40], 'DOWN', [50, 45], [560, 60], [560, 110], [561, 110], [562, 110], 'UP']],
  gives_up: [TAKES, [[40, 40], 'DOWN', [50, 45], [210, 50], [220, 50], 'ESCAPE', 'UP', [230, 60]]],
};
const GIVES_UP = 'page drag a, page dragleave b, page dragend a 220,50 0 uninitialized|none||0|  false, page pointerover b, page mouseout a, page mouseover b, page pointermove b, page mousemove b';
const names = Object.keys(CASES).filter((name) => !args.only || args.only.split(',').includes(name));

/** What the documents of a browser said by each step of each case. `does(step)` does one of the person's and `opens(address)` shows the page. */
async function drives({ opens, does, names }) {
  let said = [];
  const server = createServer((req, res) => {
    if (req.url === '/said') { let body = ''; req.on('data', (d) => { body += d; }).on('end', () => { said.push(...JSON.parse(body)); res.end(); }); return; }
    if (req.url === '/i.svg') { res.writeHead(200, { 'content-type': 'image/svg+xml' }).end('<svg xmlns="http://www.w3.org/2000/svg" width="60" height="40"><rect width="60" height="40"/></svg>'); return; }
    res.writeHead(200, { 'content-type': 'text/html' }).end(req.url === '/f' ? FRAME : `${PAGE}<script>addEventListener("load", () => { try { for (const of of [self, frames[0]]) of.postMessage(${JSON.stringify(CASES[req.url.slice(1)]?.[0] ?? '')}, "*"); } catch (e) { says(e.message); } });</script>`);
  });
  await new Promise((r) => server.listen(0, '127.0.0.1', r));
  const all = {};
  for (const name of names) {
    await opens(`http://a.test:${server.address().port}/${name}`);
    await nap(1500);
    await does([650, 20]);
    await nap(300);
    all[name] = [];
    for (const step of CASES[name][1]) {
      said = [];
      await does(step);
      await nap(250);
      // Each document in the order of its own: two of them say things in one part of a millisecond.
      const own = (line) => (line.startsWith('page') ? 0 : 1);
      const lines = said.toSorted((a, b) => own(a[1]) - own(b[1]) || a[0] - b[0]).map(([, line]) => line.replace(/a\.test:\d+/, 'a.test'));
      all[name].push([JSON.stringify(step), lines]);
    }
  }
  server.close();
  server.closeAllConnections();
  return all;
}

async function chromes() {
  const w = await chromeWindow(args.chrome, SIZE);
  const all = await drives({
    names: names.filter((name) => name !== 'gives_up'),
    opens: (address) => w.send('Page.navigate', { url: address }),
    does: (step) => (Array.isArray(step) ? w.pointer.move(w.corner[0] + step[0], w.corner[1] + step[1]) : w.pointer.button(1, step === 'DOWN')),
  });
  await w.stop();
  return all;
}

const last = { code: '0', text: '' };
async function hosts() {
  const profile = mkdtempSync(join(tmpdir(), 'window-drags-'));
  const env = Object.fromEntries(Object.entries(process.env).filter(([k]) => !/^https?_proxy$/i.test(k)));
  let host = null;
  const ends = async () => {
    host.stdin.end('close\n');
    const kill = killsLate(host, 20000), code = await host.ended;
    clearTimeout(kill);
    if (code !== '0') last.code = code;
  };
  const all = await drives({
    names,
    opens: async (address) => {
      if (host) await ends();
      const own = spawn(args.host, ['--user-data-dir', profile, '--host-resolver-rules', 'MAP * 127.0.0.1', '--disable-solver', `--window-size=${SIZE[0]},${SIZE[1] + TOP}`, '--scripted-window', '-', '--seed', address], { stdio: ['pipe', 'ignore', 'pipe'], env });
      own.stderr.on('data', (d) => { last.text = (last.text + d).slice(-100000); });
      own.stdin.on('error', () => { /* it ended, which `close` reads */ });
      own.ended = new Promise((r) => own.on('close', (code, signal) => r(signal ?? String(code))));
      host = own;
      await nap(1500);
    },
    does: (step) => host.stdin.write(Array.isArray(step) ? `move ${step[0]} ${step[1] + TOP}\n` : step === 'ESCAPE' ? 'key Escape Escape 27\n' : step === 'DOWN' ? 'press\n' : 'release\n'),
  });
  await ends();
  rmSync(profile, { recursive: true, force: true });
  return all;
}

/* A drag that stands still is told again and again, how often is of the clock: of what repeats the first is left. When Chrome has the pointer be on the
 * page again behind a drag is of its window's clock too, so what comes of that is told of the host alone, in `gives_up`. */
const compared = (steps) => {
  const kept = [];
  let is_over = false;
  return steps.map(([step, lines]) => {
    const own = [];
    for (const line of lines) {
      const again = /^\w+ drag(over)? /.test(line) && kept.slice(-2).includes(line);
      if (!again) kept.push(line);
      is_over ||= / dragend /.test(line);
      if (!again && !(is_over && / (pointer|mouse)(over|out|move) /.test(line))) own.push(line);
    }
    return [step, own];
  });
};
const [chrome, found] = await Promise.all([chromes(), hosts()]);
const rows = [];
for (const name of names) {
  if (name === 'gives_up') {
    const [, lines] = found[name].find(([step]) => step === '"ESCAPE"');
    const repeats = (line, i) => /^page drag(over)? /.test(line) && i > 0 && lines.slice(0, i).includes(line);
    const got = lines.filter((line, i) => !repeats(line, i)).map((line) => (/dragend/.test(line) ? line : line.split(' ').slice(0, 3).join(' '))).join(', ');
    rows.push([name, got.endsWith(GIVES_UP), got.endsWith(GIVES_UP) ? got : `${GIVES_UP} is wanted; host ${got}`]);
    continue;
  }
  const host = compared(found[name]);
  for (const [i, [step, lines]] of compared(chrome[name]).entries()) {
    const [of, got] = [lines.join('; '), host[i][1].join('; ')];
    rows.push([`${name}: ${i} ${step}`, of === got, of === got ? `${lines.length} events` : `Chrome ${of}\n      host   ${got}`]);
  }
}
report(rows, last);
