// What a server has the browser take away of its site by `Clear-Site-Data`, against real Chrome's (Clear Site Data §4): cookies, stores, caches and the
// workers that serve pages, for each word of the header, each way that a request is made, and in frames of other sites. The pages find out what is left.
//
//   node testing/wire_clear_site_data_native.mjs --host <apiclient-host> --chrome <Chrome's binary>
"use strict";
import { hostArguments, report } from './host_session.mjs';
import { pageOf, pagesBeside } from './pages_beside.mjs';

const args = hostArguments('wire_clear_site_data_native.mjs', ['host', 'chrome']);

const HELPS = `const own = () => fetch('/kept?' + location.host).then((r) => r.text());
/* Something of each kind, and the answer that the HTTP cache has. */
let was;
const fills = async () => {
  document.cookie = 'own=1'; document.cookie = 'site=1; domain=' + location.hostname.split('.').slice(-2).join('.'); document.cookie = 'apart=1; Secure; SameSite=None; Partitioned';
  localStorage.setItem('local', 1); sessionStorage.setItem('session', 1);
  await (await caches.open('v1')).put('/x', new Response('x'));
  await navigator.serviceWorker.register('/worker.js', { scope: '/nowhere' });
  was = await own();
};
const left = async () => {
  const all = [...document.cookie.split('; ').filter(Boolean).map((of) => of.split('=')[0]).sort(), ...Object.keys(localStorage), ...Object.keys(sessionStorage), ...await caches.keys()];
  if ((await navigator.serviceWorker.getRegistrations()).length) all.push('worker');
  if (await own() === was) all.push('cached');
  return all.join(' ') || 'nothing';
};
const header = (value) => '/header?' + encodeURIComponent(value);
const image = (src) => new Promise((r) => { const i = new Image(); i.onload = i.onerror = r; i.src = src; });
const inFrame = (src) => new Promise((r) => { const frame = document.createElement('iframe'); addEventListener('message', (e) => { frame.remove(); r(e.data); }, { once: true }); frame.src = src; document.body.append(frame); });`;

const PAGES = {
  words: `for (const value of ['"cookies"', '"storage"', '"cache"', '"*"', '"cookies", "storage"', 'cookies', '"wrong", "cache"', '"executionContexts"', '"cookies" "storage"', '"cookies", "\\u00e9"']) {
      await fills(); await fetch(header(value)); say(value, await left()); }
    await fills(); await fetch(header('"cookies"') + '&sets'); say('that sets one', await left());
    await fills(); await fetch(header('"cache"') + '&two'); say('two headers', await left());`,
  ways: `const all = header('"*"');
    for (const [what, how] of [['omit', { credentials: 'omit' }], ['post', { method: 'POST' }], ['error', { redirect: 'error' }]]) { await fills(); await fetch(all, how).catch(() => 0); say(what, await left()); }
    await fills(); await fetch('/leads?' + encodeURIComponent('"*"')); say('a redirect', await left());
    await fills(); await image(all); say('a picture', await left());
    await fills(); say('a frame', await inFrame('/within?own'), await left());
    await fills(); await image(at('sub.a', all)); say('a host of the site', await left());
    await fills(); await image(at('b', all)); say('another site', await left());
    await fills(); const channel = new BroadcastChannel('x'); const heard = []; addEventListener('storage', (e) => heard.push(e.key)); const other = document.createElement('iframe'); other.src = '/listens'; await new Promise((r) => { other.onload = r; document.body.append(other); });
    await fetch(all); await wait(300); say('other documents hear', ...heard, other.contentWindow.heard.join(), await left());`,
  frames: `await fills();
    say('before', await inFrame(at('b', '/fills')));
    say('in a frame', await inFrame(at('b', '/within?own')), await left());
    say('filled', await inFrame(at('b', '/fills')));
    await image(at('b', header('"*"'))); say('by the page', await inFrame(at('b', '/tells')));
    say('and the frame has this one go', await inFrame(at('b', '/clears?' + encodeURIComponent(at('a', header('"*"'))))), await left());`,
  /* Within the pages of a. */
  fills: `await fills(); parent.postMessage(await left(), '*');`,
  tells: `was = await own(); parent.postMessage((await left()).replace(/ ?cached/, ''), '*');`,
  within: `await fills(); await fetch(header('"*"')); parent.postMessage(await left(), '*');`,
  clears: `await image(decodeURIComponent(location.search.slice(1))); parent.postMessage('asked', '*');`,
  listens: `window.heard = []; addEventListener('storage', (e) => heard.push(String(e.key)));`,
};
const ORDER = ['words', 'ways', 'frames'];

let count = 0;
const answers = (name, { url, res, text }) => {
  if (name === 'worker.js') return text('text/javascript', '');
  if (name === 'kept') { res.writeHead(200, { 'content-type': 'text/plain', 'cache-control': 'max-age=1000' }); return res.end(String(++count)); }
  const value = Buffer.from(decodeURIComponent(url.search.slice(1).split('&')[0]), 'utf8').toString('latin1');
  const more = { ...(url.search.endsWith('&sets') && { 'set-cookie': 'set=1' }) };
  if (name === 'header') return text('text/plain', 'x', { 'clear-site-data': url.search.endsWith('&two') ? ['"cookies"', value] : value, ...more });
  if (name === 'leads') { res.writeHead(302, { location: '/plain', 'clear-site-data': value }); return res.end(); }
  if (PAGES[name]) return text('text/html', pageOf(name, PAGES[name], { helps: HELPS, next: ORDER.includes(name) ? ORDER[ORDER.indexOf(name) + 1] : undefined }));
  return text('text/plain', 'x');
};
const { rows } = await pagesBeside(args, { name: 'clear-site-data', first: ORDER[0], last: ORDER.at(-1), headers: ['cookie'], answers }, 20);
report(rows);
