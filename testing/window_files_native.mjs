// The window in which a person chooses files for a page, in a window with no screen: apiclient-host --scripted-window presses the buttons of
// controls for files, writes a path, goes among the rows by keys and by the pointer, marks several, shows those that the page did not ask for, and
// leaves. What the page hears and has of each file is compared with what Chrome 159 gives a page for the same choice: by the DevTools protocol, as
// renderer/page/tests/cases/files-chosen.html has it. `--pictures <dir>` keeps what the window showed, as PPM files.
//
//   node testing/window_files_native.mjs --host <apiclient-host> [--pictures <dir>] [--log <file>]
"use strict";
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, rmSync, utimesSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { basename, join } from 'node:path';
import { hostArguments, hostSession, report } from './host_session.mjs';
import { TOP, click, type } from './window_places.mjs';

const args = hostArguments('window_files_native.mjs', ['host'], ' [--pictures <dir>] [--log <file>]');
const PAGE = `<!doctype html><style>input { position: absolute; left: 0 }</style><body style="margin:0;background:#cec">
<input id=one type=file style="top:0"><input id=all type=file multiple accept=".txt,image/*" style="top:50px"><input id=far type=file style="top:100px">
<script>const said = [], say = (...of) => said.push(of.join());
for (const kind of ['input', 'change', 'cancel']) addEventListener(kind, async (e) => { const { id, files, value } = e.target;
  say(kind, id, value, e.target.matches(':open'), ...[...files].map((f) => [f.name, f.type, f.size, f.lastModified].join(':')));
  if (kind === 'change') { const all = await Promise.all([...files].map((f) => f.arrayBuffer())); say('read', id, ...all.map((of) => new Uint8Array(of).reduce((a, b) => (a * 31 + b) % 65521, 7))); }
  if (kind !== 'input') fetch('/said', { method: 'POST', body: JSON.stringify(said) }); });
setTimeout(() => { far.click(); say('asked by a script'); }, 300);</script>`;
// The controls are in a frame, whose document the renderer of the page around it has too.
const AROUND = '<!doctype html><title>files</title><body style="margin:0"><iframe src="/in" style="border:0;width:600px;height:400px"></iframe>';
let said = [];
const server = createServer((req, res) => {
  const body = [];
  req.on('data', (of) => body.push(of)).on('end', () => {
    if (req.url === '/said') { said = JSON.parse(Buffer.concat(body)); return res.end(); }
    const page = { '/': AROUND, '/in': PAGE }[req.url];
    return res.writeHead(page ? 200 : 404, { 'content-type': 'text/html' }).end(page);
  });
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));

const dir = mkdtempSync(join(tmpdir(), 'files-')), own = join(dir, 'chosen'), lines = ['wait 500', 'key F12 F12 123', 'wait 3000'], pictures = [];
mkdirSync(join(own, 'inside'), { recursive: true });
const large = Buffer.from(Uint8Array.from({ length: 300000 }, (_, i) => i * 7 % 251));
const FILES = { 'a.txt': 'one', 'b.PNG': 'two', 'c.md': 'three', 'large.txt': large, '\u00e9t\u00e9.txt': 'four', [join('inside', 'deep.html')]: 'five' };
for (const [name, bytes] of Object.entries(FILES)) { writeFileSync(join(own, name), bytes); utimesSync(join(own, name), 1e9, 1e9); }
const picture = (name) => { pictures.push(join(dir, `${pictures.length}-${name.replaceAll(' ', '-')}.ppm`)); lines.push(`picture ${pictures.at(-1)}`); };
const key = (name, number) => [`key ${name} ${name} ${number}`, 'wait 50'];
const DOWN = key('ArrowDown', 40), ENTER = 'key Enter Enter 13 \\r', SPACE = 'key \\s Space 32 \\s', ESCAPE = 'key Escape Escape 27';
const opens = (at) => lines.push(...click(40, TOP + at * 50 + 11), 'wait 1200');

// By a path, which leads to a directory first.
opens(0);
picture('opened');
lines.push(...type(own), ENTER, 'wait 800');
picture('a directory');
lines.push(...type('c.'), 'wait 300');
picture('by a name');
lines.push(ENTER, 'wait 1000');
// Several: the row that leads up, `inside`, a.txt, b.PNG, and so on; c.md is not one that the control asks for.
opens(1);
lines.push(...DOWN, ...DOWN, SPACE, ...DOWN, SPACE, ...DOWN, SPACE, 'wait 300');
picture('marked');
lines.push(ENTER, 'wait 1500');
// Left, and then a file in a directory in that.
opens(0);
lines.push(ESCAPE, 'wait 500');
opens(0);
lines.push(...DOWN, ENTER, 'wait 800', ...DOWN, ENTER, 'wait 1000', 'close', 'wait 20000');
const script = join(dir, 'script');
writeFileSync(script, lines.flat().join('\n') + '\n');
const last = await hostSession(args, `http://127.0.0.1:${server.address().port}/`, { solves: true, done: () => false, ms: 90000, extra: ['--scripted-window', script] });
server.closeAllConnections();
server.close();

const sum = (of) => [...Buffer.from(of)].reduce((a, b) => (a * 31 + b) % 65521, 7);
const at = (name, kind, of) => [name, kind, Buffer.from(of).length, 1e12].join(':');
const chosen = (id, value, files, read) => [...['input', 'change'].map((kind) => [kind, id, `C:\\fakepath\\${value}`, false, ...files].join()), ['read', id, ...read.map(sum)].join()];
const wanted = ['asked by a script', ...chosen('one', 'c.md', [at('c.md', 'text/markdown', 'three')], ['three']),
  ...chosen('all', 'a.txt', [at('a.txt', 'text/plain', 'one'), at('b.PNG', 'image/png', 'two'), at('large.txt', 'text/plain', large)], ['one', 'two', large]),
  ['cancel', 'one', 'C:\\fakepath\\c.md', false, at('c.md', 'text/markdown', 'three')].join(), ...chosen('one', 'deep.html', [at('deep.html', 'text/html', 'five')], ['five'])];
const rows = wanted.map((of, i) => [`what the page heard, ${i + 1}: ${of.slice(0, 60)}`, said[i] === of, `it was ${said[i]}`]);
rows.push(['and no more', said.length === wanted.length, said.slice(wanted.length).join(' ')]);
if (args.log) writeFileSync(args.log, last.text);
if (args.pictures) for (const of of pictures.filter(existsSync)) copyFileSync(of, join(args.pictures, basename(of)));
rmSync(dir, { recursive: true, force: true });
report(rows, last);
