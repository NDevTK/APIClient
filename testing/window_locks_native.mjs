// A site that the person puts behind a password, in a profile that several starts of the host have. What it keeps opens in no file by the system's key
// alone, by which the same words are found before (testing/native/opens_profile.rs), and nothing of it is asked for before the person wrote the
// password: not at the start behind one that was killed while the site was open, and not once its last tab closed, with which the processes of its pages
// and of its service worker end. A wrong password asks for nothing either, and no page of another site brings the question up. A page can draw the
// browser's box in its own area and no pixel above that. The time that a try takes is said, for GitHub as an annotation too.
//
// Where nothing was built, as beside a package, the rows that read the files need `--opens`, and are said to be not run without it.
//
//   node testing/window_locks_native.mjs --host <apiclient-host> [--opens <opens_profile>]
"use strict";
import { spawn, spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { hasBuild, hostExample } from '../tools/host_build.mjs';
import { hostArguments, killsLate, report } from './host_session.mjs';
import { MIDDLE, TOP, click, command, go as goes, type } from './window_places.mjs';

const args = hostArguments('window_locks_native.mjs', ['host'], ' [--opens <opens_profile>]');
const opens = args.opens ?? (hasBuild() ? hostExample('apiclient-host', 'opens_profile') : null);
const nap = (ms) => new Promise((r) => setTimeout(r, ms));
const rows = [], told = [], asked = [];
const holds = (what, wanted, found) => rows.push([what, found === wanted, found === wanted ? String(found) : `${found}, and it is to be ${wanted}`]);
/** The same of what the files have, which nobody can say here without `opens`. */
const unread = [], keeps = (what, wanted, found) => (opens ? holds(what, wanted, found()) : unread.push(what));

const TELLS = 'const tells = (what) => fetch("/told?" + encodeURIComponent(what));';
/* Another site draws all that it can, and asks the locked one for what it can. */
const PAGES = {
  '/account': `<title>account 4711</title><body><script>${TELLS} (async () => {
    localStorage.left ??= "secret-1"; fetch("/balance"); onpagehide = () => navigator.sendBeacon("/leaves"); new SharedWorker("/shared", { extendedLifetime: true }); const workers = navigator.serviceWorker, had = await workers.getRegistration();
    if (!had) await workers.register("/worker"); const { active } = await workers.ready; active.postMessage("stays");
    tells(["bank", localStorage.left, /kept=[^;]*/.exec(document.cookie)[0], await (await caches.match("/kept")).text(), had ? "had" : "new"].join(" ")); })()</script>`,
  '/other': `<title>other</title><body style="margin:0;background:#ff0000"><script>${TELLS}
    tells("other");
    const bank = "http://bank.localhost:" + location.port + "/account";
    const does = { a: () => fetch(bank, { mode: "no-cors", credentials: "include" }).then(() => tells("reached"), () => tells("refused")), s: () => { location = bank; }, r: () => { location = "/leads"; } };
    document.write('<a href="' + bank + '" style="position:absolute;left:300px;top:0;width:60px;height:200px"></a>');
    onkeydown = (e) => does[e.key]?.();</script>`,
};
/* Its workers have something to do for as long as its server likes. */
const WORKER = 'oninstall = (e) => e.waitUntil(caches.open("c").then((c) => c.put("/kept", new Response("secret-3")))); onmessage = (e) => e.waitUntil(fetch("/never"));';
let holdsBack = null;
const server = createServer((req, res) => {
  const { pathname: path, search } = new URL(req.url, 'http://a.test');
  // A tab that was locked goes to the first page of the site: where the person was in it is not kept.
  const pathname = path === '/' && req.headers.host.startsWith('bank.localhost') ? '/account' : path;
  if (pathname === '/told') { told.push(decodeURIComponent(search.slice(1))); return res.writeHead(204).end(); }
  if (req.headers.host.startsWith('bank.localhost') && !['/favicon.ico', '/worker', '/shared'].includes(pathname)) asked.push(`${pathname} ${/kept=[^;]*/.exec(req.headers.cookie)?.[0] ?? ''}`);
  if (pathname === '/never') return undefined;
  /* What the page sends as it goes: its answer comes late, and sets a cookie. */
  if (pathname === '/leaves') {
    if (holdsBack) return holdsBack.push(res);
    return setTimeout(() => res.writeHead(204, { 'set-cookie': 'late=secret-4; Max-Age=9999' }).end(), 700);
  }
  if (pathname === '/leads') return res.writeHead(302, { location: at('bank', '/account') }).end();
  const code = { '/worker': WORKER, '/shared': 'fetch("/never");' }[pathname];
  if (code) return res.writeHead(200, { 'content-type': 'text/javascript' }).end(code);
  const set = pathname === '/account' && !req.headers.cookie?.includes('kept') ? { 'set-cookie': 'kept=secret-2; Max-Age=9999' } : {};
  return res.writeHead(200, { 'content-type': 'text/html', 'cache-control': 'no-store', ...set }).end(`<!doctype html>${PAGES[pathname] ?? ''}`);
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const at = (site, path) => `http://${site}.localhost:${server.address().port}${path}`;
const profile = mkdtempSync(join(tmpdir(), 'window-locks-')), picture = join(tmpdir(), `${profile.split(/[\\/]/).pop()}.ppm`);
const env = Object.fromEntries(Object.entries(process.env).filter(([k]) => !/^https?_proxy$/i.test(k)));
const last = { code: '0', text: '' };

function starts(seed) {
  const host = spawn(args.host, ['--user-data-dir', profile, '--host-resolver-rules', 'MAP * 127.0.0.1', '--scripted-window', '-', '--window-size=1000,700', '--seed', seed], { stdio: ['pipe', 'ignore', 'pipe'], env });
  let text = '';
  host.stdin.on('error', () => { /* it ended, which `close` reads */ });
  host.stderr.on('data', (d) => { text += d; last.text += d; });
  const ended = new Promise((r) => host.on('close', (code, signal) => r(signal ?? String(code))));
  const acts = (...all) => host.stdin.write(`${all.flat().join('\n')}\n`);
  return {
    acts, text: () => text,
    async says(what, count = 1) {
      const has = () => text.split(what).length > count;
      for (const end = Date.now() + 20000; !has() && Date.now() < end;) await nap(50);
      return has();
    },
    /** The colour of the window at each of these places. */
    async pixels(places) {
      rmSync(picture, { force: true });
      acts('drawn', `picture ${picture}`);
      let bytes = null;
      for (const end = Date.now() + 10000; !bytes?.length && Date.now() < end;) { await nap(200); try { bytes = readFileSync(picture); } catch { /* not yet */ } }
      const [, width, height] = /^P6 (\d+) (\d+) 255\n/.exec(bytes.subarray(0, 30).toString('latin1')).map(Number);
      const pixels = bytes.subarray(bytes.length - width * height * 3);
      return places.map(([x, y]) => pixels.subarray((y * width + x) * 3).subarray(0, 3).toString('hex'));
    },
    async kills() { host.kill('SIGKILL'); await ended; },
    async ends() {
      host.stdin.end('close\n');
      const kill = killsLate(host, 20000), code = await ended;
      clearTimeout(kill);
      if (code !== '0') last.code = code;
    },
  };
}
async function comes(all, wanted) {
  for (const end = Date.now() + 20000; !all.includes(wanted) && Date.now() < end;) await nap(50);
  return all.includes(wanted) ? wanted : all.join('; ') || 'nothing';
}
const ENTER = 'key Enter Enter 13', TAB = 'key Tab Tab 9', STANDS = 'wait 900';
const go = (address) => [STANDS, ...goes(address)];
const box = (row) => [...click(137, MIDDLE), STANDS, ...Array(row).fill('key ArrowDown ArrowDown 40'), 'key \\s Space 32 \\s', STANDS];
/** What the system's key alone opens of each file in the profile, as it stands now. */
function read() {
  const { status, stdout, stderr } = spawnSync(opens, [profile], { encoding: 'utf8', maxBuffer: 1 << 28 });
  if (status !== 0) throw new Error(`${opens} ended ${status}: ${stderr}`);
  return stdout.trim().split('\n').map((line) => JSON.parse(line));
}
/** Which files say something of the site: `kept` of what it has and was asked, `named` its name. */
const WORDS = ['secret-1', 'secret-2', 'secret-3', 'secret-4', 'account 4711', '/account'];
const kept = (all) => WORDS.map((word) => `${word}: ${all.filter(({ text }) => text?.includes(word)).map(({ name }) => name).join(', ') || 'none'}`).join('; ');
const named = (all) => all.filter(({ text }) => text?.includes('bank.localhost')).map(({ name }) => name).sort().join(', ');
/** The processes that the pages of a site have had, for the person and for the solver, each with where the log says so. */
const renderers = (text, site) => [...text.matchAll(/@RENDERER \{"isVisit":\w+,"pids":\[([\d,]+)\],"url":"([^"]*)"/g)].filter(([, , url]) => url.startsWith(at(site, ''))).flatMap((own) => own[1].split(',').map((pid) => ({ pid: Number(pid), since: own.index, url: own[2] })));
const isAlive = (pid) => { try { process.kill(pid, 0); return true; } catch { return false; } };
/** Those that run yet. The system gives the number of one that the host has seen end to any other program, so such a number says nothing. */
const running = (all, text) => all.filter(({ pid, since }) => isAlive(pid) && ![...text.slice(since).matchAll(/@ENDED \{[^\n]*?"pids":\[([\d,]+)\]/g)].some(([, pids]) => pids.split(',').includes(String(pid))));
const which = (all) => all.map(({ pid, url }) => `${pid} of ${url}`).join(', ') || 'none';
const ALL = 'bank secret-1 kept=secret-2 secret-3 had', NONE = WORDS.map((word) => `${word}: none`).join('; ');

const first = starts(at('other', '/other'));
await comes(told, 'other');
first.acts(go(at('bank', '/account')));
/* Whose each block is, and what the person decided about the site. */
const NAMED = 'Cookies, Isolated Sites, Local Storage/1, Protected Sites, Site Storage/Sites';
/** What was read once the site's name stands in these files, or after ten seconds. */
async function reads(names) {
  // As long as the stores write behind what happens.
  if (!opens) return nap(3000);
  for (const end = Date.now() + 10000;; await nap(500)) {
    const all = read();
    if (named(all) === names || Date.now() > end) return all;
  }
}
const NEW = ALL.replace('had', 'new');
holds('the site before it has a password', NEW, await comes(told, NEW));
/* The stores write some time behind what happens, and the cookies so late that they are looked for at the end alone. */
const MISSES = 'secret-2: none; secret-4: none', misses = () => kept(read()).split('; ').filter((of) => of.endsWith(': none')).join('; ');
for (const end = Date.now() + 20000; opens && misses() !== MISSES && Date.now() < end;) await nap(500);
keeps("the system's key opens what it kept", MISSES, misses);
first.acts(box(2), type('one'), TAB, type('two'), ENTER);
await nap(1500);
holds('two passwords that differ are none', false, first.text().includes('@PASSWORD'));
told.length = 0;
first.acts(STANDS, type('open'), TAB, type('open'), ENTER);
holds('the person writes a password twice', true, await first.says('@PASSWORD'));
holds('its page begins anew, with what it kept', ALL, await comes(told, ALL));

/* Another site beside it, while it is open. */
told.length = 0;
const before = renderers(first.text(), 'bank');
const visits = [...first.text().matchAll(/@RENDERER \{"isVisit":true,"pids":\[(\d+)[^\]]*\],"url":"([^"]*)"/g)].filter(([, pid, url]) => url.startsWith(at('bank', '')) && isAlive(Number(pid)));
holds('its page and both workers have a process each', 3, visits.length);
first.acts(command('key t KeyT 84'), go(at('other', '/other')));
await comes(told, 'other');
asked.length = 0;
first.acts(STANDS, ...click(100, TOP + 100), 'key a KeyA 65 a');
holds('another site asks it for something', 'refused', await comes(told, 'refused'));
holds('and nothing is sent there', '', asked.join('; '));

/* Its only tab closes, and the other one stays. */
first.acts(command('key 1 Digit1 49'), STANDS, command('key w KeyW 87'));
holds('it locks as its last tab closes', true, await first.says('@LOCKS'));
const since = asked.splice(0).join('; ');
holds('behind the answer to what its page sent as it went', '/leaves kept=secret-2', since);
for (const end = Date.now() + 10000; running(before, first.text()).length && Date.now() < end;) await nap(100);
await nap(1000);
holds('it is asked for nothing any more', '', asked.join('; '));
holds('the processes of its pages are gone', 'some, and none now', `${before.length ? 'some' : 'none'}, and ${which(running(before, first.text()))} now`);

const shut = await reads(NAMED);
keeps("then the system's key opens nothing of what it kept", NONE, () => kept(shut));
keeps('but its name', NAMED, () => named(shut));

/* A page of another site leads there. What its solver asks for is stopped as well, and is no navigation. */
const stopped = () => [...first.text().matchAll(/@ISOLATED .*"for":"document"/g)].length;
for (const [how, act] of [['a link', click(330, TOP + 100)], ['a script', 'key s KeyS 83 s'], ['a redirect', 'key r KeyR 82 r']]) {
  told.length = asked.length = 0;
  first.acts('key Escape Escape 27', go(at('other', '/other')));
  await comes(told, 'other');
  const was = stopped(), locked = first.text().split('@LOCKED').length;
  first.acts(STANDS, ...click(100, TOP + 100), 'wait 600', act);
  for (const end = Date.now() + 20000; stopped() === was && Date.now() < end;) await nap(50);
  holds(`${how} of another site is stopped`, 1, stopped() - was);
  await nap(500);
  holds(`${how} brings no question up and asks for nothing`, '0 questions, ', `${first.text().split('@LOCKED').length - locked} questions, ${asked.join('; ')}`);
}
first.acts('key Escape Escape 27');

/* The box, and what a page can draw of it. */
const EDGE = [[200, TOP - 5], [200, TOP + 60]];
const [above, below] = await first.pixels(EDGE);
holds('a page draws in its own area', 'ff0000', below);
told.length = asked.length = 0;
first.acts(go(at('bank', '/account')));
holds('the person goes there', true, await first.says('@LOCKED'));
await nap(1200);
const [over] = await first.pixels(EDGE);
holds('the box stands where no page draws', true, above !== 'ff0000' && over !== above);
first.acts(type('wrong'), ENTER);
holds('a wrong password', true, await first.says('@PASSWORD', 2));
await nap(1500);
holds('asks for nothing', '', asked.join('; '));
first.acts(type('open'), ENTER);
holds('the right one opens it', ALL, await comes(told, ALL));

/* The person leaves it, its last word has no answer yet, and somebody goes there again. */
holdsBack = [];
asked.length = 0;
const locks = first.text().split('@LOCKS').length, words = first.text().split('@LOCKED').length;
first.acts(go(at('other', '/other')));
for (const end = Date.now() + 10000; !holdsBack.length && Date.now() < end;) await nap(50);
await nap(1500);
holds('it is not shut while its last word has no answer', 0, first.text().split('@LOCKS').length - locks);
told.length = asked.length = 0;
first.acts(go(at('bank', '/account')));
holds('but whoever goes there is asked for the password', true, await first.says('@LOCKED', words));
holds('and it is shut then', true, await first.says('@LOCKS', locks));
await nap(1200);
holds('with nothing asked for', '', asked.join('; '));
holdsBack.splice(0).forEach((res) => res.destroy());
holdsBack = null;
first.acts(type('open'), ENTER);
holds('and opens again by the password', ALL, await comes(told, ALL));

/* The person leaves the machine: the tab stays, and asks for the password. */
await nap(1000);
told.length = asked.length = 0;
const lost = renderers(first.text(), 'bank');
const away = first.text().split('@LOCKED').length;
first.acts('away');
holds('it locks as the person leaves the machine', true, await first.says('@LOCKED', away));
for (const end = Date.now() + 10000; running(lost, first.text()).length && Date.now() < end;) await nap(100);
holds('with the processes of its pages', 'none', which(running(lost, first.text())));
await nap(1200);
holds('and asks for nothing', '', asked.join('; '));
first.acts(type('open'), ENTER);
holds('its tab opens by the password', ALL, await comes(told, ALL));

/* The browser is killed while it is open. */
const NAMES = NAMED.replace('Site ', 'Session, Site ');
await reads(NAMES);
await first.kills();
const left = opens && read();
keeps("the system's key opens nothing of what it kept", NONE, () => kept(left));
keeps('but its name, and that a tab had it', NAMES, () => named(left));
told.length = asked.length = 0;
const again = starts(at('other', '/other'));
await comes(told, 'other');
again.acts(go(at('bank', '/account')));
holds('at the next start it is locked', true, await again.says('@LOCKED'));
await nap(1200);
holds('and nothing is asked for', '', asked.join('; '));
again.acts(type('open'), ENTER);
holds('and opens by the password', ALL, await comes(told, ALL));

/* It goes from behind the password. */
again.acts(box(1), type('open'), ENTER);
await again.says('@PASSWORD', 2);
await nap(1500);
await again.ends();
keeps("then the system's key opens all of it", '', misses);
told.length = 0;
const free = starts(at('other', '/other'));
await comes(told, 'other');
free.acts(go(at('bank', '/account')));
holds('taken from behind it, it opens by itself', ALL, await comes(told, ALL));
await free.ends();

const took = [...last.text.matchAll(/@PASSWORD (\d+)/g)].map(([, ms]) => Number(ms));
const said = [`one try of a password took ${took.join(', ')} ms on ${process.platform}`];
if (unread.length) said.push(`not run, because nothing is built here that reads a profile: ${unread.join('; ')}`);
for (const line of said) console.log(process.env.GITHUB_ACTIONS ? `::notice title=The password of a site::${line}` : line);
server.close();
server.closeAllConnections();
rmSync(profile, { recursive: true, force: true });
rmSync(picture, { force: true });
report(rows, last);
