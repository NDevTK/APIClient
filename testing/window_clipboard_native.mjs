// What a person copies in the window reaches other programs, and what they copy there comes with a paste: the system's clipboard beside the
// system's own tool for it (`Get-Clipboard` and `Set-Clipboard`, `pbpaste` and `pbcopy`, `xclip` on X11).
//
//   node testing/window_clipboard_native.mjs --host <apiclient-host>
"use strict";
import { execFileSync, spawn } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { hostArguments } from './host_session.mjs';
import { TOP } from './window_places.mjs';

const args = hostArguments('window_clipboard_native.mjs', ['host']);
const shell = (does) => ['powershell', '-NoProfile', '-Command', `[Console]::InputEncoding = [Console]::OutputEncoding = New-Object Text.UTF8Encoding $false; ${does}`];
const TOOL = {
  win32: { gets: shell('[Console]::Out.Write((Get-Clipboard -Raw))'), puts: shell('Set-Clipboard -Value ([Console]::In.ReadToEnd())') },
  darwin: { gets: ['pbpaste'], puts: ['pbcopy'] },
  linux: { gets: ['xclip', '-selection', 'clipboard', '-out'], puts: ['xclip', '-selection', 'clipboard', '-in'] },
}[process.platform];
const env = { ...process.env, LC_CTYPE: 'UTF-8' };
// The tool of X11 stays behind its answer to serve what it has, so none of its output is waited for.
const gets = () => execFileSync(TOOL.gets[0], TOOL.gets.slice(1), { encoding: 'utf8', env }).replaceAll('\r\n', '\n');
const puts = (text) => execFileSync(TOOL.puts[0], TOOL.puts.slice(1), { input: text, stdio: ['pipe', 'ignore', 'inherit'], env });

const OWN = 'one “two”\nthrée 漢字 🙂', OTHER = 'of another\nprögram 漢 🙂';
let told = [];
const server = createServer((req, res) => {
  let body = '';
  req.on('data', (of) => { body += of; }).on('end', () => {
    if (req.url === '/told') { told.push(body); return res.end(); }
    res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8', 'Cache-Control': 'no-store' });
    return res.end(`<!doctype html><style>body { margin: 0 } textarea { position: absolute; left: 20px; top: 20px; width: 300px; height: 100px }</style><textarea id=t>${OWN}</textarea>
<script>const tell = (what) => fetch('/told', { method: 'POST', body: what }); t.onfocus = () => tell('focus'); t.oncopy = () => tell('copy'); t.oninput = () => tell('has ' + t.value); tell('ready');</script>`);
  });
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const nap = (ms) => new Promise((r) => setTimeout(r, ms));
const until = async (is, ms = 15000) => { for (const end = Date.now() + ms; !is() && Date.now() < end;) await nap(100); return is(); };

const profile = mkdtempSync(join(tmpdir(), 'clipboard-'));
const plain = Object.fromEntries(Object.entries(process.env).filter(([k]) => !/^https?_proxy$/i.test(k)));
const host = spawn(args.host, ['--user-data-dir', profile, '--host-resolver-rules', 'MAP * 127.0.0.1', '--disable-solver', '--scripted-window', '-', '--window-size=900,700',
  '--seed', `http://127.0.0.1:${server.address().port}/page`], { env: plain, stdio: ['pipe', 'ignore', 'pipe'] });
let text = '';
host.stderr.on('data', (d) => { text += d; });
const ended = new Promise((r) => host.on('close', r));
const put = (...lines) => lines.forEach((line) => host.stdin.write(`${line}\n`));
const control = (letter) => ['down Control ControlLeft 17', `key ${letter} Key${letter.toUpperCase()} ${letter.toUpperCase().charCodeAt(0)}`, 'up Control ControlLeft 17'];

const rows = [];
const row = (name, holds, said = '') => { rows.push(holds); console.log(`  ${holds ? 'PASS' : 'FAIL'} ${name}${holds ? '' : ` (${said})`}`); };
row('the page runs', await until(() => told.includes('ready'), 30000), text.slice(-600));
puts('before');
row('the tool has what it put there', gets() === 'before', JSON.stringify(gets()));
put('clipboard', 'drawn', `move 60 ${60 + TOP}`, 'press', 'release');
await until(() => told.includes('focus'));
put(...control('a'), ...control('c'));
await until(() => told.includes('copy'));
let found = '';
await until(() => { found = gets(); return found === OWN; });
row('another program has what is copied here', found === OWN, `${JSON.stringify(found)}; ${/@COPYREFUSED[^\n]*/.exec(text)?.[0] ?? ''}`);
puts(OTHER);
put(...control('v'));
await until(() => told.includes(`has ${OTHER}`));
row('what another program copied is pasted here', told.includes(`has ${OTHER}`), JSON.stringify(told.slice(-3)));
put('close');
const stop = setTimeout(() => host.kill('SIGKILL'), 10000);
await ended;
clearTimeout(stop);
server.close(); server.closeAllConnections();
rmSync(profile, { recursive: true, force: true });
process.exit(rows.every(Boolean) ? 0 : 1);
