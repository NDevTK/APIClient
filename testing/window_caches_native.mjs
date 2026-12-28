// Two tabs of one site: what the document of one does to its caches the other has, whose renderer is another one, whether it looked at them before or not.
//
//   node testing/window_caches_native.mjs --host <apiclient-host>
"use strict";
import { hostArguments } from './host_session.mjs';
import { scripted } from './scripted_windows.mjs';
import { TOP, click, command, type } from './window_places.mjs';

const args = hostArguments('window_caches_native.mjs', ['host']);
/* Each does as its first letter is told by a key: it says what stands in the caches, or changes them. */
const PAGE = (name) => `<!doctype html><title>${name}</title><script>
const tells = (...of) => fetch('/told?' + encodeURIComponent(['${name}', ...of].join(' ')));
const says = async () => { const all = []; for (const of of await caches.keys()) { const c = await caches.open(of); all.push(of + ':' + (await Promise.all((await c.keys()).map(async (key) => new URL(key.url).pathname + '=' + await (await c.match(key)).text()))).join(',')); } tells(all.join(' ')); };
const DOES = {
  s: says,
  a: async () => { const c = await caches.open('v1'); await c.put('/a', new Response('one')); await c.put('/b', new Response('two')); says(); },
  b: async () => { const c = await caches.open('v1'); await c.put('/a', new Response('three')); await c.delete('/b'); await caches.open('v2'); says(); },
  c: async () => { await caches.delete('v1'); says(); },
};
addEventListener('keydown', (e) => DOES[e.key]?.());
tells('ready');
</script>`;
const s = await scripted(args.host, (path, res) => {
  if (path === '/favicon.ico') return res.writeHead(404).end();
  res.writeHead(200, { 'content-type': 'text/html' });
  return res.end(PAGE(path === '/' ? 'first' : 'second'));
}, [], { isSolved: true });
const key = (letter) => [...click(300, TOP + 300), `key ${letter} Key${letter.toUpperCase()} ${letter.toUpperCase().charCodeAt(0)} ${letter}`];
const goes = (to) => [...command(`key ${to} Digit${to} ${48 + to}`), 'wait 300'];
await s.step('a page is there', [], ['first ready']);
await s.step('it keeps two replies', key('a'), ['first v1:/a=one,/b=two']);
await s.step('another tab of its site', [...command('key t KeyT 84'), 'wait 300', ...type(`${s.origin}/2`), 'key Enter Enter 13'], ['second ready']);
await s.step('finds them', key('s'), ['second v1:/a=one,/b=two']);
await s.step('and changes them', key('b'), ['second v1:/a=three v2:']);
await s.step('which the first has', [...goes(1), ...key('s')], ['first v1:/a=three v2:']);
await s.step('it takes one away', key('c'), ['first v2:']);
await s.step('which the second has', [...goes(2), ...key('s')], ['second v2:']);
await s.ends();
