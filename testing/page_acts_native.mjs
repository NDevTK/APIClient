// What a person does on a page shows: apiclient-host --scripted-window turns the wheel, presses keys, types and follows a link
// on a long page, two requests of which are never answered and one refused, and the time from each act to its picture (or its
// request) is the row's value.
//
//   node testing/page_acts_native.mjs --host <apiclient-host> --engine <qjs.cwasm> [--saved <dir>] [--limit <seconds>] [--log <file>]
//
// `--engine-native <program>` in place of `--engine` runs the development vehicle. `--saved` names a real page kept on disk, to
// be served as its own origin: index.json maps each address to {file, status, type}, the page first. A row fails when nothing
// came within the limit, 10 s by default. Beside the time stand, on Linux, the processor time the page's own engines spent
// from the act to its picture, which two builds are compared by, and the load of the machine, which the time follows.
"use strict";
import { spawn } from 'node:child_process';
import { mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { getPriority, loadavg, tmpdir } from 'node:os';
import { dirname, join } from 'node:path';

const args = { limit: '10' };
for (let i = 2; i < process.argv.length; i += 2) args[process.argv[i].replace(/^--/, '')] = process.argv[i + 1];
const engine = args.engine ? ['--engine', args.engine] : ['--engine-native', args['engine-native']];
if (!args.host || !engine[1]) {
  console.log('usage: node testing/page_acts_native.mjs --host <apiclient-host> --engine <qjs.cwasm> [--saved <dir>] [--limit <seconds>] [--log <file>]');
  process.exit(2);
}

// The page's side: where a line of text, a text field and a link to another page stand now, told each second it changed and
// after each scroll, and what its field holds.
const PROBE = `<script>(()=>{let told='';const tell=()=>{const at={y:Math.round(scrollY)};
const free=(e)=>{const r=e.getBoundingClientRect(),x=Math.round(r.left+Math.min(r.width/2,60)),y=Math.round(r.top+Math.min(r.height/2,12));
return r.width>20&&r.height>8&&y>5&&y<innerHeight-10&&x>5&&x<innerWidth-10&&e.contains(document.elementFromPoint(x,y))&&[x,y]};
const first=(q,ok)=>{for(const e of document.querySelectorAll(q)){const p=(!ok||ok(e))&&free(e);if(p)return p}};
at.text=first('p,h1,h2,li',(e)=>!e.querySelector('a'));at.field=first('input[type=text],input[type=search],input:not([type])');
at.link=first('a[href]',(e)=>e.origin===location.origin&&e.pathname!==location.pathname);
const now=JSON.stringify(at);if(now!==told)navigator.sendBeacon('/__at',told=now)};
setInterval(tell,1000);let due=0;addEventListener('scroll',()=>{clearTimeout(due);due=setTimeout(tell,100)});
addEventListener('input',(e)=>navigator.sendBeacon('/__typed',e.target.value))})()</script>`;
const line = (i, k) => `Line ${k} of part ${i} has <a href="/p/${i}/${k}">a link</a>, <b>bold <i>and slanted</i></b> words and <code>code()</code>. `;
const PAGE = `<!doctype html><title>a long page</title><style>body{margin:0 0 0 220px;font:16px/24px sans-serif}nav{position:sticky;top:0;float:left;margin-left:-200px;width:180px}
section>div{border-bottom:1px solid #aaa;padding:4px}h2{margin:12px 0}</style><h1>A long page of plain words</h1><img src="http://refused.test/a.png"><input size=30><nav><ul>${
  Array.from({ length: 30 }, (_, i) => `<li><a href="#s${i}">Part ${i}</a></li>`).join('')}</ul></nav>${
  Array.from({ length: 60 }, (_, i) => `<section id=s${i}><h2>Part ${i}</h2>${Array.from({ length: 6 }, (_, k) => `<div><p>${line(i, k).repeat(4)}</p></div>`).join('')}</section>`).join('\n')}
<script>new Image().src='/never.png';fetch('/never').catch(()=>{});const titled=setInterval(()=>{document.title='a long page '+Date.now()%100},500);addEventListener('input',()=>clearInterval(titled));setInterval(()=>{},100)</script>`;

const saved = args.saved ? JSON.parse(readFileSync(join(args.saved, 'index.json'))) : { 'http://page.test/': null };
const first = Object.keys(saved)[0], origin = new URL(first).origin;
const elsewhere = Object.keys(saved).filter((u) => u.startsWith('http') && !u.startsWith(origin)).sort((a, b) => b.length - a.length);
// Every address of another origin becomes one of this server's.
const rewritten = (s) => {
  for (const u of elsewhere) for (const said of [u, u.replace(/&/g, '&amp;'), u.replace(/^https:/, '')]) s = s.split(said).join(`/__u/${saved[u].file}`);
  return s.split(origin).join('');
};
let places = null, typed = null;
const asked = [];
const server = createServer((req, res) => {
  let body = '';
  req.on('data', (d) => { body += d; });
  req.on('end', () => {
    asked.push(req.url);
    if (req.url === '/__at') places = JSON.parse(body);
    if (req.url === '/__typed') typed = body;
    if (req.url.startsWith('/__at') || req.url.startsWith('/__typed')) { res.writeHead(204); return res.end(); }
    const page = req.url === '/';
    if (page && !args.saved) { res.writeHead(200, { 'Content-Type': 'text/html' }); return res.end(PAGE + PROBE); }
    const it = page ? saved[first] : req.url.startsWith('/__u/') ? Object.values(saved).find((v) => v?.file === req.url.slice(5)) : saved[origin + req.url];
    // What was not kept is never answered, as a slow server's reply is not here yet.
    if (!it || it.status !== '200') return;
    let bytes = readFileSync(join(args.saved, it.file));
    if (/html|css/.test(it.type)) bytes = rewritten(bytes.toString());
    if (page) bytes += PROBE;
    res.writeHead(200, { 'Content-Type': it.type });
    res.end(bytes);
  });
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));

const dir = mkdtempSync(join(tmpdir(), 'page-acts-'));
const net = join(dirname(args.host), 'apiclient-net-process' + (process.platform === 'win32' ? '.exe' : ''));
// No name leads off this machine, so a kept page's own addresses ask nobody.
const host = spawn(args.host, [...engine, '--host-resolver-rules', 'MAP * 127.0.0.1', '--net-process', net, '--user-data-dir', join(dir, 'profile'), '--scripted-window', '-',
                               '--seed', `http://127.0.0.1:${server.address().port}/`],
                   { stdio: ['pipe', 'ignore', 'pipe'], env: { ...process.env, NO_PROXY: '127.0.0.1', no_proxy: '127.0.0.1' } });
let err = '', gone = null;
host.stderr.on('data', (d) => { err += d; });
const ended = new Promise((r) => host.on('close', (c, sig) => r(gone = sig || String(c))));
const settles = async (met, ms) => {
  for (const end = Date.now() + ms; !met() && gone === null && Date.now() < end;) await new Promise((r) => setTimeout(r, 20));
  return met();
};
const LEFT = 0, TOP = 75, WIDTH = 1400, HEIGHT = 825;   // the page's place in the window
/** The pixels of each painting that changed the page, in order. */
const changes = () => [...err.matchAll(/^\[window\] @CHANGED (\d+) of \d+\n/gm)].map((m) => Number(m[1]));
const limit = Number(args.limit) * 1000;
let failed = false;
const row = (what, ok, detail) => {
  failed ||= !ok;
  console.log(`  ${ok ? 'PASS' : 'FAIL'} ${what} (${detail})`);
};
/** The processor seconds the engines of the person's world have spent (proc_pid_stat(5)'s utime and stime): theirs are the
 * ones at this script's own nice value, which a solving engine's is above. */
const spent = () => {
  let ticks = 0;
  const walk = (pid) => {
    try {
      const stat = readFileSync(`/proc/${pid}/stat`, 'latin1').split(') ').pop().split(' ');
      if (Number(stat[16]) === getPriority() && readFileSync(`/proc/${pid}/cmdline`, 'latin1').includes('--type=engine')) ticks += +stat[11] + +stat[12];
      for (const t of readdirSync(`/proc/${pid}/task`)) {
        const children = readFileSync(`/proc/${pid}/task/${t}/children`, 'latin1').trim();
        for (const child of children ? children.split(' ') : []) walk(child);
      }
    } catch (e) {
      if (e.code !== 'ENOENT' && e.code !== 'ESRCH') throw e;  // a process or a thread that ended meanwhile
    }
  };
  walk(host.pid);
  return ticks / 100;
};
/** Acts, and the row of what they lead to: `met` within the limit. */
const act = async (what, lines, met) => {
  const before = process.platform === 'linux' ? spent() : null;
  const from = changes().length, t = Date.now();
  host.stdin.write(lines.join('\n') + '\n');
  const ok = await settles(() => met(changes().slice(from)), limit);
  row(what, ok, `${((Date.now() - t) / 1000).toFixed(1)} s, ${before === null ? '' : `cpu ${(spent() - before).toFixed(1)} s, `}load ${loadavg()[0].toFixed(1)}`);
  return ok;
};
// A turn of the page changes far more than a photograph or a caret does.
const turned = (more) => more.some((n) => n > WIDTH * HEIGHT / 40);
const press = ([x, y]) => [`move ${x + LEFT} ${y + TOP}`, 'press', 'release'];

await settles(() => /^\[host\] @SHOWN .*\n/m.test(err), 60000);
host.stdin.write(`look ${LEFT} ${TOP} ${WIDTH} ${HEIGHT}\nmove 600 500\n`);
await settles(() => changes().length > 0, 60000);
await act('the wheel turns the page while it loads', ['wheel 0 300'], turned);
await settles(() => places !== null, 180000);
row('the page tells where its parts are', places !== null, `${changes().length} pictures`);
await act('the wheel turns the page', ['wheel 0 300'], turned);
await act('the wheel turns it back', ['wheel 0 -3000'], turned);
if (await settles(() => places?.y === 0 && places.text, limit)) {
  await act('Page Down turns the page', [...press(places.text), 'key PageDown PageDown 34'], turned);
  await act('Home turns it back', ['key Home Home 36'], turned);
}
if (await settles(() => places?.y === 0, limit) && places.field) {
  await act('typing changes the field', [...press(places.field), 'key b KeyB 66 b'], (more) => typed !== null && more.length > 0);
  // As a person reads before they touch: the page, whose title stands since they typed, shows nothing new for as long as
  // this and rests between its timers.
  const REST = 5000;
  let last = Date.now();
  for (let n = changes().length, end = last + 60000; Date.now() - last < REST && Date.now() < end;) {
    await new Promise((r) => setTimeout(r, 50));
    if (changes().length !== n) [n, last] = [changes().length, Date.now()];
  }
  typed = null;
  await act('typing goes on after the page came to rest', ['key c KeyC 67 c'], (more) => typed !== null && more.length > 0);
}
const next = places?.link;
if (next) {
  const before = asked.length;
  await act('a link asks for its page', press(next), () => asked.slice(before).some((u) => !u.startsWith('/__')));
}
if (gone === null) host.stdin.write('close\n');
const stop = setTimeout(() => host.kill('SIGKILL'), 180000);
const code = await ended;
clearTimeout(stop);
server.closeAllConnections();
server.close();
if (args.log) writeFileSync(args.log, err);
rmSync(dir, { recursive: true, force: true });
row('the session ends with status 0', code === '0', `status ${code}`);
process.exit(failed ? 1 : 0);
