// The browser's own lines with texts that its faces lack, which a renderer draws: in the address, the find bar, a question and on a tab they look as the
// same text in a page does, a press goes to the letter that is there, and nothing that a page or the person writes reaches beyond its line.
//
//   node testing/window_lines_native.mjs --host <apiclient-host> [--times 1] [--pictures <dir>]
"use strict";
import { spawn } from 'node:child_process';
import { copyFileSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { hostArguments, killsLate, report } from './host_session.mjs';
import { ADDRESS, TOP, MIDDLE, click, command } from './window_places.mjs';

const args = hostArguments('window_lines_native.mjs', ['host'], ' [--times 1] [--pictures <dir>]');
const nap = (ms) => new Promise((r) => setTimeout(r, ms));

const SIZE = [900, 480], PLAIN = 'plain';
// Of several scripts and directions, with a sign that has colours and marks that belong to the letter before them.
const MIXED = '漢字 שלום a\u0301e 🙂 مرحبا z';
// It would turn the letters behind it around, and has more marks than a line is high.
const WILD = `\u202Ex\u202E漢${'\u0301\u0323'.repeat(60)}`, LONG = '漢'.repeat(3000);

const LINE = (id, style) => `<pre id="${id}" style="position:absolute;margin:0;font-family:'Liberation Sans',Arial,Helvetica,sans-serif;white-space:pre;color:#202124;${style}"></pre>`;
const PAGE = `<!doctype html><meta charset="utf-8"><title>${PLAIN}</title><body style="margin:0;background:#fff">${LINE('line', 'left:128px;top:200px;font-size:14px;line-height:30px')}
<script>
const said = (of) => fetch('/says', { method: 'POST', body: JSON.stringify(of) });
addEventListener('keydown', async (e) => {
  if (!/^F\\d$/.test(e.key)) return;
  const text = await (await fetch('/text')).text();
  if (e.key === 'F2') {
    line.textContent = text;
    // How far the first sign and the second go, by whatever font has them here.
    const range = document.createRange(), ends = (count) => { range.setStart(line.firstChild, 0); range.setEnd(line.firstChild, count); return range.getBoundingClientRect().width; };
    return said([e.key, ends(1), ends(2)]);
  }
  if (e.key === 'F4') document.title = text;
  if (e.key === 'F8') said(['answered', prompt(text, text)]);
  said([e.key]);
});
said(['ready']);
</script>`;
let said = [], asked = [], text = '';
const server = createServer((request, response) => {
  if (request.method === 'POST') {
    const parts = [];
    return void request.on('data', (part) => parts.push(part)).on('end', () => { said.push(JSON.parse(Buffer.concat(parts))); response.end(); });
  }
  asked.push(decodeURIComponent(request.url));
  response.writeHead(200, { 'content-type': 'text/html; charset=utf-8', 'cache-control': 'no-store' });
  response.end(request.url === '/text' ? text : PAGE);
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const origin = `localhost:${server.address().port}`;

const dir = mkdtempSync(join(tmpdir(), 'window-lines-'));
const env = Object.fromEntries(Object.entries(process.env).filter(([k]) => !/^https?_proxy$/i.test(k)));
const host = spawn(args.host, ['--user-data-dir', join(dir, 'profile'), '--host-resolver-rules', 'MAP * 127.0.0.1', '--disable-solver', '--scripted-window', '-', `--window-size=${SIZE}`, '--seed', `http://${origin}/`], { stdio: ['pipe', 'ignore', 'pipe'], env });
let log = '', changed = [], words = 0;
host.stderr.on('data', (d) => { log += d; if (String(d).includes('@CHANGED')) changed.push(performance.now()); });
host.stdin.on('error', () => { /* it ended, which `close` reads */ });
const ended = new Promise((r) => host.on('close', (code, signal) => r(signal ?? String(code))));
const put = (...acts) => host.stdin.write(`${acts.join('\n')}\n`);
const until = async (is, ms = 20000) => { for (const end = Date.now() + ms; !is() && Date.now() < end;) await nap(10); return is(); };
const does = async (...acts) => { const word = `w${words++}`; put(...acts, `says ${word}`); if (!await until(() => log.includes(`@SAYS ${word}\n`), 60000)) throw new Error(`the host does not go on: ${log.trim().split('\n').slice(-8).join('\n')}`); };
const key = (name) => `key ${name} ${name} 0`;
const enters = (of) => `key ${of.replaceAll(' ', '\\s')} Unidentified 0 ${of.replaceAll(' ', '\\s')}`;

/* The window once it is still, as rows of three bytes to a pixel. */
let pictures = 0;
async function looks(name, isAsked = false) {
  let last = null;
  for (let same = 0; same < 3;) {
    const file = join(dir, `${pictures++}.ppm`);
    // A page that asks something draws nothing until it has the answer.
    await does('wait 100', ...isAsked ? [] : ['drawn'], `picture ${file}`);
    const bytes = readFileSync(file).subarray(-3 * SIZE[0] * SIZE[1]);
    same = last?.equals(bytes) ? same + 1 : 0;
    last = bytes;
    if (args.pictures) copyFileSync(file, join(args.pictures, `${name}.ppm`));
    rmSync(file);
  }
  return last;
}
const pixel = (of, x, y) => of.subarray(3 * (y * SIZE[0] + x), 3 * (y * SIZE[0] + x) + 3);
/* How many pixels are others, by whether a place counts. The second picture is moved by so much against the first: where a font has pictures of its
   signs, each pixel of one is weighed of four by sixteenths, as Skia does it, and which sixteenth it is goes by where on the screen the sign stands. So
   it may be another by two of these there. */
function others(a, b, counts, [right, down] = [0, 0]) {
  let count = 0, first = null, most = 0;
  const few = right || down ? 32 : 0;
  for (let y = 0; y < SIZE[1]; y++) for (let x = 0; x < SIZE[0]; x++) {
    if (!counts(x, y)) continue;
    const [one, other] = [pixel(a, x, y), pixel(b, x + right, y + down)];
    const by = Math.max(...[0, 1, 2].map((k) => Math.abs(one[k] - other[k])));
    most = Math.max(most, by);
    if (by <= few) continue;
    count++; first ??= [x, y];
  }
  return count ? `${count} from ${first}, by at most ${most}` : 'none';
}
const within = ([left, top, right, bottom]) => (x, y) => x >= left && x < right && y >= top && y < bottom;
/* Where something in a part of the picture has a colour that is not the ground's, from the left. */
function ends(of, [left, top, right, bottom], is) {
  const has = (x) => { for (let y = top; y < bottom; y++) if (is(pixel(of, x, y))) return true; return false; };
  const all = Array.from({ length: right - left }, (_, i) => left + i).filter(has);
  return [all[0], all.at(-1)];
}
const isCaret = ([r, g, b]) => r === 0x1a && g === 0x73 && b === 0xe8;
const isInk = ([r, g, b]) => r < 200 || g < 200 || b < 200, isSelected = ([r, g, b]) => r === 0xb9 && g === 0xd6 && b === 0xfb;

const rows = [], row = (what, is, detail) => rows.push([what, is, detail]);
if (!await until(() => said.length, 60000)) row('the page is there', false, log.slice(-300));
await nap(500);
/* The page has the keys. */
const inPage = click(300, 400);
const FIELD = [118, MIDDLE - 11, 650, MIDDLE + 11];

// As the page has it.
text = MIXED;
await does(...inPage, key('F2'));
await until(() => said.some(([of]) => of === 'F2'));
const page = await looks('page');
const width = ends(page, [128, 200 + TOP, 700, 230 + TOP], isInk)[1] - 128;
row('the page has the text', width > 60, `${width} pixels`);
const down = 200 + TOP - (MIDDLE - 15), [, one, both] = said.find(([of]) => of === 'F2');
const isNear = (x, is) => Math.abs(x - 128 - is) <= 2;

if (args.times) {
  // From the act to the picture of the window: the first letter that a renderer is started for, and those behind it.
  await does(...ADDRESS, 'look 120 44 500 28');
  await nap(1000);
  const takes = async (letter) => { changed = []; const at = performance.now(); put(enters(letter)); await until(() => changed.length); await nap(200); return changed.map((of) => of - at); };
  const first = await takes('漢'), next = [];
  for (let i = 0; i < 30; i++) next.push((await takes('字'))[0]);
  const plain = [];
  await does(key('Escape'), key('Escape'), ...inPage, ...ADDRESS);
  await takes('a');
  for (let i = 0; i < 30; i++) plain.push((await takes('b'))[0]);
  const middle = (all) => { all.sort((a, b) => a - b); return `median ${all[15].toFixed(1)}, 90% ${all[27].toFixed(1)}, most ${all[29].toFixed(1)}`; };
  console.log(`  ms from a key to the window: the first letter ${first.map((of) => of.toFixed(1)).join(', ')}; the next ${middle(next)}; a letter of the browser's own faces ${middle(plain)}`);
  await does(key('Escape'), key('Escape'), ...inPage, 'look 0 0 0 0');
}

// The address, whose place for the text begins at 128 and 43: but for the caret behind the text.
await does(...ADDRESS, enters(MIXED));
const address = await looks('address');
// The caret stands behind the last letter, or on its last columns where that reaches over its own width.
const [caretFrom = Infinity] = ends(address, [128, ...FIELD.slice(1)], isCaret), isText = within([128, MIDDLE - 11, Math.min(128 + width, caretFrom), MIDDLE + 11]);
row('the address looks as the page does', caretFrom > 128 + width - 3 && others(address, page, isText, [0, down]) === 'none', `${others(address, page, isText, [0, down])}; the text is ${width} wide, and the caret at ${caretFrom - 128}`);
// A press right behind the first sign.
await does(...click(Math.round(128 + one + 1), MIDDLE));
const [caret] = ends(await looks('press'), [128, MIDDLE - 11, 128 + both + 10, MIDDLE + 11], isCaret);
row('a press goes between the signs that are there', isNear(caret, one), `the caret at ${caret}, and the sign ends at ${128 + one}`);
await does(key('Home'), 'down Shift ShiftLeft 16', key('ArrowRight'), key('ArrowRight'), 'up Shift ShiftLeft 16');
const two = ends(await looks('selected'), FIELD, isSelected);
row('what is selected is what is marked', two[0] === 128 && isNear(two[1] + 1, both), `from ${two[0]} to ${two[1]}, and both end at ${128 + both}`);
asked = [];
await does(...ADDRESS, ...command('key a KeyA 65'), enters(`${origin}/漢/שלום`), key('Enter'));
await until(() => asked.length);
row('Enter goes where the person wrote', asked[0] === '/漢/שלום', asked.join());
await until(() => said.filter(([of]) => of === 'ready').length > 1);
await nap(500);

// Nothing reaches out of its line. The rows below the address are for each text others.
await does(...ADDRESS, ...command('key a KeyA 65'), enters('x'));
const still = await looks('still'), isAround = (x, y) => (y < MIDDLE - 16 || y >= MIDDLE + 17 || x < 112 || x > 801) && y < TOP;
for (const [what, own] of [['marks and turns', WILD], ['a long text', LONG]]) {
  await does(...command('key a KeyA 65'), enters(own));
  const now = await looks(what.replaceAll(' ', '-'));
  row(`${what} in the address stay there`, others(now, still, isAround) === 'none' && others(now, still, within(FIELD)) !== 'none', others(now, still, isAround));
}
await does(key('Escape'), key('Escape'), ...inPage);
const bare = await looks('bare');
for (const [what, own] of [['a mixed title', MIXED], ['marks and turns', WILD], ['a long title', LONG]]) {
  text = own;
  said = [];
  await does(...inPage, key('F4'));
  await until(() => said.length);
  const now = await looks(`title-${what.replaceAll(' ', '-')}`), title = [38, 6, 242, 40];
  const around = (x, y) => y < TOP && !within(title)(x, y);
  row(`${what} on a tab stays there`, others(now, bare, around) === 'none' && others(now, bare, within(title)) !== 'none', others(now, bare, around));
}

// The words to find, whose line is higher, and a question of the page with its field.
await does(...inPage, ...command('key f KeyF 70'), enters(MIXED));
const find = await looks('find');
const has = (of, [left, top, right, bottom], own) => { const all = ends(of, [left, top, right, bottom], isInk); return all[1] - all[0] >= own; };
row('the words to find are drawn', has(find, [SIZE[0] - 450, TOP + 5, SIZE[0] - 200, TOP + 30], width - 12), `${ends(find, [SIZE[0] - 450, TOP + 5, SIZE[0] - 200, TOP + 30], isInk)}`);
text = MIXED;
said = [];
await does(key('Escape'), ...inPage, key('F8'), 'wait 700');
const question = await looks('question', true);
const place = [245, TOP + 25, 655, TOP + 45];
row('a question of the page is drawn', has(question, place, width - 4), `${ends(question, place, isInk)}`);
await does(key('End'), enters('字'), key('Enter'));
await until(() => said.some(([of]) => of === 'answered'));
row('and is answered as the person wrote', said.find(([of]) => of === 'answered')?.[1] === `${MIXED}字`, JSON.stringify(said));

const gone = log.split('\n').filter((line) => line.includes('@OWNGONE'));
row('no renderer of a line ended before its time', !gone.length, gone.join(' ').slice(0, 300));
put('close');
const kill = killsLate(host, 20000);
const code = await ended;
clearTimeout(kill);
server.closeAllConnections();
server.close();
rmSync(dir, { recursive: true, force: true });
report(rows, { code, text: log });
