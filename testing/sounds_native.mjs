// What a page lets be heard: a sound server of the check's own (testing/sound_server.mjs) keeps what the browser plays, for Linux alone, and each case of the page is held against the
// tones that its files are made of: how loud they are, how high, and when. With `--chrome` the same page runs in real Chrome first and is held against the same.
//
//   node testing/sounds_native.mjs --host <apiclient-host> [--chrome <binary>]
"use strict";
import { readFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { chromeWindow } from './chrome_window.mjs';
import { hostArguments } from './host_session.mjs';
import { scripted } from './scripted_windows.mjs';
import { RATE, soundServer, tone } from './sound_server.mjs';
import { TOP } from './window_places.mjs';

const args = hostArguments('sounds_native.mjs', ['host'], ' [--chrome <binary>]');
const PACE = 44100, ROOT = new URL('..', import.meta.url);
/* A sound of two channels of 16 bits, by what it is at each time. */
function wave(seconds, of) {
  const count = seconds * PACE, all = Buffer.alloc(44 + count * 4);
  all.write('RIFF'); all.writeUInt32LE(all.length - 8, 4); all.write('WAVEfmt ', 8); all.writeUInt32LE(16, 16); all.writeUInt16LE(1, 20); all.writeUInt16LE(2, 22);
  all.writeUInt32LE(PACE, 24); all.writeUInt32LE(PACE * 4, 28); all.writeUInt16LE(4, 32); all.writeUInt16LE(16, 34); all.write('data', 36); all.writeUInt32LE(count * 4, 40);
  for (let i = 0; i < count; i++) of(i / PACE).forEach((value, channel) => all.writeInt16LE(Math.round(value * 32767), 44 + i * 4 + channel * 2));
  return all;
}
const sine = (pitch, loud) => (time) => loud * Math.sin(2 * Math.PI * pitch * time);
const FILES = {
  'tone.wav': ['audio/wav', wave(4, (time) => [sine(440, 0.5)(time), sine(880, 0.25)(time)])],
  'other.wav': ['audio/wav', wave(4, (time) => [sine(1500, 0.2)(time), sine(1500, 0.2)(time)])],
  // A tone of 20 milliseconds a second behind its beginning.
  'click.wav': ['audio/wav', wave(2, (time) => (time >= 1 && time < 1.02 ? [0.8, 0.8] : [0, 0]))],
  'lc.mp4': ['audio/mp4', readFileSync(new URL('sound/tests/sounds/lc.mp4', ROOT))],
  'layer3.mp3': ['audio/mpeg', readFileSync(new URL('sound/tests/sounds/layer3.mp3', ROOT))],
  ...Object.fromEntries(['opus.webm', 'voice.webm', 'opus.ogg', 'vorbis.webm', 'vorbis.ogg', 'flac.flac', 'flac.ogg'].map((name) => [name, [`audio/${name.split('.')[1]}`, readFileSync(new URL(`sound/tests/sounds/${name}`, ROOT))]])),
};
/* Each case has what the page does, and what of each channel is to be heard: a tone and how loud that is. */
const LEFT = [440, 0.5], RIGHT = [880, 0.25], NOTHING = [440, 0];
const CASES = {
  'a tone': ['const a = await plays("tone.wav")', LEFT, RIGHT],
  'one half as loud': ['const a = await plays("tone.wav", { volume: 0.5 })', [440, 0.25], [880, 0.125]],
  'one that is muted': ['const a = await plays("tone.wav", { muted: true })', NOTHING, NOTHING],
  'one that is muted no more': ['const a = await plays("tone.wav", { muted: true }); await nap(200); a.muted = false', LEFT, RIGHT],
  'one that is stopped': ['const a = await plays("tone.wav"); a.pause()', NOTHING, NOTHING],
  'one that goes on': ['const a = await plays("tone.wav"); a.pause(); await nap(200); await a.play()', LEFT, RIGHT],
  'one from another place': ['const a = await plays("tone.wav"); a.currentTime = 2', LEFT, RIGHT],
  'one at another speed': ['const a = await plays("tone.wav", { playbackRate: 1.5 })', LEFT, RIGHT],
  'one at another speed, and higher': ['const a = await plays("tone.wav", { playbackRate: 1.5, preservesPitch: false })', [660, 0.5], [1320, 0.25]],
  'a Blob': ['const a = await plays(URL.createObjectURL(await (await fetch("tone.wav")).blob()))', LEFT, RIGHT],
  'a source of an element': ['const a = document.createElement("audio"); all.push(a); a.innerHTML = "<source src=tone.wav>"; await a.play()', LEFT, RIGHT],
  'two at once': ['const a = await plays("tone.wav"), b = await plays("other.wav")', LEFT, RIGHT, [1500, 0.2]],
};
/* Sounds in other formats that are heard from their beginning to their end: how loud each channel is over a second, by ffmpeg. */
const CODED = { 'lc.mp4': [0.2335, 0.1783], 'layer3.mp3': [0.2115, 0.1569], 'opus.webm': [0.0557, 0.0557], 'voice.webm': [0.0518, 0.0518], 'opus.ogg': [0.0543, 0.0543], 'vorbis.webm': [0.0559, 0.0559], 'vorbis.ogg': [0.0556, 0.0556], 'flac.flac': [0.0986, 0.1], 'flac.ogg': [0.0986, 0.1] };
const PAGE = `<!doctype html><title>sounds</title><body><script>
const tells = (what) => fetch('/told?' + encodeURIComponent(what), { mode: 'no-cors' }), nap = (ms) => new Promise((r) => setTimeout(r, ms));
onerror = (what) => tells(what); onunhandledrejection = (e) => tells(e.reason);
const plays = async (src, has) => { const a = Object.assign(new Audio(src), has); all.push(a); await a.play(); return a; };
let all = [];
const cases = { ${Object.entries(CASES).map(([name, [script]]) => `${JSON.stringify(name)}: async () => { ${script}; }`).join(',\n')} };
onmousedown = async () => {
  onmousedown = null;
  for (const [name, does] of Object.entries(cases)) { await does(); await nap(400); const from = Date.now(); await nap(700); tells(JSON.stringify([name, from, Date.now()])); all.forEach((a) => a.pause()); all = []; await nap(150); }
  const click = await plays('click.wav'), begins = [];
  for (let i = 0; i < 20; i++) { await nap(20); begins.push(Date.now() - click.currentTime * 1000); }
  await new Promise((r) => { click.onended = r; }); tells(JSON.stringify(['the click', begins.sort((a, b) => a - b)[10]]));
  for (const name of ${JSON.stringify(Object.keys(CODED))}) { const from = Date.now(), a = await plays(name); await new Promise((r) => { a.onended = r; }); await nap(200); tells(JSON.stringify([name, from, Date.now()])); }
  onmousedown = () => { const a = new Audio('tone.wav'); a.loop = true; for (const kind of ['volumechange', 'pause']) a.addEventListener(kind, () => tells(kind)); a.play().then(() => tells('long')); };
  tells('all'); };
tells('there');</script>`;
function answer(path, res) {
  if (path === '/') { res.writeHead(200, { 'content-type': 'text/html' }); return res.end(PAGE); }
  if (!(path.slice(1) in FILES)) { res.writeHead(404); return res.end(); }
  const [type, file] = FILES[path.slice(1)], range = /bytes=(\d+)-(\d*)/.exec(res.req.headers.range ?? '');
  const head = { 'content-type': type, 'accept-ranges': 'bytes' };
  if (!range) { res.writeHead(200, { ...head, 'content-length': file.length }); return res.end(file); }
  const from = Number(range[1]), to = Math.min(Number(range[2] || file.length), file.length - 1);
  res.writeHead(206, { ...head, 'content-range': `bytes ${from}-${to}/${file.length}`, 'content-length': to + 1 - from });
  return res.end(file.subarray(from, to + 1));
}

/* A tone as most of these parts have it: a machine that has much else to do leaves a gap in one. */
function most(all, pitch) {
  const PARTS = 5, size = Math.floor(all.length / PARTS), parts = Array.from({ length: PARTS }, (_, i) => tone(all.subarray(i * size, (i + 1) * size), pitch));
  return [0, 1].map((k) => parts.map((of) => of[k]).sort((a, b) => a - b)[PARTS >> 1]);
}
/* What each thing that the page told says of what was heard: whether that is so, and how it was. */
function judged(sounds, words) {
  const rows = [], shown = (of) => of.map((one) => one.toFixed(3)).join(' and ');
  for (const [name, from, to] of words.filter((of) => of.startsWith('[')).map((of) => JSON.parse(of))) {
    if (name in CASES) {
      const [, left, right, both] = CASES[name];
      sounds.heard(from, to).forEach((all, i) => {
        const [pitch, loud] = [left, right][i], [own, rest] = most(all, pitch), other = both ? most(all, both[0])[0] : 0;
        // Beside its tone there is the other one, and of one that was stretched some more.
        const is = Math.abs(own - loud) < 0.03 * loud + 0.002 && Math.abs(other - (both?.[1] ?? 0)) < 0.01 && rest < (both?.[1] ?? 0) + 0.05 * loud + 0.002;
        rows.push([`${name}, ${['left', 'right'][i]}`, is, `${pitch} Hz of ${shown([own])}, which is to be ${loud}, and ${shown([rest])} of others`]);
      });
    } else if (name in CODED) {
      const own = sounds.heard(from, to).map((all) => Math.sqrt(all.reduce((sum, of) => sum + of * of, 0) / RATE));
      rows.push([name, own.every((of, i) => Math.abs(of - CODED[name][i]) < 0.02 * CODED[name][i]), `${shown(own)}, which are to be ${shown(CODED[name])}`]);
    } else {
      const at = sounds.heard(from, from + 2000)[0].findIndex((of) => of > 0.4) / RATE * 1000 - 1000;
      rows.push(['the time of a click', Math.abs(at) < 40, `${at.toFixed(1)} ms behind its own`]);
    }
  }
  return rows;
}
const sounds = await soundServer();
Object.assign(process.env, sounds.env);
if (args.chrome) {
  const told = [];
  const server = createServer((req, res) => {
    const { pathname, search } = new URL(req.url, 'http://a.test');
    if (pathname !== '/told') return answer(pathname, res);
    told.push(decodeURIComponent(search.slice(1)));
    return res.writeHead(204).end();
  });
  await new Promise((r) => server.listen(0, '127.0.0.1', r));
  const { send, stop } = await chromeWindow(args.chrome, [800, 520]);
  await send('Page.navigate', { url: `http://a.test:${server.address().port}/` });
  const until = async (what) => { for (const end = Date.now() + 60000; !told.includes(what) && Date.now() < end;) await new Promise((r) => setTimeout(r, 50)); };
  await until('there');
  // A press finds the page once it has a picture.
  await send('Page.captureScreenshot');
  for (const type of ['mousePressed', 'mouseReleased']) await send('Input.dispatchMouseEvent', { type, x: 90, y: 90, button: 'left', clickCount: 1 });
  await until('all');
  console.log(`Chrome, whose page says ${told.at(-1)}:`);
  for (const [what, is, said] of judged(sounds, told)) console.log(`  ${is ? 'so' : 'other'} ${what} (${said})`);
  await stop();
  server.closeAllConnections();
  server.close();
}
const s = await scripted(args.host, answer, ['--host-resolver-rules', 'MAP * 127.0.0.1'], { name: 'a.test', size: [800, 520 + TOP] });
await s.step('the page is there', [], ['there']);
await s.step('its sounds begin', [`move 90 ${TOP + 90}`, 'press', 'release'], []);
for (const end = Date.now() + 90000; !s.told().includes('all') && Date.now() < end;) await new Promise((r) => setTimeout(r, 100));
const rows = judged(sounds, s.told());
s.holds('each sound was heard', rows.length === 2 * Object.keys(CASES).length + 1 + Object.keys(CODED).length, `${rows.length} were, and the page said ${s.told().at(-1)}`);
for (const row of rows) s.holds(...row);
// The tab's own sign, at the left of its cross: it is there while something is heard of the page, and a press on it has the tab be silent, of which the page hears nothing.
const SIGN = [204, 20], nap = (ms) => new Promise((r) => setTimeout(r, ms));
const lines = async () => (await s.area([], [SIGN[0] - 8, SIGN[1] - 8, SIGN[0] + 8, SIGN[1] + 8]));
const press = [`move ${SIGN[0]} ${SIGN[1]}`, 'press', 'release'];
await nap(2500);
const empty = await lines();
await s.step('a long tone begins', [`move 90 ${TOP + 90}`, 'press', 'release'], ['long']);
await nap(500);
const loud = await lines();
s.holds('a tab that is heard has a sign', loud !== empty);
const how = async (what, wanted) => {
  await nap(300);
  const [own] = most(sounds.heard(Date.now() - 200, Date.now())[0], 440);
  s.holds(what, Math.abs(own - wanted) < 0.02, `${own.toFixed(3)}, which is to be ${wanted}`);
};
await how('it is heard', 0.5);
await s.step('a press on the sign', press, [], ['volumechange', 'pause']);
await how('it is heard no more', 0);
const silent = await lines();
s.holds('its sign is another', silent !== loud && silent !== empty);
await s.step('a press on that', press, [], ['volumechange', 'pause']);
await how('it is heard again', 0.5);
await s.ends();
sounds.ends();
