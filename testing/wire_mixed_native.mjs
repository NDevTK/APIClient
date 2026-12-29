// What an https: page asks plain HTTP for, against real Chrome's (Mixed Content §4): each way that a page and its frames have to ask, behind redirects
// too, of names and of numbers. One loopback port speaks both and notes by which each address was asked for. The page says what it heard of each. Then the
// same for a page by plain HTTP that has frames by https:, and for the first page where all that it asks for is by https: and comes.
//
//   node testing/wire_mixed_native.mjs --chrome <binary> --host <apiclient-host>
"use strict";
import { readFileSync } from 'node:fs';
import { launchChrome } from './chrome_launch.mjs';
import { hostArguments, hostSession, report } from './host_session.mjs';
import { plainAndSecure } from './plain_and_secure.mjs';

const args = hostArguments('wire_mixed_native.mjs', ['chrome', 'host']);

const HEAD = `const H = 'http://b.test:PORT/', IP = 'http://127.0.0.2:PORT/', AROUND = 'http://10.1.2.3:PORT/', FAR = 'http://8.7.6.5:PORT/', SECURE = 'https://b.test:PORT/';
const say = (k, v) => fetch('/said?' + encodeURIComponent(JSON.stringify([k, String(v).replaceAll('PORT', 'P')]))), wait = (n) => new Promise((r) => setTimeout(r, n)), led = (k) => SECURE + k + '?to=' + encodeURIComponent(H + k + 'to');`;
/* A frame of the page, which asks for a picture and an answer, and has a frame. */
const inner = (k) => `<script>const H = 'http://b.test:PORT/', i = new Image(); i.src = H + '${k}.png'; fetch(H + '${k}').catch(() => 0); document.write('<iframe src="' + H + '${k}.html"></iframe>')</${'script'}>`;
const PAGE = `<!doctype html><meta charset=utf-8><body><script>${HEAD}
const el = (tag, k, set) => { const e = document.createElement(tag); e.onload = () => say(k, 'load' + (e.currentSrc ? ' ' + new URL(e.currentSrc).protocol : '')); e.onerror = () => say(k, 'error'); e.onloadeddata = () => say(k, 'plays'); set(e); document.body.append(e); return e; };
const p = (k, f) => { try { Promise.resolve(f()).then((v) => say(k, v), (e) => say(k, e.name + ' ' + e.message)); } catch (e) { say(k, 'throws ' + e.name + ' ' + e.message); } };
const css = (t) => { const s = document.createElement('style'); s.textContent = t; document.head.append(s); };
const works = (text) => new Promise((r) => { const w = new Worker(text); w.onmessage = (e) => r(e.data); w.onerror = () => r('error'); });
const INNER = ${JSON.stringify(Object.fromEntries(['srcdoc', 'data', 'blob', 'alone'].map((k) => [k, inner(`in_${k}`)]))).replaceAll('</', '<\\/')};
(async () => {
  for (const [k, from] of [['img', H], ['own', 'http://a.test:PORT/'], ['loop', IP], ['around', AROUND], ['far', FAR], ['local', 'http://localhost:PORT/'], ['name', 'http://printer.local:PORT/']]) el('img', 'image_' + k + '.png', (e) => { e.src = from + 'image_' + k + '.png'; });
  el('img', 'image_set.png', (e) => { e.srcset = H + 'image_set.png'; });
  el('img', 'image_secure_set.png', (e) => { e.srcset = SECURE + 'image_secure_set.png'; });
  el('img', 'image_both.png', (e) => { e.srcset = H + 'image_both.png 1x'; e.src = H + 'image_other.png'; });
  el('img', 'image_cors.png', (e) => { e.crossOrigin = ''; e.src = H + 'image_cors.png'; });
  el('img', 'image_led.png', (e) => { e.src = led('image_led.png'); });
  el('input', 'image_input.png', (e) => { e.type = 'image'; e.src = H + 'image_input.png'; });
  document.body.insertAdjacentHTML('beforeend', '<picture><source srcset="' + H + 'image_picture.png"><img src="' + H + 'image_in_picture.png"></picture><p>x<i>x</i></p><svg><image href="' + H + 'image_svg.png" width=5 height=5 /></svg><div>text</div>');
  css('body { background: url(' + H + 'image_background.png) } p { list-style-image: url(' + H + 'image_list.png); display: list-item } i { background: image-set(url(' + H + 'image_of_set.png) 1x) }');
  css('@font-face { font-family: f; src: url(' + H + 'font.woff) } div { font-family: f }');
  p('font.woff', async () => (await document.fonts.load('10px f')).length);
  css('@import url(' + H + 'import.css);');
  el('video', 'poster.png', (e) => { e.poster = H + 'poster.png'; });
  el('video', 'video.mp4', (e) => { e.src = H + 'video.mp4'; });
  el('audio', 'audio.mp3', (e) => { e.src = H + 'audio.mp3'; });
  el('script', 'script.js', (e) => { e.src = H + 'script.js'; });
  el('script', 'module.js', (e) => { e.type = 'module'; e.src = H + 'module.js'; });
  el('link', 'style.css', (e) => { e.rel = 'stylesheet'; e.href = H + 'style.css'; });
  for (const [k, as] of [['pre.png', 'image'], ['pre.js', 'script'], ['pre.txt', 'fetch']]) el('link', k, (e) => { e.rel = 'preload'; e.as = as; e.href = H + k; if (as === 'fetch') e.crossOrigin = ''; });
  el('link', 'prefetch.txt', (e) => { e.rel = 'prefetch'; e.href = H + 'prefetch.txt'; });
  const frames = [el('iframe', 'frame.html', (e) => { e.src = H + 'frame.html'; }), el('iframe', 'frame_led.html', (e) => { e.src = led('frame_led.html'); })];
  el('iframe', 'frame_loop.html', (e) => { e.src = IP + 'frame_loop.html'; });
  p('fetch', async () => (await fetch(H + 'fetch')).status);
  p('fetch_no_cors', async () => (await fetch(H + 'fetch_no_cors', { mode: 'no-cors' })).type);
  for (const [k, from] of [['around', AROUND], ['loop', IP], ['far', FAR]]) p('fetch_' + k, async () => (await fetch(from + 'fetch_' + k)).status);
  p('fetch_led', async () => (await fetch(led('fetch_led'))).status);
  p('fetch_manual', async () => (await fetch(led('fetch_manual'), { redirect: 'manual' })).type);
  p('request', () => new Promise((r) => { const x = new XMLHttpRequest(); x.onloadend = () => r(x.status); x.open('GET', H + 'request'); x.send(); }));
  p('request_sync', () => { const x = new XMLHttpRequest(); x.open('GET', H + 'request_sync', false); x.send(); return x.status; });
  p('events', () => new Promise((r) => { const e = new EventSource(H + 'events'); e.onopen = () => r('open'); e.onerror = () => { r('error'); e.close(); }; }));
  p('socket', () => new WebSocket('ws://b.test:PORT/socket'));
  p('beacon', () => navigator.sendBeacon(H + 'beacon', 'x'));
  p('import.js', () => import(H + 'import.js'));
  p('cache', async () => (await caches.open('x')).add(H + 'cache'));
  p('worker_blob', () => works(URL.createObjectURL(new Blob(["fetch('" + H + "worker_blob').then((x) => postMessage(x.status), (e) => postMessage(e.name + ' ' + e.message))"]))));
  p('worker', () => works('/worker.js'));
  el('iframe', 'in_srcdoc', (e) => { e.srcdoc = INNER.srcdoc; }); el('iframe', 'in_data', (e) => { e.src = 'data:text/html,' + encodeURIComponent(INNER.data); });
  el('iframe', 'in_blob', (e) => { e.src = URL.createObjectURL(new Blob([INNER.blob], { type: 'text/html' })); }); el('iframe', 'in_alone', (e) => { e.sandbox = 'allow-scripts'; e.srcdoc = INNER.alone; });
  el('iframe', 'in_far', (e) => { e.src = SECURE + 'in.html'; });
  const goes = document.createElement('iframe'); document.body.append(goes); await wait(100); goes.contentWindow.location = H + 'goes.html';
  document.body.insertAdjacentHTML('beforeend', '<iframe name=n></iframe><form id=f target=n method=post action="' + H + 'form.html"><input name=a value=1></form>'); f.submit();
  await wait(4000);
  [...frames, goes].forEach((e, i) => { try { say('stays ' + i, e.contentDocument ? e.contentWindow.location.href : 'none'); } catch (e) { say('stays ' + i, e.name); } });
  say('entries', performance.getEntriesByType('resource').filter((e) => /\\/(frame|script|fetch|image_set|image_img|image_led|request)(_led)?(\\.\\w+)?(\\?|$)/.test(e.name)).map((e) => e.name.split(':')[0] + ' ' + e.name.replace(/^.*?PORT\\/|\\?.*/g, '') + ' ' + e.responseStatus).sort().join('; '));
  await wait(300); fetch('/end');
})();
</script>`;
const PAGES = {
  '/': PAGE,
  '/secure': PAGE.replaceAll(/http:\/\/(b\.test|[\d.]+):PORT/g, 'https://b.test:PORT').replace('ws:', 'wss:'),
  '/in.html': inner('in_far'),
  '/worker.js': `fetch('http://b.test:PORT/worker').then((x) => postMessage(x.status), (e) => postMessage(e.name + ' ' + e.message));`,
  '/plain': `<!doctype html><iframe src="https://b.test:PORT/in.html"></iframe><iframe sandbox="allow-scripts" src="https://b.test:PORT/in.html?alone"></iframe><iframe src="http://b.test:PORT/middle.html"></iframe>
<script>new Image().src = 'http://b.test:PORT/plain.png'; fetch('http://b.test:PORT/plain_fetch'); setTimeout(() => fetch('/end'), 4000);</script>`,
  '/middle.html': '<!doctype html><iframe src="https://a.test:PORT/deep.html"></iframe>',
  '/deep.html': `<!doctype html><iframe src="http://b.test:PORT/deeper.html"></iframe><iframe src="data:text/html,<img src='http://b.test:PORT/deep.png'>"></iframe>`,
};

const PNG = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==', 'base64');
const own = (path) => readFileSync(new URL(path, import.meta.url));
const FILES = { 'image/png': PNG, 'video/webm': own('../renderer/page/tests/cases/green.webm'), 'audio/wav': own('../renderer/page/tests/cases/silent.wav'), 'font/ttf': own('../fonts/src/tests/pictures.ttf') };
const KINDS = { png: 'image/png', js: 'text/javascript', css: 'text/css', html: 'text/html', mp4: 'video/webm', mp3: 'audio/wav', woff: 'font/ttf' };
let all = [], isOver = false, port = '';
const answers = (scheme) => (req, res) => {
  const url = new URL(req.url, 'http://x'), name = url.pathname.slice(1);
  if (name === 'end') { isOver = true; return res.end(); }
  if (name === 'said') { const [k, v] = JSON.parse(decodeURIComponent(url.search.slice(1))); all.push([k, `says ${v}`]); return res.end(); }
  if (!['', 'plain', 'secure', 'favicon.ico'].includes(name)) all.push([name, `asked by ${scheme}`]);
  const head = { 'access-control-allow-origin': '*', 'cache-control': 'no-store' }, to = url.searchParams.get('to');
  if (to) return res.writeHead(302, { ...head, location: to }).end();
  const kind = PAGES[url.pathname] && !/\./.test(name) ? 'text/html' : KINDS[name.split('.')[1]] ?? 'text/plain';
  return res.writeHead(200, { ...head, 'content-type': kind }).end(FILES[kind] ?? (PAGES[url.pathname] ?? '').replaceAll('PORT', port));
};
const server = await plainAndSecure(['a.test', 'b.test'], (scheme) => (req, res) => (res ? answers(scheme)(req, res) : undefined));
port = server.port;

/* How often a picture is asked for and in which order things are heard is a race. */
const found = () => {
  const by = new Map();
  for (const [k, v] of all) by.set(k, (by.get(k) ?? new Set()).add(v));
  return new Map([...by].map(([k, v]) => [k, [...v].sort().join(', ')]));
};
const rows = [];
let last;
for (const [seed, least] of [[`https://a.test:${port}/`, 55], [`http://a.test:${port}/plain`, 6], [`https://a.test:${port}/secure`, 65]]) {
  [all, isOver] = [[], false];
  const c = launchChrome(args.chrome, seed, server.chrome);
  for (const until = Date.now() + 40000; !isOver && Date.now() < until;) await new Promise((r) => setTimeout(r, 200));
  const chrome = found();
  await c.stop();
  const word = seed.replace(/:.*\d/, ':').replace(/:\/$/, ':');
  rows.push([`Chrome said enough of ${word}`, isOver && chrome.size >= least, `${chrome.size} things`]);
  [all, isOver] = [[], false];
  last = await hostSession(args, seed, { done: () => isOver, ms: 60000, extra: server.host });
  const host = found();
  for (const what of new Set([...chrome.keys(), ...host.keys()])) {
    const [want, got] = [chrome, host].map((of) => of.get(what));
    rows.push([`${word} ${what}`, want === got, want === got ? want : `Chrome ${want}, host ${got}`]);
  }
}
server.closes();
report(rows, last);
