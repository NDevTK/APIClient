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
import { TOP, command, type } from './window_places.mjs';

const args = hostArguments('window_clipboard_native.mjs', ['host']);
const shell = (does) => ['powershell', '-NoProfile', '-Command', `[Console]::InputEncoding = [Console]::OutputEncoding = New-Object Text.UTF8Encoding $false; ${does}`];
const TOOL = {
  win32: { gets: shell('[Console]::Out.Write((Get-Clipboard -Raw))'), puts: shell('Set-Clipboard -Value ([Console]::In.ReadToEnd())') },
  darwin: { gets: ['pbpaste'], puts: ['pbcopy'] },
  linux: { gets: ['xclip', '-selection', 'clipboard', '-out'], puts: ['xclip', '-selection', 'clipboard', '-in'] },
}[process.platform];
// Markup as each system has it, in ASCII: of the tools of Windows not every one reads UTF-8 there.
const forms = "Add-Type -AssemblyName System.Windows.Forms; [Windows.Forms.Clipboard]";
const MARKUP = {
  win32: {
    gets: () => run(shell(`${forms}::GetText('Html')`)),
    puts: (html) => {
      const lines = (at) => `Version:0.9\r\nStartHTML:${at[0]}\r\nEndHTML:${at[1]}\r\nStartFragment:${at[2]}\r\nEndFragment:${at[3]}\r\n`.replace(/\d{3,}/g, (n) => n.padStart(8, '0'));
      const [head, tail] = ['<html><body>around<!--StartFragment-->', '<!--EndFragment-->around</body></html>'], start = lines([1000, 1000, 1000, 1000]).length;
      const from = start + head.length, to = from + html.length, pad = (n) => String(n).padStart(8, '0');
      run(shell(`${forms}::SetText([Console]::In.ReadToEnd(), 'Html')`), lines([start, to + tail.length, from, to].map(pad)) + head + html + tail);
    },
  },
  darwin: {
    gets: () => Buffer.from(/HTML([0-9A-F]*)/.exec(run(['osascript', '-e', 'the clipboard as \u00ABclass HTML\u00BB']))?.[1] ?? '', 'hex').toString(),
    puts: (html) => run(['osascript', '-'], `set the clipboard to {\u00ABclass HTML\u00BB:\u00ABdata HTML${Buffer.from(html).toString('hex')}\u00BB}`),
  },
  linux: {
    gets: () => run(['xclip', '-selection', 'clipboard', '-target', 'text/html', '-out']),
    puts: (html) => execFileSync('xclip', ['-selection', 'clipboard', '-target', 'text/html', '-in'], { input: html, stdio: ['pipe', 'ignore', 'ignore'] }),
  },
}[process.platform];
const env = { ...process.env, LC_CTYPE: 'UTF-8' };
// The tool of X11 stays behind its answer to serve what it has, so none of its output is waited for.
const gets = () => execFileSync(TOOL.gets[0], TOOL.gets.slice(1), { encoding: 'utf8', env }).replaceAll('\r\n', '\n');
const run = ([tool, ...given], input) => { try { return execFileSync(tool, given, { encoding: 'utf8', env, input }); } catch (why) { return `${why}`; } };
const puts = (text) => execFileSync(TOOL.puts[0], TOOL.puts.slice(1), { input: text, stdio: ['pipe', 'ignore', 'ignore'], env });

const OWN = 'one “two”\nthrée 漢字 🙂', OTHER = 'of another\nprögram 漢 🙂';
let told = [];
const server = createServer((req, res) => {
  let body = '';
  req.on('data', (of) => { body += of; }).on('end', () => {
    if (req.url === '/told') { told.push(body); return res.end(); }
    res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8', 'Cache-Control': 'no-store' });
    return res.end(`<!doctype html><style>body { margin: 0 } textarea { position: absolute; left: 20px; top: 20px; width: 300px; height: 100px } #e { position: absolute; left: 20px; top: 150px; width: 300px; height: 100px }</style><textarea id=t>${OWN}</textarea><div id=e contenteditable>a<b class=c>b</b></div>
<script>const tell = (what) => fetch('/told', { method: 'POST', body: what }); t.onfocus = () => tell('focus'); t.oncopy = () => tell('copy'); t.oninput = () => tell('has ' + t.value); e.onfocus = () => tell('focus of e'); e.oncopy = () => tell('copy of e');
e.oninput = () => tell('holds ' + e.innerHTML); tell('ready');</script>`);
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
const letter = (of) => command(`key ${of} Key${of.toUpperCase()} ${of.toUpperCase().charCodeAt(0)}`);

const rows = [];
const row = (name, holds, said = '') => { rows.push(holds); console.log(`  ${holds ? 'PASS' : 'FAIL'} ${name}${holds ? '' : ` (${said})`}`); };
row('the page runs', await until(() => told.includes('ready'), 30000), text.slice(-600));
puts('before');
row('the tool has what it put there', gets() === 'before', JSON.stringify(gets()));
put('clipboard', 'drawn', `move 60 ${60 + TOP}`, 'press', 'release');
await until(() => told.includes('focus'));
put(...letter('a'), ...letter('c'));
await until(() => told.includes('copy'));
let found = '';
await until(() => { found = gets(); return found === OWN; });
row('another program has what is copied here', found === OWN, `${JSON.stringify(found)}; ${/@COPYREFUSED[^\n]*/.exec(text)?.[0] ?? ''}`);
puts(OTHER);
put(...letter('v'));
await until(() => told.includes(`has ${OTHER}`));
row('what another program copied is pasted here', told.includes(`has ${OTHER}`), JSON.stringify(told.slice(-3)));
put(`move 60 ${190 + TOP}`, 'press', 'release');
await until(() => told.includes('focus of e'));
put(...letter('a'), ...letter('c'));
await until(() => told.includes('copy of e'));
await until(() => { found = MARKUP.gets(); return /<b class="c"/.test(found); });
row('another program has the markup of what is copied here', /a(<\/span>)?<b class="c"[^>]*>b<\/b>/.test(found) && !found.includes('127.0.0.1'), JSON.stringify(found));
MARKUP.puts(`<i onclick="tell('RAN')">of</i><img src=/none onerror="tell('RAN')"><script>tell('RAN')</script><b>another &#x6F22;</b>`);
put(...letter('v'));
await until(() => told.some((of) => of.startsWith('holds ')));
const held = told.find((of) => of.startsWith('holds ')) ?? '';
row('markup that another program copied is pasted here', held === 'holds <i>of</i><img src="/none"><b>another 漢</b>', held);
await until(() => told.includes('RAN'), 1500);
row('nothing of it runs', !told.includes('RAN'), held);
told = [];
put(...letter('v'), ...type('yz'));
await until(() => told.some((of) => /z(<\/b>)?$/.test(of)));
row('what is typed behind a paste comes behind it', /漢(yz<\/b>|<\/b>yz)$/.test(told.at(-1)), JSON.stringify(told));
put('close');
const stop = setTimeout(() => host.kill('SIGKILL'), 10000);
await ended;
clearTimeout(stop);
server.close(); server.closeAllConnections();
rmSync(profile, { recursive: true, force: true });
process.exit(rows.every(Boolean) ? 0 : 1);
