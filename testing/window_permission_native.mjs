// The question whether a site may read the clipboard, in a window with no screen: what answers it and what does not, whose the answer is, and that it is
// there after the browser's next start; and the box of the site, where the person takes it back and removes what the site keeps. What the pages say to the server is what their scripts got; Chrome 159 was asked the same by hand.
// `--pictures <dir>` keeps what the window showed, as PPM files.
//
//   node testing/window_permission_native.mjs --host <apiclient-host> [--pictures <dir>]
"use strict";
import { spawn } from 'node:child_process';
import { copyFileSync, mkdtempSync, rmSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { hostArguments } from './host_session.mjs';
import { TOP, MIDDLE, click, command, go } from './window_places.mjs';

const args = hostArguments('window_permission_native.mjs', ['host'], ' [--pictures <dir>]');
const nap = (ms) => new Promise((r) => setTimeout(r, ms));
let told = [], port;
const PAGE = (name) => `<!doctype html><title>${name}</title><body style="margin:0;background:#c8e0ff">
${name === 'around' ? `<iframe src="http://127.0.0.1:${port}/inner" allow="clipboard-read" style="position:absolute;left:0;top:300px;width:300px;height:100px;border:0"></iframe>
<iframe src="http://127.0.0.1:${port}/shut" style="position:absolute;left:400px;top:300px;width:300px;height:100px;border:0"></iframe>
<iframe src="/within" style="position:absolute;left:0;top:450px;width:300px;height:100px;border:0"></iframe>` : ''}
<script>const tell = (what) => fetch('/told', { method: 'POST', body: '${name} ' + what });
const asks = () => navigator.clipboard.readText().then((text) => 'has ' + text, (why) => why.message.replace(/.*(: |https:)/, ''));
const state = () => navigator.permissions.query({ name: 'clipboard-read' }).then((of) => of.state);
navigator.permissions.query({ name: 'clipboard-read' }).then((of) => { of.onchange = () => tell('changes to ' + of.state); });
onclick = async () => { const all = [asks(), asks()]; tell('asks at ' + await state()); tell((await Promise.all(all)).join(' and ') + ' at ' + await state()); };
addEventListener('paste', async () => tell('pastes and ' + await asks()));
onstorage = () => tell('keeps ' + localStorage.length);
if ('${name}' === 'later') localStorage.own = 1;
tell('ready at ' + document.hasFocus());</script>`;
const server = createServer((req, res) => {
  let body = '';
  req.on('data', (of) => { body += of; }).on('end', () => {
    if (req.url === '/told') { told.push(body); return res.end(); }
    res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8', 'Cache-Control': 'no-store' });
    return res.end(PAGE(req.url.slice(1)));
  });
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
port = server.address().port;
// The words of the refusal, whose address the page above cuts to what is behind its last colon.
const POLICY = '//crbug.com/414348233 for more details.';
const A = `http://localhost:${port}`, B = `http://127.0.0.1:${port}`;
const until = async (is, ms = 12000) => { for (const end = Date.now() + ms; !is() && Date.now() < end;) await nap(50); return is(); };

const profile = mkdtempSync(join(tmpdir(), 'permission-'));
const plain = Object.fromEntries(Object.entries(process.env).filter(([k]) => !/^https?_proxy$/i.test(k)));
let host, text = '', ended;
const starts = (address) => {
  host = spawn(args.host, ['--user-data-dir', profile, '--host-resolver-rules', 'MAP * 127.0.0.1', '--disable-solver', '--scripted-window', '-', '--window-size=900,700', '--seed', address],
    { env: plain, stdio: ['pipe', 'ignore', 'pipe'] });
  host.stderr.on('data', (d) => { text += d; });
  ended = new Promise((r) => host.on('close', r));
};
const put = (...lines) => lines.flat().forEach((line) => host.stdin.write(`${line}\n`));
const rows = [];
const row = (name, holds, said = '') => { rows.push(holds); console.log(`  ${holds ? 'PASS' : 'FAIL'} ${name}${holds ? '' : ` (${said})`}`); };
let shots = 0;
const picture = async () => {
  if (!args.pictures) return;
  const file = join(profile, `${shots++}.ppm`);
  put(`picture ${file}`); await nap(400);
  copyFileSync(file, join(args.pictures, `permission-${shots - 1}.ppm`));
};
// The page is told what comes of it, and what of that is awaited comes.
const expects = async (name, holds) => {
  const is = await until(() => told.some((of) => of === holds));
  row(name, is, JSON.stringify(told));
  told = [];
};
const nothing = async (name) => { await nap(1200); row(name, !told.some((of) => / at /.test(of) && !/asks at|ready/.test(of)), JSON.stringify(told)); };
const page = click(450, TOP + 550), LEFT = 675 - 20, LINE = TOP - 5 + 20 + 30 + 42 + 18 + 19;
const ALLOW = click(LEFT - 42, LINE), BLOCK = click(LEFT - 84 - 10 - 42, LINE), CROSS = click(675 - 12 - 14, TOP - 5 + 16 + 14);
// The button at the left end of the address.
const SITE = click(137, MIDDLE);
const key = (name, code, number) => `key ${name} ${code} ${number}`;
const ENTER = key('Enter', 'Enter', 13), ESCAPE = key('Escape', 'Escape', 27), TAB = key('Tab', 'Tab', 9), DOWN = key('ArrowDown', 'ArrowDown', 40), PRESS = 'key \\s Space 32 \\s';
const opens = async (address) => { put(go(address)); await until(() => told.some((of) => of.includes('ready'))); await nap(300); told = []; };
const asks = async () => { put(page); await until(() => told.some((of) => of.includes('asks at'))); };

starts(`${A}/a`);
row('the page runs', await until(() => told.some((of) => of.includes('ready')), 30000), text.slice(-600));
put('copied of-another', 'drawn');
told = [];
await asks();
put(ALLOW, ENTER);
await nothing('what is pressed as the question comes up is no answer to it, nor is Enter');
await picture();
put(page);
await nothing('a press on the page beside it is none');
put(ALLOW);
await expects('Allow gives all that ask what is there', 'a has of-another and has of-another at granted');
await opens(`${A}/again`);
put(page);
await expects('the site is not asked again', 'again has of-another and has of-another at granted');
await opens(`${B}/b`);
await asks();
await nap(700);
put(ESCAPE);
await expects('Escape refuses this once', 'b Read permission denied. and Read permission denied. at prompt');
await asks();
await nap(700);
put(CROSS);
await expects('and so does the cross', 'b Read permission denied. and Read permission denied. at prompt');
await asks();
await nap(700);
put(TAB); await nap(300); await picture();
put(ENTER);
await expects('Tab goes to Block, and Enter takes that', 'b Read permission denied. and Read permission denied. at denied');
put(page);
await expects('a site that is blocked is refused with no question', 'b Read permission denied. and Read permission denied. at denied');
put(command(key('v', 'KeyV', 86)));
await expects('but a paste of the person\'s is read by the page that hears it', 'b pastes and has of-another');
await opens(`http://c.localhost:${port}/around`);
await nap(500);
put(click(550, TOP + 350));
await expects('a frame of another origin has to be allowed by the page', `shut ${[POLICY, POLICY].join(' and ')} at denied`);
put(click(150, TOP + 350));
await until(() => told.some((of) => of.includes('inner asks')));
await nap(700); await picture();
put(ALLOW);
await expects('and the person allows it for the page around it', 'inner has of-another and has of-another at granted');
put(page);
await expects('which has it then', 'around has of-another and has of-another at granted');
put(click(150, TOP + 500));
await expects('as a frame of its own origin has', 'within has of-another and has of-another at granted');
await opens(`${B}/b`);
put(page);
await expects('and the origin of the frame has it not', 'b Read permission denied. and Read permission denied. at denied');
put('close');
await ended;
told = [];
starts(`${A}/later`);
await until(() => told.some((of) => of.includes('ready')), 30000);
put('copied of-later', 'drawn', page);
await expects('the next start of the browser knows it still', 'later has of-later and has of-later at granted');
put(SITE);
await nap(900); await picture();
put(PRESS);
await expects('the button at the address shows a box whose first row takes it back', 'later changes to prompt');
put(ENTER);
await nap(300);
await asks();
await nap(700);
put(BLOCK);
await expects('so that the person is asked again', 'later Read permission denied. and Read permission denied. at denied');
put(command(key('i', 'KeyI', 73)));
await nap(900); await picture();
put(ESCAPE);
await nap(300);
put(page);
await expects('and nothing is taken back by closing what it shows', 'later Read permission denied. and Read permission denied. at denied');
put(SITE);
await nap(900);
put(PRESS);
await expects('a site that is blocked is asked for again too', 'later changes to prompt');
put(PRESS);
await expects('and one that has to ask is blocked before it does', 'later changes to denied');
put(DOWN, DOWN, DOWN, DOWN, DOWN, PRESS);
await nap(700); await picture();
const KEPT = 'later keeps 0';
row('the last row asks before it removes what the site keeps', !told.includes(KEPT));
put(key('ArrowUp', 'ArrowUp', 38), DOWN, PRESS);
await nap(700);
row('and asks anew once a key left it', !told.includes(KEPT));
put(PRESS);
await expects('a second press removes it', KEPT);
await nap(300); await picture();
put('close');
const stop = setTimeout(() => host.kill('SIGKILL'), 10000);
await ended;
clearTimeout(stop);
server.close(); server.closeAllConnections();
rmSync(profile, { recursive: true, force: true });
process.exit(rows.every(Boolean) ? 0 : 1);
