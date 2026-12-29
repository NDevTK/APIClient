// A site that the person puts behind a password, in a profile that several starts of the host have. What it keeps is in no file but sealed, and nothing
// of it is asked for before the person wrote the password: not at the start behind one that was killed while the site was open, and not once its last
// tab closed, with which the processes of its pages end. A wrong password asks for nothing either. A page can draw the browser's box in its own area
// and no pixel above that. The time that a try takes is said, for GitHub as an annotation too.
//
//   node testing/window_locks_native.mjs --host <apiclient-host>
"use strict";
import { spawn } from 'node:child_process';
import { mkdtempSync, readFileSync, readdirSync, rmSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { hostArguments, killsLate, report } from './host_session.mjs';
import { MIDDLE, TOP, click, command, go as goes, type } from './window_places.mjs';

const args = hostArguments('window_locks_native.mjs', ['host']);
const nap = (ms) => new Promise((r) => setTimeout(r, ms));
const rows = [], told = [], asked = [];
const holds = (what, wanted, found) => rows.push([what, found === wanted, found === wanted ? String(found) : `${found}, and it is to be ${wanted}`]);

const TELLS = 'const tells = (what) => fetch("/told?" + encodeURIComponent(what));';
/* Another site draws all that it can, and asks the locked one for what it can. */
const PAGES = {
  '/bank': `<title>account 4711</title><body><script>${TELLS} localStorage.left ??= "secret-1"; tells("bank " + localStorage.left + " " + document.cookie)</script>`,
  '/other': `<title>other</title><body style="margin:0;background:#ff0000"><script>${TELLS}
    tells("other");
    onkeydown = (e) => { if (e.key === "a") fetch("http://bank.test:" + location.port + "/bank", { mode: "no-cors", credentials: "include" }).then(() => tells("reached"), () => tells("refused")); };</script>`,
};
const server = createServer((req, res) => {
  const { pathname: path, search } = new URL(req.url, 'http://a.test');
  // A tab that was locked goes to the first page of the site: where the person was in it is not kept.
  const pathname = path === '/' && req.headers.host.startsWith('bank.test') ? '/bank' : path;
  if (pathname === '/told') { told.push(decodeURIComponent(search.slice(1))); return res.writeHead(204).end(); }
  if (req.headers.host.startsWith('bank.test') && pathname !== '/favicon.ico') asked.push(`${pathname} ${req.headers.cookie ?? ''}`);
  const set = pathname === '/bank' && !req.headers.cookie ? { 'set-cookie': 'kept=secret-2; Max-Age=9999' } : {};
  return res.writeHead(200, { 'content-type': 'text/html', 'cache-control': 'no-store', ...set }).end(`<!doctype html>${PAGES[pathname] ?? ''}`);
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const at = (site, path) => `http://${site}.test:${server.address().port}${path}`;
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
const files = () => readdirSync(profile, { recursive: true, withFileTypes: true }).filter((of) => of.isFile()).map((of) => join(of.parentPath, of.name));
/** The processes that the pages of a site have had, for the person and for the solver. */
const renderers = (text, site) => [...text.matchAll(/@RENDERER \{"isVisit":\w+,"pids":\[([\d,]+)\],"url":"([^"]*)"/g)].filter(([, , url]) => url.startsWith(at(site, ''))).flatMap(([, pids]) => pids.split(',').map(Number));
const isAlive = (pid) => { try { process.kill(pid, 0); return true; } catch { return false; } };
const ALL = 'bank secret-1 kept=secret-2';

const first = starts(at('other', '/other'));
await comes(told, 'other');
first.acts(go(at('bank', '/bank')));
holds('the site before it has a password', ALL, await comes(told, ALL));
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
first.acts(command('key t KeyT 84'), go(at('other', '/other')));
await comes(told, 'other');
asked.length = 0;
first.acts(STANDS, ...click(300, TOP + 100), 'key a KeyA 65 a');
holds('another site asks it for something', 'refused', await comes(told, 'refused'));
holds('and nothing is sent there', '', asked.join('; '));

/* Its only tab closes, and the other one stays. */
first.acts(command('key 1 Digit1 49'), STANDS, command('key w KeyW 87'));
holds('it locks as its last tab closes', true, await first.says('@LOCKS'));
for (const end = Date.now() + 10000; before.some(isAlive) && Date.now() < end;) await nap(100);
holds('and the processes of its pages are gone', 'some, and 0 now', `${before.length ? 'some' : 'none'}, and ${before.filter(isAlive).length} now`);

/* The box, and what a page can draw of it. */
const EDGE = [[200, TOP - 5], [200, TOP + 60]];
const [above, below] = await first.pixels(EDGE);
holds('a page draws in its own area', 'ff0000', below);
told.length = asked.length = 0;
first.acts(go(at('bank', '/bank')));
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

/* The person leaves the machine: the tab stays, and asks for the password. */
await nap(1000);
told.length = asked.length = 0;
const lost = renderers(first.text(), 'bank');
first.acts('away');
holds('it locks as the person leaves the machine', true, await first.says('@LOCKED', 2));
for (const end = Date.now() + 10000; lost.some(isAlive) && Date.now() < end;) await nap(100);
holds('with the processes of its pages', 0, lost.filter(isAlive).length);
await nap(1200);
holds('and asks for nothing', '', asked.join('; '));
first.acts(type('open'), ENTER);
holds('its tab opens by the password', ALL, await comes(told, ALL));

/* The browser is killed while it is open. */
await nap(1500);
await first.kills();
const secret = files().filter((of) => /secret-\d|bank|4711/.test(readFileSync(of, 'latin1')));
holds('no file has what it kept, or its name', '', secret.join(', '));
told.length = asked.length = 0;
const again = starts(at('other', '/other'));
await comes(told, 'other');
again.acts(go(at('bank', '/bank')));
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
told.length = 0;
const free = starts(at('other', '/other'));
await comes(told, 'other');
free.acts(go(at('bank', '/bank')));
holds('taken from behind it, it opens by itself', ALL, await comes(told, ALL));
await free.ends();

const took = [...last.text.matchAll(/@PASSWORD (\d+)/g)].map(([, ms]) => Number(ms));
const said = `one try of a password took ${took.join(', ')} ms`;
console.log(said);
if (process.env.GITHUB_ACTIONS) console.log(`::notice title=The password of a site::${said}, on ${process.platform}`);
server.close();
server.closeAllConnections();
rmSync(profile, { recursive: true, force: true });
rmSync(picture, { force: true });
report(rows, last);
