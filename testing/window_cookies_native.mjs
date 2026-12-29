// The cookies of the profile in the host as a person has it. Two tabs of one site, each origin of which has a renderer of its own: what one sets is in
// the other's next read of `document.cookie`, and in a request behind the end of the cookie process, which this kills. The host is started again on the
// profile: with the last session every cookie is there, without it those that have an expiry, and in no file of the profile can one be read. What
// a page left in `localStorage` is there each time, and where the disk is slow the page waits for it and the window does not. Then the person takes
// away what the sites keep, in the list of them, while a page of one is open, and what another site wrote in another window since that list was made
// goes too.
//
//   node testing/window_cookies_native.mjs --host <apiclient-host>
"use strict";
import { execFileSync, spawn } from 'node:child_process';
import { mkdtempSync, readFileSync, readdirSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { hostArguments, killsLate, report } from './host_session.mjs';
import { ADDRESS, TOP, click, command, go, type } from './window_places.mjs';

const args = hostArguments('window_cookies_native.mjs', ['host']);
const nap = (ms) => new Promise((r) => setTimeout(r, ms));
const rows = [], told = [], asked = [];
const holds = (what, wanted, found) => rows.push([what, found === wanted, found === wanted ? found : `${found}, and it is to be ${wanted}`]);

const TELLS = 'const tells = (what) => fetch("/told?" + encodeURIComponent(what));';
const PAGES = {
  '/first': `<title>first</title><body style="background: gray"><script>${TELLS}
    onclick = () => open("http://b.shop.test:" + location.port + "/second");
    onmessage = (e) => { document.cookie = "both=3; Domain=shop.test"; e.source.postMessage("it is set", "*"); };
    localStorage.left = "here"; localStorage.gone = 1; delete localStorage.gone;
    tells("first " + document.cookie);</script>`,
  '/second': `<title>second</title><body><script>${TELLS}
    onmessage = () => { tells("second " + document.cookie); };
    opener.postMessage("set it", "*");
    onclick = async () => { await fetch("/asked"); };</script>`,
  '/again': `<title>again</title><body><script>${TELLS}
    onstorage = (e) => tells("heard " + e.key + " " + JSON.stringify(localStorage));
    tells("again " + document.cookie + " " + JSON.stringify(localStorage));</script>`,
  '/late': `<title>late</title><body><script>${TELLS}
    localStorage.late = "late-item"; document.cookie = "late=1; Max-Age=9999";
    caches.open("late").then((cache) => cache.put("/x", new Response("late-body"))).then(() => tells("late is written"));</script>`,
};
const server = createServer((req, res) => {
  const { pathname, search } = new URL(req.url, 'http://a.test');
  if (pathname === '/told') { told.push(decodeURIComponent(search.slice(1))); return res.writeHead(204).end(); }
  if (pathname !== '/favicon.ico') asked.push(`${pathname} ${req.headers.cookie ?? ''}`);
  const set = pathname === '/first' ? { 'set-cookie': ['kept=secret-1; Max-Age=9999; Domain=shop.test', 'session=secret-2; Domain=shop.test', 'own=secret-4; HttpOnly'] } : {};
  return res.writeHead(200, { 'content-type': 'text/html', ...set }).end(`<!doctype html>${PAGES[pathname] ?? ''}`);
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const profile = mkdtempSync(join(tmpdir(), 'window-cookies-'));
const env = Object.fromEntries(Object.entries(process.env).filter(([k]) => !/^https?_proxy$/i.test(k)));
const last = { code: '0', text: '' };

function starts(path, ...more) {
  const seed = `http://a.shop.test:${server.address().port}${path}`;
  const host = spawn(args.host, ['--user-data-dir', profile, '--host-resolver-rules', 'MAP * 127.0.0.1', '--disable-solver', '--scripted-window', '-', '--seed', seed, ...more], { stdio: ['pipe', 'ignore', 'pipe'], env });
  host.stdin.on('error', () => { /* it ended, which `close` reads */ });
  host.stderr.on('data', (d) => { last.text += d; });
  const ended = new Promise((r) => host.on('close', (code, signal) => r(signal ?? String(code))));
  return {
    acts: (acts) => host.stdin.write(`${acts.join('\n')}\n`),
    async ends() {
      host.stdin.end('close\n');
      const kill = killsLate(host, 20000), code = await ended;
      clearTimeout(kill);
      if (code !== '0') last.code = code;
    },
  };
}
/** The first of `all` that `is` true of, once there is one. */
async function comes(all, is) {
  for (const end = Date.now() + 15000; !all.some(is) && Date.now() < end;) await nap(50);
  return all.find(is) ?? 'nothing';
}

const host = starts('/first');
holds('a page has what its reply set', 'first kept=secret-1; session=secret-2', await comes(told, (of) => of.startsWith('first ')));
await nap(500);
host.acts(click(300, TOP + 200));
holds('what one tab sets is in the next read of another', 'second kept=secret-1; session=secret-2; both=3', await comes(told, (of) => of.startsWith('second ')));
const pids = /@PROCESS \{"role":"cookies".*?"pids":\[([\d,]+)\]/.exec(last.text)?.[1].split(',').map(Number) ?? [];
rows.push(['one process has the cookies', pids.length > 0, `${pids}`]);
if (pids.length) process.kill(pids.at(-1), 'SIGKILL');
await nap(300);
host.acts(click(300, TOP + 200));
holds('behind the end of that process a request has them all', '/asked kept=secret-1; session=secret-2; both=3', await comes(asked, (of) => of.startsWith('/asked')));
await host.ends();

const files = () => readdirSync(profile, { recursive: true, withFileTypes: true }).filter((of) => of.isFile()).map((of) => join(of.parentPath, of.name));
const open = files().filter((of) => /secret-\d/.test(readFileSync(of, 'latin1')));
rows.push(['no file of the profile has one in it', open.length === 0 && files().some((of) => of.endsWith('Cookies')), open.join(', ') || `${files().length} files were read`]);
/* What the sites keep beside their cookies. */
const stored = () => files().filter((of) => /(Local|Site) Storage/.test(of));
const named = stored().filter((of) => /shop|left|here/.test(readFileSync(of, 'latin1')));
rows.push(['nor what a site keeps beside them, or its name', stored().length > 0 && named.length === 0, named.join(', ') || `${stored().length} files were read`]);

const all = 'kept=secret-1; session=secret-2; own=secret-4; both=3';
for (const [what, more, wanted] of [['with the last session', ['--restore-last-session'], all], ['without it', [], 'kept=secret-1']]) {
  asked.length = 0;
  const again = starts('/again', ...more);
  holds(`a request of the next start, ${what}`, `/again ${wanted}`, await comes(asked, (of) => of.startsWith('/again')));
  const found = await comes(told, (of) => of.startsWith('again '));
  rows.push([`localStorage ${what}`, found.endsWith(' {"left":"here"}'), found]);
  told.length = 0;
  await again.ends();
}
if (process.platform !== 'win32') {
  // A disk that gives nothing until it is let: the file is a pipe, which is read for its first record and then for all.
  const [file] = stored().filter((of) => /Local Storage/.test(of)), kept = `${file}.kept`;
  renameSync(file, kept);
  execFileSync('mkfifo', [file]);
  const slow = starts('/again');
  await nap(2500);
  const quiet = last.text.length;
  slow.acts(['look 100 40 900 36', ...ADDRESS, ...type('there'), 'changed']);
  for (const end = Date.now() + 15000; !last.text.slice(quiet).includes('@CAME') && Date.now() < end;) await nap(50);
  holds('while the disk gives nothing no page is there', 0, told.filter((of) => of.startsWith('again ')).length);
  rows.push(['and the window goes on', last.text.slice(quiet).includes('@CAME'), /@CAME \d+/.exec(last.text.slice(quiet))?.[0] ?? 'it stands still']);
  const does = (what) => new Promise((r) => spawn('sh', ['-c', what, 'sh', file, kept]).on('close', r));
  await does('cat "$2" > "$1"');
  await does('cat "$2" > "$1"');
  // It opens the file once more to say when it was used, for which a pipe has to have a reader.
  const reader = spawn('sh', ['-c', 'exec sleep 60 <> "$1"', 'sh', file]);
  holds('and the page has its items as they come', 'again kept=secret-1 {"left":"here"}', await comes(told, (of) => of.startsWith('again ')));
  told.length = 0;
  await slow.ends();
  reader.kill();
  rmSync(file, { force: true });
  renameSync(kept, file);
}
const removes = starts('/again');
await comes(told, (of) => of.startsWith('again '));
const list = ['down Shift ShiftLeft 16', ...command('key Delete Delete 46'), 'up Shift ShiftLeft 16'];
removes.acts(list);
await nap(2500);
/* Behind the ways to the other two lists a link takes all away, once it asked, and the next what the first site has, once that asked. That is taken first. */
const TABS = ['key Tab Tab 9', 'key Tab Tab 9', 'key Tab Tab 9'], ENTER = 'key Enter Enter 13', FIRST = [...TABS, 'key Tab Tab 9', ENTER, 'wait 1500'];
removes.acts([...FIRST, 'move 10 400', 'press', 'release', 'wait 800', ...FIRST]);
await nap(6500);
holds('what a site keeps does not go by one press, nor by another behind a press beside it', 0, told.filter((of) => of.startsWith('heard ')).length);
removes.acts(FIRST);
holds('the open page hears that all of its site is gone', 'heard null {}', await comes(told, (of) => of.startsWith('heard ')));
await nap(1000);
/* Another site, which the list has not. */
const late = () => new Set(stored().map((of) => /(Local|Site) Storage/.exec(of)[0])).size;
removes.acts([...command('key n KeyN 78'), 'window 2', ...go(`http://localhost:${server.address().port}/late`)]);
await comes(told, (of) => of === 'late is written');
for (const end = Date.now() + 15000; late() < 2 && Date.now() < end;) await nap(100);
holds('a site writes in another window behind the list', 2, late());
removes.acts(['window 1']);
removes.acts([...TABS, ENTER, 'wait 1500', ...TABS, ENTER, 'wait 500']);
told.length = asked.length = 0;
removes.acts(go(`http://a.shop.test:${server.address().port}/again`));
holds('its next request has no cookie', '/again ', await comes(asked, (of) => of.startsWith('/again')));
holds('and it finds nothing', 'again  {}', await comes(told, (of) => of.startsWith('again ')));
await removes.ends();
holds('nor is anything in the profile of the site that the list had not', 0, late());
/* The file of the isolated sites is one that does not open. */
const walls = join(profile, 'Default', 'Isolated Sites');
writeFileSync(walls, 'apiclient-isolated-sites/1\n');
asked.length = 0;
const lost = starts('/again', '--restore-last-session');
await nap(4000);
holds('without the walls that the person set nothing is asked for', 0, asked.length);
lost.acts([...TABS, ENTER]);
holds('until they saw that and went on', '/again ', await comes(asked, (of) => of.startsWith('/again')));
await lost.ends();
holds('and the file stands as it was', 'apiclient-isolated-sites/1\n', readFileSync(walls, 'latin1'));
rmSync(walls);
asked.length = told.length = 0;
const empty = starts('/again', '--restore-last-session');
holds('nor does the next start', 'again  {}', await comes(told, (of) => of.startsWith('again ')));
await empty.ends();
server.close();
server.closeAllConnections();
rmSync(profile, { recursive: true, force: true });
report(rows, last);
