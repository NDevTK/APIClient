// The person's switch for the solver, in the head of its panel for all sites and in the box of a site for that one. Off means that every process that
// solves has ended and that the server hears nothing more of them; on again a page is solved once the person loads it, and not before; a site that is
// off stands beside one that is solved; and all of it is so in the next session.
//
//   node testing/window_unsolved_native.mjs --host <apiclient-host>
"use strict";
import { mkdtempSync, rmSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { hostArguments } from './host_session.mjs';
import { BLUE, nap, panelWindow, until } from './panel_window.mjs';
import { command, type } from './window_places.mjs';

const args = hostArguments('window_unsolved_native.mjs', ['host']);
// More requests than a solver sends while this looks on: each is behind a check that a visit does not pass.
const PAGE = `<!doctype html><title>Shop</title><h1>Shop</h1><script>
${Array.from({ length: 600 }, (_, i) => `if (location.hash === '#a${i}') fetch('/api/${i}');`).join('\n')}
</script>`;
let heard = [];
const server = createServer((req, res) => {
  heard.push(`${req.headers.host.split('.')[0]} ${req.url.split('/')[1]}`);
  res.writeHead(200, { 'content-type': req.url === '/' ? 'text/html' : 'application/json' }).end(req.url === '/' ? PAGE : '{}');
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const at = (host) => `http://${host}.test:${server.address().port}/`;
const count = (what) => heard.filter((of) => of === what).length;

const rows = [];
const holds = (name, is, said = '') => { rows.push(!!is); console.log(`  ${is ? 'PASS' : 'FAIL'} ${name}${is ? '' : ` (${said || 'it does not'})`}`); };
const profile = mkdtempSync(join(tmpdir(), 'window-'));
let w = null;
const opens = (host) => { heard = []; w = panelWindow(args.host, at(host), [], profile); };
/** The processes that solve and are there now. */
const solvers = () => {
  const lines = w.text().match(/@RENDERER [^\n]*/g) ?? [];
  const pids = lines.map((line) => JSON.parse(line.slice(10))).filter((of) => !of.isVisit).flatMap((of) => of.pids);
  return pids.filter((pid) => { try { process.kill(pid, 0); return true; } catch { return false; } });
};
const SWITCH = [1372, 104], IS_OFF = 0x80868b, RELOAD = [1354, 201], SITE = [134, 62];
/** Nothing solves any more, and once what was under way is through the server hears nothing for so long. */
async function rests(name, host) {
  const isGone = await until(() => solvers().length === 0);
  await nap(500);
  const before = count(`${host} api`);
  await nap(3000);
  const more = count(`${host} api`) - before;
  holds(name, isGone && before > 0 && !more, `${solvers().length} processes solve, and the server heard ${before} and then ${more} requests`);
}
const solves = (host, least = 5) => until(() => solvers().length && count(`${host} api`) >= least, 60000);
const goesTo = (address) => w.put(...command('key t KeyT 84'), 'wait 300', ...type(address), 'key Enter Enter 13');

opens('a');
holds('the solver sends what it finds', await solves('a'));
w.click(SWITCH);
await rests('off, its processes are gone and the server hears nothing more', 'a');
holds('the switch in the head is off', (await w.places(IS_OFF, 8, [1356, 94, 1388, 114])).length);
const loads = count('a ');
w.click(SWITCH);
await nap(2000);
holds('on again, the page is not loaded by itself', count('a ') === loads && !solvers().length);
heard = [];
w.click(RELOAD);
holds('and is solved once the person loads it', await solves('a'));
w.click(SITE);
// The row is so far above the button that closes the box.
const closes = await w.first(BLUE, 40, [400, 200, 700, 800]);
// A press so soon behind the box is not meant for it.
await nap(1000);
w.click([250, closes[1] - 107]);
await rests('off for the site, the same', 'a');
w.click(closes);
goesTo(at('b'));
holds('while another site is solved beside it', await solves('b'));
heard = [];
goesTo(at('a'));
await until(() => count('a '));
await nap(3000);
holds('and a new page of that site is not', count('a ') === 1 && !count('a api'), heard.join(', '));
const first = await w.close();

opens('a');
await until(() => count('a '));
await nap(3000);
holds('in the next session the site is not solved', count('a ') && !solvers().length && !count('a api'), heard.join(', '));
goesTo(at('b'));
holds('and the other one is', await solves('b'));
w.click(SWITCH);
await rests("until the switch for all is off", 'b');
const second = await w.close();

opens('b');
await until(() => count('b '));
await nap(3000);
holds('in the session after that nothing is solved', count('b ') && !solvers().length && !count('b api'), heard.join(', '));
const third = await w.close();
holds('no process of the host ended with a panic', !first && !second && !third, first ?? second ?? third);
server.close();
server.closeAllConnections();
rmSync(profile, { recursive: true, force: true });
console.log(`${rows.filter(Boolean).length} of ${rows.length} hold`);
process.exit(rows.every(Boolean) ? 0 : 1);
