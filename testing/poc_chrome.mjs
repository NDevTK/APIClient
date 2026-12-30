// Opens the attacks an analysis recorded as proven in real Chrome and says which of them fire there.
//
// Usage: node testing/poc_chrome.mjs <chrome> <out.json> [--all] [--only <substring>] <result file or directory>...
//   A result is what the solver said of a page (testing/solver_result.mjs), `*.result.json.gz` or `.json`; a directory is searched for them.
//   Without --all, one finding stands for each group a page has with one sink and source; the rest are counted, never reported
//   as opened. Only the hosts of HOSTS are opened: a check never sends to a live site.
"use strict";
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { createServer as createPlain } from 'node:http';
import { createServer } from 'node:https';
import { createServer as createSocket } from 'node:net';
import { tmpdir } from 'node:os';
import { basename, join } from 'node:path';
import { gunzipSync } from 'node:zlib';
import { launchChrome } from './chrome_launch.mjs';

// Each attack is performed from what its record states and nothing else. The attacker's hosts are served by local
// servers for https and http, so an attacker page is a real document of its own origin: it opens the victim in a real mouse click,
// posts the recorded messages. The person's acts are browser input, and no script
// runs on the victim's origin but its own. State the record asks for is written to the browser before the open.
//
// It fired when the victim's page showed the payload's alert; where the attack sends a request elsewhere and runs nothing, when one that
// the attacker's own page did not make reached the attacker's server.
const ATTACKER_SITE = 'attacker.test';
const HOSTS = ['public-firing-range.appspot.com', 'localhost', '127.0.0.1'];   // the range's own pages and our fixtures
const LISTENERS_WAIT = 4000;   // from the victim's open to the first message, for its listeners to stand
const FIRE_WAIT = 6000;        // from the last act to the verdict
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

function parseArgs(argv) {
  const o = { all: false, only: null, rest: [] };
  for (let i = 0; i < argv.length; i++) {
    if (argv[i] === '--all') o.all = true;
    else if (argv[i] === '--only') o.only = argv[++i];
    else o.rest.push(argv[i]);
  }
  if (o.rest.length < 3) throw new Error('usage: poc_chrome.mjs <chrome> <out.json> [--all] [--only <text>] <result>...');
  [o.chrome, o.out, ...o.results] = o.rest;
  return o;
}

function resultFiles(path) {
  if (!statSync(path).isDirectory()) return [path];
  return readdirSync(path, { withFileTypes: true }).flatMap((e) => {
    const p = join(path, e.name);
    return e.isDirectory() ? resultFiles(p) : /\.result\.json(\.gz)?$/.test(e.name) ? [p] : [];
  });
}

// The proven findings of every result, each with its page, and how many more stand in its group.
function findings(o) {
  const out = [];
  let pages = 0;
  for (const file of o.results.flatMap(resultFiles).sort()) {
    const page = basename(file).replace(/\.result\.json(\.gz)?$/, '');
    if (o.only && !page.includes(o.only)) continue;
    const bytes = readFileSync(file);
    const result = JSON.parse(file.endsWith('.gz') ? gunzipSync(bytes) : bytes);
    const groups = new Map();
    pages++;
    for (const s of result.found) {
      const key = o.all ? `${s.identity} ${groups.size}` : `${s.sink} ${s.source}`;
      const had = groups.get(key);
      if (had) had.more++;
      else groups.set(key, { page, finding: s, more: 0 });
    }
    out.push(...groups.values());
  }
  return { list: out, pages };
}

// The number that a payload's program shows: it stands in the address, the referrer, the window's name, a message or a reply.
const shownBy = (f) => /alert(?:\(|%28)(\d+)/i.exec(JSON.stringify(f.attack))?.[1];

// Why the record cannot be performed as it stands, or null.
function unperformable(f) {
  const open = f.attack.find((s) => s.step === 'open');
  if (!open) return 'the record has no open step';
  if (/^https?:/.test(open.address) && !HOSTS.includes(new URL(open.address).hostname)) return `${new URL(open.address).hostname} is no host this check opens`;
  if (!/^https?:/.test(open.address)) return `the record opens ${open.address.slice(0, 40)}, which is no page of the victim's`;
  if (open.referrer) {
    const at = new URL(open.referrer);
    if (HOSTS.includes(at.hostname)) return `an attacker's page at ${at.origin}, which is a target's`;
  }
  const posts = f.attack.filter((s) => s.step === 'post');
  for (const p of posts) {
    if (p.origin && HOSTS.includes(new URL(p.origin).hostname)) return `a message from ${p.origin}, which is a target's`;
    if (p.origin !== posts[0].origin) return 'messages from two origins';
  }
  for (const s of f.attack) if (!['open', 'post', 'serve', 'file', 'act'].includes(s.step)) return `a step no attacker's page takes (\`${s.step}\`)`;
  for (const s of f.attack) if (s.step === 'file') return `bytes a person hands the page (\`${s.step}\`)`;
  for (const a of personActs(f)) if (a.frames?.length) return `an act in the frame ${a.frames.join(' > ')}`;
  for (const a of personActs(f)) if (!['click', 'press', 'type', 'activation', 'scroll', 'open'].includes(a.kind)) return `an act of kind \`${a.kind}\``;
  return null;
}

// The person's acts on the victim, among the steps in their order. A post states how many of them come before it (`after`).
const personActs = (f) => f.attack.filter((s) => s.step === 'act');

// How the page that the host writes reads the value of a message, whose spelling the finding has too.
const DECODE = /^function decode\(v\) \{$.*?^\}$/ms.exec(readFileSync(new URL('../host/src/poc_page.html', import.meta.url), 'utf8'))[0];

// The attacker's document: a button whose click opens the victim, then the messages in order.
function attackerPage(plan) {
  // A record that states no referrer was proven with an empty one.
  return `<!doctype html><meta charset=utf-8><meta name=referrer content=${plan.referrer ? 'unsafe-url' : 'no-referrer'}><title>attacker</title>
<button id=go style="position:fixed;left:0;top:0;width:200px;height:200px">go</button><script>
const plan = ${JSON.stringify(plan).replace(/</g, '\\u003c')};
${DECODE}
const tell = (what) => fetch('/__tell/' + plan.id, { method: 'POST', body: JSON.stringify(what) });
let opens = 0, w = null;
document.getElementById('go').onclick = async () => {
  // Each later open, of the page again or of another that reads what the first one stored, in the order the record has them.
  if (opens) {
    const next = plan.opens[opens++ - 1];
    if (next.window === 'same') { w.location = next.address; tell({ again: true }); return; }
    tell({ again: open(next.address ?? plan.address) !== null });
    return;
  }
  opens++;
  w = plan.name === undefined ? open(plan.address) : open(plan.address, plan.name);
  tell({ opened: w !== null });
  if (!w) return;
  await new Promise((r) => setTimeout(r, ${LISTENERS_WAIT}));
  for (const p of plan.posts) {
    await fetch('/__acts/' + p.after);
    p.windows.reduce((at, i) => at[i], w).postMessage(decode(p.data), '*');
    await new Promise((r) => setTimeout(r, 300));
    await tell({ posted: p.after });
  }
};
</script>`;
}

// The attacker's server for one run: its pages, its answers, and what reached it.
class Attacker {
  constructor() {
    this.dir = mkdtempSync(join(tmpdir(), 'poc-chrome-ca-'));
    const [key, cert] = [join(this.dir, 'key.pem'), join(this.dir, 'cert.pem')];
    execFileSync('openssl', ['req', '-x509', '-newkey', 'rsa:2048', '-nodes', '-keyout', key, '-out', cert, '-days', '2',
      '-subj', `/CN=${ATTACKER_SITE}`, '-addext', `subjectAltName=DNS:${ATTACKER_SITE},DNS:*.${ATTACKER_SITE}`], { stdio: 'ignore' });
    const spki = execFileSync('sh', ['-c', `openssl x509 -in ${cert} -pubkey -noout | openssl pkey -pubin -outform der | openssl dgst -sha256 -binary | openssl enc -base64`]);
    this.spki = spki.toString().trim();
    this.plan = null;
    this.servers = [createServer({ key: readFileSync(key), cert: readFileSync(cert) }, (q, r) => this.answer(q, r, 'https')), createPlain((q, r) => this.answer(q, r, 'http'))];
  }

  // The ports of https and of http.
  listen() { return Promise.all(this.servers.map((s) => new Promise((r) => s.listen(0, '127.0.0.1', () => r(s.address().port))))); }

  close() { for (const s of this.servers) { s.closeAllConnections(); s.close(); } rmSync(this.dir, { recursive: true, force: true }); }

  start(plan) { this.plan = plan; this.told = []; this.requests = []; this.acts = 0; this.held = []; }

  // The person has done one more act, so the messages recorded after it may go.
  acted() { this.acts++; this.held = this.held.filter(([n, r]) => { if (n <= this.acts) r.end(); return n > this.acts; }); }

  answer(q, r, scheme) {
    const url = `${scheme}://${q.headers.host}${q.url}`, plan = this.plan, chunks = [];
    q.on('data', (c) => chunks.push(c));
    q.on('end', () => {
      if (q.url === `/__tell/${plan.id}`) { this.told.push(JSON.parse(Buffer.concat(chunks))); r.end(); return; }
      if (q.url.startsWith('/__acts/')) {
        const n = Number(q.url.slice('/__acts/'.length));
        if (n <= this.acts) r.end(); else this.held.push([n, r]);
        return;
      }
      // An http address is told no Sec-Fetch-Dest (Fetch Metadata Request Headers §3 Integration with Fetch and HTML).
      if (url === plan.page && (scheme === 'http' || q.headers['sec-fetch-dest'] === 'document')) {
        r.setHeader('content-type', 'text/html; charset=utf-8');
        r.end(attackerPage(plan));
        return;
      }
      // Chrome asks for an http page over https first, and takes the http one only where that fails.
      if (url.replace(/^https/, 'http') === plan.page) { q.socket.destroy(); return; }
      if (q.url === '/favicon.ico') { r.statusCode = 404; r.end(); return; }
      const serve = plan.serves.find((s) => new URL(s.url).href === url && (s.method === q.method || q.method === 'OPTIONS'));
      this.requests.push({ method: q.method, url, dest: q.headers['sec-fetch-dest'], answered: !!serve, own: (q.headers.referer ?? '').startsWith(new URL(plan.page).origin + '/') });
      r.setHeader('access-control-allow-origin', q.headers.origin ?? '*');
      r.setHeader('access-control-allow-credentials', 'true');
      r.setHeader('access-control-allow-headers', q.headers['access-control-request-headers'] ?? '*');
      r.setHeader('content-type', q.headers['sec-fetch-dest'] === 'script' ? 'text/javascript' : 'text/html; charset=utf-8');
      r.end(serve ? serve.body : '');
    });
  }
}

// The DevTools connection the runner clicks and reads targets through.
class Devtools {
  static async connect(port) {
    for (let tries = 0; ; tries++) {
      try {
        const v = await (await fetch(`http://127.0.0.1:${port}/json/version`)).json();
        const d = new Devtools();
        d.ws = new WebSocket(v.webSocketDebuggerUrl);
        d.next = 0; d.waiting = new Map(); d.events = [];
        await new Promise((r, j) => { d.ws.onopen = r; d.ws.onerror = j; });
        d.ws.onmessage = (m) => {
          const j = JSON.parse(m.data);
          if (!j.id) { d.events.push(j); d.onEvent?.(j); return; }
          const [r, no, method] = d.waiting.get(j.id);
          d.waiting.delete(j.id);
          j.error ? no(new Error(`${method}: ${j.error.message}`)) : r(j.result);
        };
        return d;
      } catch (e) {
        if (tries === 240) throw e;
        await sleep(250);
      }
    }
  }

  send(method, params = {}, sessionId) {
    return new Promise((r, no) => {
      const id = ++this.next;
      this.waiting.set(id, [r, no, method]);
      this.ws.send(JSON.stringify({ id, method, params, sessionId }));
    });
  }

  async page(match) {
    const { targetInfos } = await this.send('Target.getTargets');
    return targetInfos.find((t) => t.type === 'page' && match(t));
  }

  // Takes each dialog that a page opened from here on shows, from its first script on. One that knows no opener (`noopener`) is no
  // target of the page that opened it, so the browser's own session watches.
  async watchDialogs() {
    const from = { autoAttach: true, waitForDebuggerOnStart: true, flatten: true };
    const ready = async (id) => {
      await this.send('Page.enable', {}, id).catch(() => {});   // a worker has none
      await this.send('Target.setAutoAttach', from, id);
      await this.send('Runtime.runIfWaitingForDebugger', {}, id);
    };
    this.onEvent = (e) => {
      if (e.method === 'Target.attachedToTarget') ready(e.params.sessionId).catch(() => {});
      if (e.method === 'Page.javascriptDialogOpening') this.send('Page.handleJavaScriptDialog', { accept: true }, e.sessionId).catch(() => {});
    };
    await this.send('Target.setAutoAttach', { ...from, filter: [{ type: 'page' }] });
  }

  dialog(message) {
    return this.events.find((e) => e.method === 'Page.javascriptDialogOpening' && e.params.message === message)?.params;
  }

  async attach(target) {
    return (await this.send('Target.attachToTarget', { targetId: target.targetId, flatten: true })).sessionId;
  }

  async mouse(session, x, y) {
    await this.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y }, session);
    for (const type of ['mousePressed', 'mouseReleased'])
      await this.send('Input.dispatchMouseEvent', { type, x, y, button: 'left', clickCount: 1 }, session);
  }

  // Each character by its key, as what a page does while a person writes hangs on that, behind what is in the field.
  async types(session, text) {
    for (const type of ['rawKeyDown', 'keyUp']) await this.send('Input.dispatchKeyEvent', { type, key: 'End', code: 'End', windowsVirtualKeyCode: 35 }, session);
    for (const key of text) {
      const of = { key, windowsVirtualKeyCode: /\w/.test(key) ? key.toUpperCase().charCodeAt(0) : 0 };
      await this.send('Input.dispatchKeyEvent', { type: 'keyDown', ...of, text: key }, session);
      await this.send('Input.dispatchKeyEvent', { type: 'keyUp', ...of }, session);
      await sleep(50);
    }
  }

  // Goes with Tab until `selector` has the focus and presses `key` there, or says why not.
  async press(session, selector, key) {
    const type = async (key, code, text) => {
      const of = { key, code: key === ' ' ? 'Space' : key, windowsVirtualKeyCode: code, text };
      await this.send('Input.dispatchKeyEvent', { type: text ? 'keyDown' : 'rawKeyDown', ...of }, session);
      await this.send('Input.dispatchKeyEvent', { type: 'keyUp', ...of, text: undefined }, session);
    };
    for (let tabs = 0; tabs < 500; tabs++) {
      await type('Tab', 9);
      const { root } = await this.send('DOM.getDocument', {}, session);
      const { nodeId } = await this.send('DOM.querySelector', { nodeId: root.nodeId, selector: `:is(${selector}):focus` }, session);
      if (!nodeId) continue;
      await (key === 'Space' ? type(' ', 32, ' ') : type('Enter', 13, '\r'));
      return {};
    }
    return { why: `Tab does not come to ${selector}` };
  }

  // Turns the wheel until the middle of `selector`'s first box stands in the window, and answers it, or says why not.
  async reach(session, selector) {
    const { root } = await this.send('DOM.getDocument', {}, session);
    const { nodeId } = await this.send('DOM.querySelector', { nodeId: root.nodeId, selector }, session);
    if (!nodeId) return { why: `no element at ${selector}` };
    for (let turns = 0; turns < 200; turns++) {
      const { cssVisualViewport: v } = await this.send('Page.getLayoutMetrics', {}, session);
      let quads;
      try { ({ quads } = await this.send('DOM.getContentQuads', { nodeId }, session)); } catch { quads = []; }
      const q = quads.find((r) => Math.abs((r[4] - r[0]) * (r[5] - r[1])) > 0);
      if (!q) return { why: `${selector} has no box a pointer can stand on` };
      const x = (q[0] + q[4]) / 2, y = (q[1] + q[5]) / 2;
      const out = y < 0 ? y : y >= v.clientHeight ? y - v.clientHeight + 1 : 0;
      if (!out && x >= 0 && x < v.clientWidth) return { x, y };
      const before = v.pageY;
      await this.send('Input.dispatchMouseEvent', { type: 'mouseWheel', x: v.clientWidth / 2, y: v.clientHeight / 2, deltaX: 0, deltaY: out < 0 ? -120 : 120 }, session);
      await sleep(150);
      const { cssVisualViewport: after } = await this.send('Page.getLayoutMetrics', {}, session);
      if (after.pageY === before && turns > 3) return { why: `${selector} stands outside the window and the page does not scroll to it` };
    }
    return { why: `${selector} was not reached by the wheel` };
  }
}

const freePort = () => new Promise((r) => { const s = createSocket().listen(0, '127.0.0.1', () => { const { port } = s.address(); s.close(() => r(port)); }); });

// What the victim's document reported, read once the verdict is in: Chrome replays both logs to a late listener.
async function victimLog(devtools, session) {
  const from = devtools.events.length;
  await devtools.send('Runtime.enable', {}, session);
  await devtools.send('Log.enable', {}, session);
  await sleep(300);
  return devtools.events.slice(from).filter((e) => e.sessionId === session).map((e) => {
    if (e.method === 'Runtime.exceptionThrown') return 'uncaught ' + (e.params.exceptionDetails.exception?.description ?? e.params.exceptionDetails.text).split('\n')[0];
    if (e.method === 'Log.entryAdded') return e.params.entry.text;
    if (e.method === 'Runtime.consoleAPICalled' && e.params.type === 'error') return e.params.args.map((a) => a.value ?? a.description).join(' ');
    return null;
  }).filter(Boolean).map((t) => t.slice(0, 200));
}

async function perform(o, attacker, [secure, plain], row, id) {
  const f = row.finding, open = f.attack.find((s) => s.step === 'open');
  const no = unperformable(f);
  if (no) return { fired: false, performed: false, why: no };
  const shows = shownBy(f), posts = f.attack.filter((s) => s.step === 'post');
  const page = open.referrer ?? (posts.length && posts[0].origin ? posts[0].origin + '/' : `https://${ATTACKER_SITE}/start`);
  // Another host than the usual one is a name that the record says somebody has to register.
  const hosts = [ATTACKER_SITE, `*.${ATTACKER_SITE}`, new URL(page).hostname];
  const plan = { id, page: new URL(page).href, address: open.address, name: open.name, referrer: !!open.referrer, posts: posts.map(({ data, after, windows = [] }) => ({ data, after, windows })),
                 serves: f.attack.filter((s) => s.step === 'serve'),
                 opens: personActs(f).filter((a) => a.kind === 'open').map(({ address, window }) => ({ address, window })) };
  attacker.start(plan);
  const port = await freePort();
  const proxy = process.env.HTTPS_PROXY ? [`--proxy-server=${new URL(process.env.HTTPS_PROXY).host}`,
    `--proxy-bypass-list=${hosts.join(';')}`] : [];
  const chrome = launchChrome(o.chrome, 'about:blank', [`--remote-debugging-port=${port}`, ...proxy,
    `--ignore-certificate-errors-spki-list=${attacker.spki}`,
    // The attacker's server is a public one, which Local Network Access would not take a loopback address for.
    `--ip-address-space-overrides=127.0.0.1:${secure}=public,127.0.0.1:${plain}=public`,
    `--host-resolver-rules=${hosts.flatMap((h) => [`MAP ${h}:443 127.0.0.1:${secure}`, `MAP ${h}:80 127.0.0.1:${plain}`]).join(',')}`]);
  try {
    const devtools = await Devtools.connect(port);
    const blank = await devtools.page((t) => t.url === 'about:blank');
    const session = await devtools.attach(blank);
    await devtools.send('Page.enable', {}, session);
    await devtools.send('Page.navigate', { url: plan.page }, session);
    await sleep(1500);
    if (shows) await devtools.watchDialogs();
    await devtools.mouse(session, 50, 50);
    const opened = () => attacker.told.find((t) => 'opened' in t);
    for (let i = 0; i < 40 && !opened(); i++) await sleep(250);
    if (!opened()) return { fired: false, performed: false, why: 'the attacker page never saw the click' };
    if (!opened().opened) return { fired: false, performed: true, why: 'Chrome blocked the window' };
    const did = () => shows ? devtools.dialog(shows)
                             : attacker.requests.find((q) => !q.own);
    const wait = async (ms) => { for (const end = Date.now() + ms; Date.now() < end && !did();) await sleep(200); };
    const victim = async () => devtools.page((t) => t.targetId !== blank.targetId);
    const acts = [], person = personActs(f);
    // The messages recorded before the person's act number `n` have left.
    const posted = async (n) => {
      const due = posts.filter((p) => p.after <= n).length;
      for (let i = 0; i < 80 && !did() && attacker.told.filter((t) => 'posted' in t).length < due; i++) await sleep(250);
    };
    await posted(0);
    if (person.length) {
      if (!posts.length) await sleep(3000);
      let v = await devtools.attach(await victim()), first = await victim();
      if (did()) return { fired: true, performed: true, why: 'before the acts its record states' };
      for (const [n, a] of person.entries()) {
        if (a.kind === 'open') {
          await devtools.send('Target.activateTarget', { targetId: blank.targetId });
          await devtools.mouse(session, 50, 50);
          await sleep(3000);
          if (a.window === 'same') { acts.push('sent on'); attacker.acted(); await posted(n + 1); continue; }
          const again = await devtools.page((t) => t.targetId !== blank.targetId && t.targetId !== first.targetId);
          if (!again) { acts.push('the second open gave no window'); break; }
          v = await devtools.attach(again);
          acts.push('open again');
          attacker.acted();
          await posted(n + 1);
          continue;
        }
        const at = a.kind === 'press' ? await devtools.press(v, a.target, a.key) : await devtools.reach(v, a.kind === 'activation' ? 'html' : a.target);
        if (at.why) { acts.push(at.why); break; }
        if (['click', 'type', 'activation'].includes(a.kind)) await devtools.mouse(v, at.x, at.y);
        if (a.kind === 'type') await devtools.types(v, a.text);
        acts.push(a.kind === 'press' ? `Tab and ${a.key}` : `${a.kind} at ${Math.round(at.x)},${Math.round(at.y)}`);
        attacker.acted();
        await posted(n + 1);
        await sleep(400);
      }
    }
    await wait(FIRE_WAIT);
    const hit = did();
    if (hit) return { fired: true, performed: true, acts, at: hit.url };
    const v = await victim();
    const log = v ? await victimLog(devtools, await devtools.attach(v)) : ['the victim window is gone'];
    return { fired: false, performed: true, acts, why: [person.length ? acts.join(', ') : 'its record states no act of the person', ...log].join(' | '), url: v?.url,
             told: attacker.told, requests: attacker.requests };
  } finally {
    await chrome.stop();
  }
}

const o = parseArgs(process.argv.slice(2));
const { list, pages } = findings(o);
const attacker = new Attacker(), ports = await attacker.listen(), rows = [];
console.log(`${list.length} attacks to open from ${pages} results, in ${execFileSync(o.chrome, ['--version']).toString().trim()}`);
for (const [i, row] of list.entries()) {
  const r = await perform(o, attacker, ports, row, i);
  const { finding } = row;
  rows.push({ page: row.page, more: row.more, ...r, finding });
  writeFileSync(o.out, JSON.stringify(rows, null, 1));
  console.log(`${r.fired ? 'FIRED   ' : r.performed ? 'NOT     ' : 'NOT DONE'} ${row.page} | ${finding.sink} <- ${finding.source.slice(0, 60)}${row.more ? ` (+${row.more} like it)` : ''}${r.why ? ' | ' + r.why : ''}`);
}
attacker.close();
const count = (p) => rows.filter(p).length;
const good = new Set(rows.filter((r) => r.fired).map((r) => r.page)), all = new Set(rows.map((r) => r.page));
console.log(`\n${count((r) => r.fired)} of ${rows.length} attacks fired, ${count((r) => r.performed && !r.fired)} did not, ${count((r) => !r.performed)} could not be performed from their record`);
console.log(`${good.size} of ${all.size} proven pages have an attack that fired; without one: ${[...all].filter((p) => !good.has(p)).join(', ') || 'none'}`);
console.log(`${rows.reduce((n, r) => n + r.more, 0)} more findings stand beside the opened ones and were not opened`);
