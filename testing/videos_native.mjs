// The pictures of videos against real Chrome's. One loopback server serves pages with small films (video/tests/films): some in other sizes than their own
// and by each `object-fit`, some that fade, are round or are turned, one behind its poster, some at another time than the first, some that a page has as a
// Blob, in a `data:` address or appends to a MediaSource in parts, some that are played to their end, some of WebM, and some that a page draws on canvases. Once a page says that it is there, the pixels of
// the window are compared with those of Chrome, video by video. Of a film that is broken in its middle the page says what it hears of that.
//
// Without a graphics processor Chrome 159 has a picture in red, green and blue, and cuts off what no screen has of these, before it makes it larger or
// smaller, by whole numbers that say less than its equations do. So where two colours meet its pixels may be others, and what is compared is how far they
// are apart in the mean: one colour that is another, or another picture of the same film, is further.
// `--pictures <dir>` keeps the two pictures of each page with a video that differs, as PPM files.
//
//   node testing/videos_native.mjs --chrome <binary> --host <apiclient-host> [--pictures <dir>]
"use strict";
import { readFileSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { join } from 'node:path';
import { chromeWindow, pixels } from './chrome_window.mjs';
import { hostArguments } from './host_session.mjs';
import { scripted } from './scripted_windows.mjs';
import { TOP } from './window_places.mjs';

const args = hostArguments('videos_native.mjs', ['chrome', 'host'], ' [--pictures <dir>]');
const SIZE = [800, 520], ROOT = new URL('..', import.meta.url);
const FILES = {
  'cabac.mp4': 'video/tests/films/arithmetic.mp4', 'cavlc.mp4': 'video/tests/films/lengths.mp4', 'parts.mp4': 'renderer/page/tests/cases/pictures.mp4',
  'broken.mp4': 'video/tests/films/arithmetic.mp4', 'vp9.webm': 'video/tests/films/vp9.webm', 'both.webm': 'renderer/page/tests/cases/both.webm',
  'av1.webm': 'video/tests/films/av1.webm', 'deep.mp4': 'video/tests/films/deep.mp4',
};
/* Of each video its name, where it stands, what it has and how it looks. */
const page = (videos, script) => ({
  videos,
  html: `<!doctype html><title>videos</title><style>body { margin: 0; background: #cdf } video { position: absolute; display: block }</style><body>
${videos.map(([name, left, top, width, height, has = '', style = '']) => `<video id=${name} muted ${has} style="left:${left}px;top:${top}px;width:${width}px;height:${height}px;${style}"></video>`).join('\n')}
<script>const tells = (what) => fetch('/told?' + encodeURIComponent(what), { mode: 'no-cors' });
onerror = (what) => tells(what); onunhandledrejection = (e) => tells(e.reason);
const all = [...document.querySelectorAll('video')];
const on = (of, kind) => new Promise((r) => of.addEventListener(kind, r, { once: true }));
// Chrome 159 may go on to show what it had before a place that it goes to at once.
const rests = () => new Promise((r) => setTimeout(r, 500));
const there = (of) => of.readyState > 1 || on(of, 'loadeddata');
const at = (of, time) => { const is = on(of, 'seeked'); of.currentTime = time; return is; };
const bytes = (name) => fetch(name).then((r) => r.arrayBuffer());
const stream = async (of, kind = 'video/mp4; codecs="avc1.64000a"') => { const m = new MediaSource(); of.src = URL.createObjectURL(m); await on(m, 'sourceopen'); return [m, m.addSourceBuffer(kind)]; };
const put = (to, what) => { const is = on(to, 'updateend'); to.appendBuffer(what); return is; };
onmousedown = () => { const names = PAGES; location = '/' + names[names.indexOf(location.pathname.slice(1) || names[0]) + 1]; };
let says = 'there';
(async () => { ${script}; tells(says); })();</script>`,
});
const PAGES = {
  sizes: page([
    ['itself', 10, 10, 98, 70, 'src=cabac.mp4'], ['larger', 120, 10, 300, 200, 'src=cabac.mp4'], ['smaller', 430, 10, 41, 30, 'src=cabac.mp4'],
    ['contained', 480, 10, 300, 100, 'src=cavlc.mp4', 'background:#444'], ['covers', 480, 120, 150, 200, 'src=cavlc.mp4', 'object-fit:cover'],
    ['as-it-is', 640, 120, 60, 60, 'src=cavlc.mp4', 'object-fit:none;object-position:0 100%'], ['filled', 640, 190, 150, 60, 'src=cavlc.mp4', 'object-fit:fill'],
    ['within-borders', 10, 220, 196, 140, 'src=cabac.mp4', 'border:7px solid #060;padding:5px'],
  ], 'await Promise.all(all.map(there))'),
  looks: page([
    ['fades', 10, 10, 196, 140, 'src=cabac.mp4', 'opacity:.4'], ['round', 220, 10, 196, 140, 'src=cabac.mp4', 'border-radius:30px'],
    ['scaled', 10, 170, 98, 70, 'src=cabac.mp4', 'transform:scale(1.5);transform-origin:0 0'], ['turned', 480, 60, 196, 140, 'src=cavlc.mp4', 'transform:rotate(30deg)'],
    ['veiled', 220, 170, 196, 140, `src=cabac.mp4 poster="data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='90' height='90'%3E%3Crect width='90' height='90' fill='%23c60'/%3E%3C/svg%3E"`],
  ], 'await Promise.all(all.map(there))'),
  times: page([
    ['between', 10, 10, 196, 140, 'src=cabac.mp4'], ['last', 220, 10, 196, 140, 'src=cavlc.mp4'], ['back', 430, 10, 196, 140, 'src=cabac.mp4'],
    ['played', 10, 170, 196, 140, 'src=cabac.mp4'], ['stopped', 220, 170, 196, 140, 'src=cavlc.mp4'],
  ], `await Promise.all(all.map(there)); const [between, last, back, played, stopped] = all;
    await Promise.all([at(between, 0.75), at(last, 9), at(back, 1.3)]);
    await rests(); await at(back, 0.45);
    const ends = on(played, 'ended'); await Promise.all([played.play(), stopped.play()]); await ends; stopped.pause(); await at(stopped, 0.35)`),
  own: page([
    ['blob', 10, 10, 196, 140], ['address', 220, 10, 196, 140], ['stream', 430, 10, 256, 192], ['cut', 10, 170, 256, 192],
  ], `const [blob, address, whole, cut] = all, film = await bytes('cabac.mp4'), parts = await bytes('parts.mp4');
    blob.src = URL.createObjectURL(new Blob([film], { type: 'video/mp4' })); await there(blob); await at(blob, 0.6);
    address.src = 'data:video/mp4;base64,' + btoa(String.fromCharCode(...new Uint8Array(film))); await there(address);
    const [one, to] = await stream(whole); for (let i = 0; i < parts.byteLength; i += 1000) await put(to, parts.slice(i, i + 1000)); one.endOfStream(); await rests(); await at(whole, 0.7);
    const [other, into] = await stream(cut); await put(into, parts); into.timestampOffset = whole.duration; await put(into, parts); other.endOfStream(); await rests(); await at(cut, whole.duration + 0.5)`),
  canvases: page([
    ['whole', 10, 10, 98, 70], ['large', 120, 10, 300, 200], ['part', 430, 10, 100, 100], ['later', 540, 10, 196, 140],
    ['played', 540, 160, 98, 70], ['gone', 10, 90, 98, 70], ['bitmap', 10, 220, 196, 140], ['ground', 220, 220, 196, 140], ['turned', 430, 220, 196, 140],
  ], `const [whole, large, part, later, played, gone, bitmap, ground, turned] = all.map((v) => { const c = document.createElement('canvas'), r = v.getBoundingClientRect(); [c.width, c.height] = [r.width, r.height]; c.style.cssText = v.style.cssText + ';position:absolute'; v.replaceWith(c); return c.getContext('2d'); });
    const film = async (src, preload = 'auto') => { const v = document.createElement('video'); v.muted = true; v.preload = preload; v.src = src; await there(v); return v; };
    const early = document.createElement('video'); early.src = 'cabac.mp4'; whole.drawImage(early, 0, 0); const said = [whole.getImageData(0, 0, 98, 70).data.some((of) => of)];
    const a = await film('cabac.mp4'), b = await film('cavlc.mp4');
    // One that nobody saw, moved or had read ahead has a size and no picture.
    large.drawImage(await film('cabac.mp4', 'metadata'), 0, 0); said.push(large.getImageData(0, 0, 98, 70).data.some((of) => of));
    whole.drawImage(a, 0, 0); large.drawImage(b, 0, 0, 300, 200); part.drawImage(a, 20, 10, 50, 50, 10, 10, 80, 80);
    await rests(); await at(b, 0.75); later.drawImage(b, 0, 0, 196, 140); said.push(later.getImageData(5, 5, 1, 1).data[3]);
    gone.drawImage(b, 0, 0); b.src = 'cabac.mp4'; await there(b); await rests(); await at(b, 0.45);
    bitmap.drawImage(await createImageBitmap(b), 0, 0, 196, 140); ground.fillStyle = ground.createPattern(b, 'repeat'); ground.fillRect(0, 0, 196, 140);
    turned.globalAlpha = 0.5; turned.translate(98, 70); turned.rotate(0.5); turned.drawImage(b, -49, -35);
    const c = await film('cabac.mp4'), ends = on(c, 'ended'); await c.play(); const draws = () => { played.drawImage(c, 0, 0); if (!c.ended) requestAnimationFrame(draws); }; draws(); await ends; draws();
    const other = await film('http://b.test:' + location.port + '/cabac.mp4'), last = document.createElement('canvas').getContext('2d'); last.drawImage(other, 0, 0);
    try { last.getImageData(0, 0, 1, 1); said.push('read'); } catch (e) { said.push(e.name); }
    await new Promise((r) => setTimeout(r, 300)); says = 'there ' + JSON.stringify(said)`),
  webm: page([
    ['first', 10, 10, 98, 70, 'src=vp9.webm'], ['large', 120, 10, 300, 200, 'src=vp9.webm'], ['later', 430, 10, 196, 140, 'src=vp9.webm'], ['played', 10, 220, 196, 140, 'src=vp9.webm'],
    ['stream', 220, 220, 256, 144], ['small', 640, 10, 128, 72, 'src=both.webm'],
  ], `const [first, large, later, played, own] = all, parts = await bytes('both.webm'); await Promise.all([first, large, later, played].map(there)); await at(later, 2.15);
    const ends = on(played, 'ended'); await played.play(); await ends;
    const [m, to] = await stream(own, 'video/webm; codecs="vp9, opus"'); for (let i = 0; i < parts.byteLength; i += 1000) await put(to, parts.slice(i, i + 1000)); m.endOfStream(); await rests(); await at(own, 2.45)`),
  av1: page([
    ['first', 10, 10, 196, 140, 'src=av1.webm'], ['later', 220, 10, 300, 200, 'src=av1.webm'], ['played', 540, 10, 98, 70, 'src=av1.webm'],
    ['stream', 540, 100, 196, 140], ['ten', 10, 220, 97, 71, 'src=deep.mp4'], ['large', 120, 220, 291, 213, 'src=deep.mp4'],
  ], `const [first, later, played, own, ten, large] = all, parts = await bytes('av1.webm'); await Promise.all([first, later, played, ten, large].map(there)); await rests();
    await at(later, 1.35); await at(large, 0.75); const ends = on(played, 'ended'); await played.play(); await ends;
    const [m, to] = await stream(own, 'video/webm; codecs="av01.0.00M.08"'); for (let i = 0; i < parts.byteLength; i += 1000) await put(to, parts.slice(i, i + 1000)); m.endOfStream(); await rests(); await at(own, 2.05)`),
  broken: page([], `const of = document.createElement('video'), all = []; of.muted = true; document.body.append(of);
    const now = () => [of.readyState, of.networkState, of.paused, of.seeking, of.error?.code, of.error?.message];
    for (const kind of ['error', 'play', 'playing', 'pause', 'ended', 'seeking', 'seeked']) of.addEventListener(kind, () => all.push([kind, ...now()]));
    const breaks = on(of, 'error'), plays = () => of.play().then(() => all.push('it plays'), (why) => all.push(String(why)));
    of.src = 'broken.mp4'; await on(of, 'loadedmetadata'); await plays(); await breaks; await new Promise((r) => setTimeout(r, 200)); await plays();
    of.currentTime = 0.2; await new Promise((r) => setTimeout(r, 500)); says = JSON.stringify([all, now()], null, 1)`),
};
function answer(path, res) {
  const name = path.slice(1) || 'sizes';
  if (name in PAGES) { res.writeHead(200, { 'content-type': 'text/html' }); return res.end(PAGES[name].html.replace('PAGES', JSON.stringify(Object.keys(PAGES)))); }
  if (!(name in FILES)) { res.writeHead(404); return res.end(); }
  const file = readFileSync(new URL(FILES[name], ROOT)), range = /bytes=(\d+)-(\d*)/.exec(res.req.headers.range ?? '');
  // From the picture at 0.4 seconds on: see `film_process.rs`.
  if (name === 'broken.mp4') file.fill(0xff, 3458, 6280);
  const head = { 'content-type': name.endsWith('webm') ? 'video/webm' : 'video/mp4', 'accept-ranges': 'bytes' };
  if (!range) { res.writeHead(200, { ...head, 'content-length': file.length }); return res.end(file); }
  const from = Number(range[1]), to = Math.min(Number(range[2] || file.length), file.length - 1);
  res.writeHead(206, { ...head, 'content-range': `bytes ${from}-${to}/${file.length}`, 'content-length': to + 1 - from });
  return res.end(file.subarray(from, to + 1));
}
const nap = (ms) => new Promise((r) => setTimeout(r, ms));

/* What Chrome says and shows of each of these pages. */
async function inChrome(names) {
  let told = [];
  const server = createServer((req, res) => {
    const { pathname, search } = new URL(req.url, 'http://a.test');
    if (pathname !== '/told') return answer(pathname, res);
    told.push(decodeURIComponent(search.slice(1)));
    return res.writeHead(204).end();
  });
  await new Promise((r) => server.listen(0, '127.0.0.1', r));
  const { send, stop } = await chromeWindow(args.chrome, SIZE), all = [];
  for (const name of names) {
    told = [];
    await send('Page.navigate', { url: `http://a.test:${server.address().port}/${name}` });
    for (const end = Date.now() + 20000; !told.length && Date.now() < end;) await nap(50);
    if (!told.length || !told[0].startsWith(name === 'broken' ? '[' : 'there')) throw new Error(`Chrome's page ${name} says ${told}`);
    await nap(500);
    all.push([told[0], pixels(Buffer.from((await send('Page.captureScreenshot', { format: 'png' })).data, 'base64'))]);
  }
  await stop();
  server.closeAllConnections();
  server.close();
  return all;
}

/* How far a video is from Chrome's, and whether that is near enough. */
function differs(own, want, [, left, top, width, height]) {
  let sum = 0, most = 0;
  for (let y = top; y < top + height; y++) {
    for (let x = left; x < left + width; x++) {
      const at = (y * SIZE[0] + x) * 3, by = Math.max(...[0, 1, 2].map((k) => Math.abs(own[at + k] - want[at + k])));
      sum += by;
      most = Math.max(most, by);
    }
  }
  const mean = sum / width / height;
  return [mean <= 5, `they differ by ${mean.toFixed(1)}, and by at most ${most}`];
}
const names = Object.keys(PAGES), chrome = new Map((await inChrome(names)).map((of, i) => [names[i], of])), moved = [];
const s = await scripted(args.host, answer, ['--host-resolver-rules', 'MAP * 127.0.0.1'], { name: 'a.test', size: [SIZE[0], SIZE[1] + TOP] });
for (const [name, { videos }] of Object.entries(PAGES)) {
  // A press has a page go to the next one.
  const goes = name === names[0] ? [] : [`move 790 ${TOP + 510}`, 'press', 'release'];
  const [words, want] = chrome.get(name);
  await s.step(`${name}: the page is there`, goes, [words]);
  let own, all, first;
  for (const end = Date.now() + 5000; ;) {
    own = Buffer.from(await s.area(['drawn'], [0, TOP, SIZE[0], SIZE[1] + TOP]), 'hex');
    first ??= own;
    all = videos.map((of) => differs(own, want, of));
    if (all.every(([is]) => is) || Date.now() > end) break;
  }
  videos.forEach(([video], i) => s.holds(`${name}: ${video}`, ...all[i]));
  videos.forEach((of, i) => { if (!all[i][0]) moved.push([name, of, first, own, want]); });
  if (args.pictures && !all.every(([is]) => is)) for (const [who, of] of [['chrome', want], ['host', own]]) writeFileSync(join(args.pictures, `${name}-${who}.ppm`), Buffer.concat([Buffer.from(`P6\n${SIZE.join(' ')}\n255\n`), of]));
}
/* Whose picture it is that moved, of each video that is not as Chrome's: that of the side whose own pictures are not one. */
for (const [name, video, first, own, want] of moved) {
  const visits = (await inChrome([name, name, name])).map(([, picture]) => picture), like = (to) => visits.filter((of) => differs(of, to, video)[0]).length;
  console.log(`  ${name}: ${video[0]}: of 3 more visits in Chrome ${like(want)} show what its first one did and ${like(own)} what the host shows, whose first picture ${differs(first, own, video)[0] ? 'is' : 'was not'} its last`);
}
await s.ends();
