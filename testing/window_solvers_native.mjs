// More pages that are solved at once than the machine has cores for: each solver waits for its turn, and none of that keeps the person waiting. A tab
// for each core has a page that works for longer than its timer waits, so that every core has a solver at work. The first tab and the last ask for
// what never comes, so that their solvers go no further than the clock, and wait for the next tick while no core is free. Then the last one is given a
// key, and the first one after it, and each says so to its server.
//
//   node testing/window_solvers_native.mjs --host <apiclient-host>
"use strict";
import { availableParallelism } from 'node:os';
import { hostArguments } from './host_session.mjs';
import { scripted } from './scripted_windows.mjs';
import { TOP, click, command, type } from './window_places.mjs';

const args = hostArguments('window_solvers_native.mjs', ['host']);
const tabs = availableParallelism() + 2;
const PAGE = (name, isLight) => `<!doctype html><title>${name}</title><script>
const tells = (what) => fetch('/told?${name} ' + what);
addEventListener('keydown', (e) => tells(e.key));
setInterval(() => { let sum = 0; for (let i = 0; i < ${isLight ? 1 : 20000}; i++) sum += i; document.title = '${name} ' + sum; }, 10);
${isLight ? "fetch('/never');" : ''}
tells('ready');
</script>`;
const s = await scripted(args.host, (path, res) => {
  if (path === '/never') return undefined;
  if (path === '/favicon.ico') return res.writeHead(404).end();
  res.writeHead(200, { 'content-type': 'text/html' });
  return res.end(PAGE(`page${path.slice(1)}`, ['/', `/${tabs - 1}`].includes(path)));
}, [], { isSolved: true });
const key = (letter) => `key ${letter} Key${letter.toUpperCase()} ${letter.toUpperCase().charCodeAt(0)} ${letter}`;
await s.step('the first page is there', [], ['page ready']);
for (let i = 1; i < tabs; i++) {
  await s.step(`and that of tab ${i + 1}`, [...command('key t KeyT 84'), 'wait 300', ...type(`${s.origin}/${i}`), 'key Enter Enter 13'], [`page${i} ready`]);
}
// The solver panel has the keys until the page is clicked.
await s.step('all of them are solved for a while, and the last takes a key', ['wait 5000', ...click(300, TOP + 300), key('x')], [`page${tabs - 1} x`]);
await s.step('and so does the first', [...command('key 1 Digit1 49'), 'wait 300', key('y')], ['page y']);
await s.ends();
