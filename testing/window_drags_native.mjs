// What the person drags in a page, against real Chrome's window: an element, a link, a selected text, in the page and in a frame of it, over what takes
// it and what does not, into a field and into a text that is written in; and files, texts and links that come from another program, into the page, a
// field for them and a frame of another origin. Each document says which events it hears of the drag and of the pointer, with what they carry, and Chrome says
// what the host is to say. What is given up, and that frame, have no Chrome beside them: its DevTools protocol has files over one document alone.
//
//   node testing/window_drags_native.mjs --chrome <binary> --host <apiclient-host> [--only <case,case>]
"use strict";
import { spawn } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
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
#t { left: 20px; top: 180px } #f { left: 300px; top: 180px; width: 150px } #e { left: 300px; top: 230px; width: 200px; height: 40px } #o, #m, #d { left: 300px; width: 250px; height: 30px } #o { top: 300px } #m { top: 340px } #d { top: 380px } iframe { left: 20px; top: 300px; width: 250px; height: 150px; border: 0 } #e a { position: static }</style>`;
/* Each event of a drag, of the pointer behind the press, and of what is written, with the clock that all documents have. */
const TELLS = `const own = location.pathname === "/f" ? "frame" : "page", lines = [];
const at = (of) => of ? of.id || of.nodeName : "";
const has = (of) => of ? [of.effectAllowed, of.dropEffect, [...of.types].join("+"), [...of.items].map((item) => [item.kind, item.type, item.kind === "file" ? item.getAsFile()?.name : ""].join(" ")).join("+"), [...of.files].map((file) => [file.name, file.type, file.size].join(" ")).join("+"), of.getData("text/plain")].join("|") : "";
const says = (line) => lines.push([performance.timeOrigin + performance.now(), own + " " + line]);
setInterval(() => { if (lines.length) navigator.sendBeacon("/said", JSON.stringify(lines.splice(0))); }, 50);
for (const kind of "pointerdown mousedown pointermove mousemove pointerup mouseup click pointercancel pointerout pointerover pointerleave pointerenter mouseout mouseover mouseleave mouseenter".split(" "))
  addEventListener(kind, (e) => says([kind, at(e.target), e.clientX + "," + e.clientY, e.buttons, at(e.relatedTarget)].join(" ")), true);
for (const kind of "dragstart drag dragenter dragover dragleave drop dragend".split(" "))
  addEventListener(kind, (e) => { says([kind, at(e.target), e.clientX + "," + e.clientY, e.buttons, has(e.dataTransfer), at(e.relatedTarget), e.cancelable].join(" ")); globalThis.does?.[kind]?.(e); }, true);
for (const kind of ["beforeinput", "input", "change"]) addEventListener(kind, (e) => says([kind, at(e.target), e.inputType, e.data, e.target.querySelector?.('a')?.outerHTML.replace(/:\\d+/g, ''), [...e.target.files ?? []].map((file) => file.name)].join(" ")), true);
if (location.search) globalThis.does = { dragover(e) { e.preventDefault(); } };
onmessage = (e) => (0, eval)(e.data);`;
const PAGE = `<!doctype html><title>drags</title>${STYLE}<div id=a draggable=true>A</div><div id=b>B</div><div id=c>C</div><a id=l href="/there?x=1&y=2">a link <b>here</b></a><img id=i alt=pic src="/i.svg">
<p id=t>some text to select</p><input id=f value=field><div id=e contenteditable>edit</div><input id=o type=file><input id=m type=file multiple><input id=d type=file disabled><iframe src="/f"></iframe><script>${TELLS}</script>`;
const FRAME = `<!doctype html>${STYLE}<div id=a draggable=true>A</div><div id=b>B</div><script>${TELLS}</script>`;

const TAKES = 'does = { dragover(e) { if (e.target.id === "b") e.preventDefault(); } }';
const MOVES = 'does = { dragstart(e) { e.dataTransfer.setData("text/plain", "mine"); e.dataTransfer.setData("x/y", "z"); e.dataTransfer.effectAllowed = "copyMove"; }, dragover(e) { if (e.target.id === "b") { e.preventDefault(); e.dataTransfer.dropEffect = "move"; } }, drop(e) { e.preventDefault(); } }';
const ACROSS = 'if (own === "page") document.querySelector("iframe").src = "http://b.test:" + location.port + "/f?takes"';
/* What the page is told first, and then the ways of the pointer: places, DOWN and UP, what it has from outside by CARRIES until FALLS, and OUTSIDE where
 * another program has what the page has dragged, and would do this with it, until one that names nothing. */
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
  files: [TAKES, ['CARRIES one.txt pic.png none', [40, 40], [210, 40], [220, 40], 'FALLS']],
  files_nobody: ['', ['CARRIES one.txt', [40, 40], [50, 40], 'FALLS']],
  files_in_field: ['', ['CARRIES one.txt', [310, 310], [320, 310], 'FALLS']],
  files_too_many: ['', ['CARRIES one.txt pic.png', [310, 310], [320, 310], 'FALLS']],
  files_in_several: ['', ['CARRIES one.txt pic.png', [310, 350], [320, 350], 'FALLS']],
  files_disabled: ['', ['CARRIES one.txt', [310, 390], [320, 390], 'FALLS']],
  files_in_text: ['', ['CARRIES one.txt', [310, 190], [320, 190], 'FALLS']],
  files_in_edited: ['', ['CARRIES one.txt', [310, 240], [320, 240], 'FALLS']],
  files_across: [ACROSS, ['CARRIES one.txt', [40, 40], [50, 420], [55, 420], 'FALLS']],
  texts: [TAKES, ['CARRIES text=words html=<b>words</b>', [40, 40], [210, 40], [220, 40], 'FALLS']],
  texts_in_field: ['', ['CARRIES text=words html=<b>words</b>', [310, 190], [320, 190], 'FALLS']],
  texts_in_edited: ['', ['CARRIES text=words html=<b>words</b>', [310, 240], [320, 240], 'FALLS']],
  texts_nobody: ['', ['CARRIES text=words', [40, 40], [50, 40], 'FALLS']],
  links: [TAKES, ['CARRIES link=/there', [40, 40], [210, 40], [220, 40], 'FALLS']],
  links_in_field: ['', ['CARRIES link=/there text=words', [310, 190], [320, 190], 'FALLS']],
  links_alone_in_field: ['', ['CARRIES link=/there', [310, 190], [320, 190], 'FALLS']],
  links_alone_in_edited: ['', ['CARRIES link=/there', [310, 240], [320, 240], 'FALLS']],
  links_in_edited: ['', ['CARRIES link=/there text=words', [310, 240], [320, 240], 'FALLS']],
  links_open: ['', ['CARRIES link=/there text=words', [40, 40], [50, 40], 'FALLS']],
  links_to_address: ['', ['CARRIES link=/there', [40, 40], [300, -22], 'FALLS', 'ENTER']],
  links_to_strip: ['', ['CARRIES link=/there', [40, 40], [500, -64], 'FALLS']],
  link_to_strip: ['', [[40, 130], 'DOWN', [50, 130], [500, -64], 'UP']],
  link_to_tab: ['', [[40, 130], 'DOWN', [50, 130], [120, -64], 'UP']],
  files_leave: [TAKES, ['CARRIES one.txt', [40, 40], [210, 40], 'CARRIES']],
  goes_out: [MOVES, [[40, 40], 'DOWN', [50, 45], [210, 50], 'OUTSIDE copy', 'UP']],
  comes_back: [MOVES, [[40, 40], 'DOWN', [50, 45], [210, 50], 'OUTSIDE copy', 'OUTSIDE', [220, 50], [225, 50], 'UP']],
  gives_up: [TAKES, [[40, 40], 'DOWN', [50, 45], [210, 50], [220, 50], 'ESCAPE', 'UP', [230, 60]]],
};
/* What the host alone says by one step or by all, where Chrome has not the like. On Windows a drag that stands still is told again soon, and falls with no button
 * down. */
const IS_WINDOWS = process.platform === 'win32';
const ALONE = {
  gives_up: ['"ESCAPE"', 'page drag a, page dragleave b, page dragend a 220,50 0 uninitialized|none||||  false, page pointerover b, page mouseout a, page mouseover b, page pointermove b, page mousemove b'],
  files_across: [null, 'page dragenter a, page dragover a, page dragleave a, frame dragenter HTML, frame dragover HTML, frame drop HTML 35,120 ' + (IS_WINDOWS ? 0 : 1) + ' all|copy|Files|file text/plain one.txt|one.txt text/plain 6|  true'],
  files_nobody: [null, 'page dragenter a, page dragover a, page dragleave a'],
  links_to_address: ['"ENTER"', 'page asks for it from site none, undefined'],
  links_to_strip: ['"FALLS"', 'page asks for it from site none, undefined'],
  link_to_strip: ['"UP"', 'page asks for it from site undefined, undefined'],
  link_to_tab: ['"UP"', 'page asks for it from site undefined, undefined'],
  goes_out: ['"UP"', 'page dragend a 210,50 0 copyMove|copy|text/plain+x/y|string text/plain +string x/y ||  false, page pointerover b, page mouseout a, page mouseover b, page pointermove b, page mousemove b'],
  comes_back: ['"UP"', 'page drop b 225,50 ' + (IS_WINDOWS ? 0 : 1) + ' copyMove|move|text/plain+x/y|string text/plain +string x/y ||mine  true, page dragend a 225,50 0 copyMove|move|text/plain+x/y|string text/plain +string x/y ||  false, page pointerover b, page mouseout a, page mouseover b, page pointermove b, page mousemove b'],
  files_leave: [null, `page dragenter a, page dragover a, page dragenter b, page dragleave a, ${IS_WINDOWS ? 'page dragover b, ' : ''}page dragleave b`],
};
const names = Object.keys(CASES).filter((name) => !args.only || args.only.split(',').includes(name));

/* The most that a step waits for a word of the page: of some there is none, and a machine with much to do has it come late. */
const LATE = 2000;
/* The most that the end of a drag may take, which comes in every case: in the system's loop Chrome says it with a later way of the pointer. */
const ENDS = 20000;
/** What the documents of a browser said by each step of each case. `does(step)` does one of the person's and `opens(address)` shows the page. */
async function drives({ opens, does, names }) {
  /* Each line with the time that the page has of it, and the step in which it came. */
  let said = [], at = 0;
  const server = createServer((req, res) => {
    if (req.url === '/said') { let body = ''; req.on('data', (d) => { body += d; }).on('end', () => { said.push(...JSON.parse(body).map((of) => [...of, at])); res.end(); }); return; }
    if (/^\/there\b/.test(req.url)) { said.push([Date.now(), `page asks for it from site ${req.headers['sec-fetch-site']}, ${req.headers.referer}`, at]); res.writeHead(200, { 'content-type': 'text/html' }).end('there'); return; }
    if (req.url === '/i.svg') { res.writeHead(200, { 'content-type': 'image/svg+xml' }).end('<svg xmlns="http://www.w3.org/2000/svg" width="60" height="40"><rect width="60" height="40"/></svg>'); return; }
    res.writeHead(200, { 'content-type': 'text/html' }).end(req.url.split('?')[0] === '/f' ? FRAME : `${PAGE}<script>addEventListener("load", () => { try { for (const of of [self, frames[0]]) of.postMessage(${JSON.stringify(CASES[req.url.slice(1)]?.[0] ?? '')}, "*"); } catch (e) { says(e.message); } says("ready"); });</script>`);
  });
  await new Promise((r) => server.listen(0, '127.0.0.1', r));
  const all = {};
  for (const name of names) {
    said = [];
    await opens(`http://a.test:${server.address().port}/${name}`);
    // The first start of a browser may take long.
    for (const end = Date.now() + 40000; !said.some(([, line]) => line === 'page ready') && Date.now() < end;) await nap(100);
    await nap(1500);
    await does([650, 20]);
    await nap(300);
    all[name] = [];
    said = [];
    const began = [];
    for (const its of CASES[name][1]) {
      const step = typeof its === 'string' ? its.replace('link=', `link=http://localhost:${server.address().port}`) : its;
      const count = said.length;
      at = began.push([step, Date.now()]) - 1;
      await does(step);
      await nap(250);
      for (const end = Date.now() + LATE; said.length === count && Date.now() < end;) await nap(50);
      // Of a drag that is under way its source hears the end, but for one that is gone, since its tab took the link.
      const has = (kind) => said.some(([, line]) => line.split(' ')[1] === kind);
      if (step === 'UP' && has('drag') && name !== 'link_to_tab') {
        for (const end = Date.now() + ENDS; !has('dragend') && Date.now() < end;) await nap(100);
        if (!has('dragend')) said.push([Date.now(), `page: no dragend within ${ENDS / 1000} s of the button`, at]);
      }
      // What comes of files is said late where the machine has much to do.
      for (const end = Date.now() + 5000; step === 'FALLS' && Date.now() < end && !said.slice(count).some(([, line]) => / (drop|dragleave) /.test(line));) await nap(100);
    }
    // On Windows Chrome is in the system's loop for a drag, and hands on what the page said of its beginning with a later way of the pointer: a line is of the
    // step in which the page said it, whenever it came.
    const stepOf = (time, came) => { while (came && time < began[came][1] - 100) came -= 1; return came; };
    for (const [i, [step]] of began.entries()) {
      const its = said.filter(([time, , came]) => i === stepOf(time, came));
      // Each document in the order of its own: two of them say things in one part of a millisecond.
      const own = (line) => (line.startsWith('page') ? 0 : 1);
      const lines = its.toSorted((a, b) => own(a[1]) - own(b[1]) || a[0] - b[0]).map(([, line]) => line.replace(/a\.test:\d+/, 'a.test'));
      all[name].push([JSON.stringify(step), lines]);
    }
  }
  server.close();
  server.closeAllConnections();
  return all;
}

/* The files that the person has in the other program, by their names. */
const FILES = mkdtempSync(join(tmpdir(), 'window-files-'));
for (const [name, text] of [['one.txt', 'hello\n'], ['pic.png', 'no picture'], ['none', 'x']]) writeFileSync(join(FILES, name), text);
const parts = (step) => step.split(' ').slice(1).map((of) => /^(text|html|link)=(.*)$/.exec(of)?.slice(1) ?? ['file', join(FILES, of)]);
const TYPES = { text: 'text/plain', html: 'text/html', link: 'text/uri-list' };

async function chromes() {
  const w = await chromeWindow(args.chrome, SIZE);
  let data = null, at = null;
  const drags = (type) => Promise.race([w.send('Input.dispatchDragEvent', { type, x: at[0], y: at[1], data }), nap(5000)]);
  const all = await drives({
    names: names.filter((name) => !(name in ALONE)),
    opens: (address) => { data = at = null; return w.send('Page.navigate', { url: address }); },
    does: async (step) => {
      if (step === 'FALLS') return drags('drop');
      if (`${step}`.startsWith('CARRIES')) { 
        const all = parts(step), files = all.filter(([form]) => form === 'file').map((of) => of[1]);
        data = { items: all.filter(([form]) => form !== 'file').map(([form, data]) => ({ mimeType: TYPES[form], data })), files, dragOperationsMask: 19 };
        return null;
      }
      if (!data) return Array.isArray(step) ? w.pointer.move(w.corner[0] + step[0], w.corner[1] + step[1]) : w.pointer.button(1, step === 'DOWN');
      const is_first = !at;
      at = step;
      // Over a window that they come to a system says both at once.
      if (is_first) await drags('dragEnter');
      return drags('dragOver');
    },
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
    },
    does: (step) => host.stdin.write(`${Array.isArray(step) ? `move ${step[0]} ${step[1] + TOP}` : step.startsWith('CARRIES') ? ['carries', ...parts(step).flat()].join(' ') : step.startsWith('OUTSIDE') ? step.toLowerCase() : { ESCAPE: 'key Escape Escape 27', ENTER: 'key Enter Enter 13 \\r', DOWN: 'press', UP: 'release', FALLS: 'fall' }[step]}\n`),
  });
  await ends();
  rmSync(profile, { recursive: true, force: true });
  return all;
}

/* A drag that stands still is told again and again, how often is of the clock: of what repeats the first is left. When Chrome has the pointer be on the
 * page again behind a drag is of its window's clock too, so what comes of that is told of the host alone, in `gives_up`. A move behind a press comes of no
 * hand: Windows says where the pointer is as another window of the browser's comes or goes, as that with the address of a link does. */
const compared = (steps) => {
  const last = new Map();
  let is_over = false;
  return steps.map(([step, lines]) => {
    const own = [];
    for (const line of lines) {
      // The last of its kind that this document said.
      const kind = /^\w+ drag(over)? /.exec(line)?.[0], again = kind && last.get(kind) === line;
      if (kind) last.set(kind, line);
      is_over ||= / dragend /.test(line);
      if (step === '"DOWN"' && / (pointer|mouse)move /.test(line)) continue;
      if (!again && !(is_over && / (pointer|mouse)(over|out|move) /.test(line))) own.push(line);
    }
    return [step, own];
  });
};
/* What each document heard from where the button was let go on is one row, in its order: in which step Chrome says it is the system's. */
const ended = (steps) => {
  const up = steps.findIndex(([step]) => step === '"UP"');
  if (up < 0) return steps;
  const lines = steps.slice(up).flatMap(([, all]) => all), isPage = (line) => line.startsWith('page');
  return [...steps.slice(0, up), ['"UP"', [...lines.filter(isPage), ...lines.filter((line) => !isPage(line))]]];
};
/* By the protocol files come over the page late, with no button down and no pointer behind them, and leave it at a place: all of a case is one row. */
const whole = (steps) => {
  const lines = steps.flatMap(([, all]) => all).filter((line) => !/ (pointer|mouse)\w+ /.test(line));
  const plain = lines.map((line) => line.replace(/(drag\w+|drop) (\w+) (\d+,\d+) \d/, (_, kind, at, place) => [kind, at, kind === 'drop' ? place : ''].join(' ')));
  return plain.filter((line, i) => !/ dragover /.test(line) || line !== plain[i - 1]);
};
const [chrome, found] = await Promise.all([chromes(), hosts()]);
rmSync(FILES, { recursive: true, force: true });
const rows = [];
for (const name of names) {
  if (name in ALONE) {
    const [at, wanted] = ALONE[name];
    const first = found[name].findIndex(([step]) => !at || step === at), before = found[name].slice(0, first).flatMap(([, all]) => all);
    const lines = found[name].filter(([step]) => !at || step === at).flatMap(([, all]) => all).filter((line) => at || / (drag\w*|drop) /.test(line));
    const short = (line) => line.split(' ').slice(0, 3).join();
    const repeats = (line, i) => /^\w+ dragover /.test(line) && [...before, ...lines.slice(0, i)].some((of) => short(of) === short(line)) || /^\w+ drag /.test(line) && lines.slice(0, i).some((of) => short(of) === short(line));
    const got = lines.filter((line, i) => !repeats(line, i)).map((line) => (/dragend|drop|asks/.test(line) ? line : line.split(' ').slice(0, 3).join(' '))).join(', ');
    rows.push([name, got.endsWith(wanted), got.endsWith(wanted) ? got : `${wanted} is wanted; host ${got}`]);
    continue;
  }
  if (/^(files|texts|links)/.test(name)) {
    const [of, got] = [chrome[name], found[name]].map((steps) => whole(steps).join('; '));
    rows.push([name, of === got && / dragenter /.test(of), of === got ? of : `Chrome ${of}\n      host   ${got}`]);
    continue;
  }
  const host = ended(compared(found[name]));
  for (const [i, [step, lines]] of ended(compared(chrome[name])).entries()) {
    const [of, got] = [lines.join('; '), host[i][1].join('; ')];
    rows.push([`${name}: ${i} ${step}`, of === got, of === got ? `${lines.length} events` : `Chrome ${of}\n      host   ${got}`]);
  }
}
report(rows, last);
