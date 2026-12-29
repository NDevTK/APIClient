// node testing/two_tabs.mjs <programs> <dir> <pictures> <seconds>: Directus in one tab and NocoDB in another, with the panel, and what each process holds.
import { spawn } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, statSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { extname, join, resolve, sep } from 'node:path';
import { APPS, prepared } from './published_apps.mjs';
import { command, go, tab, type } from './window_places.mjs';
const [programs, dir, pictures, seconds] = process.argv.slice(2);
mkdirSync(dir, { recursive: true }); mkdirSync(pictures, { recursive: true });
const TYPES = { '.html': 'text/html', '.js': 'text/javascript', '.mjs': 'text/javascript', '.css': 'text/css', '.json': 'application/json', '.svg': 'image/svg+xml', '.png': 'image/png', '.woff2': 'font/woff2', '.wasm': 'application/wasm' };
const serving = (site) => createServer((req, res) => {
  let file = join(site, decodeURIComponent(new URL(req.url, 'http://app.test').pathname));
  if (existsSync(file) && statSync(file).isDirectory()) file = join(file, 'index.html');
  if (file.startsWith(site + sep) && existsSync(file)) { res.writeHead(200, { 'Content-Type': TYPES[extname(file)] ?? 'application/octet-stream' }); return res.end(readFileSync(file)); }
  return res.writeHead(401, { 'Content-Type': 'application/json' }).end('{"detail":"Not authenticated"}');
});
const at = {};
for (const name of ['directus', 'nocodb']) {
  const server = serving(resolve(join(prepared(name, dir), 'site'))); await new Promise((done) => server.listen(0, '127.0.0.1', done));
  at[name] = `http://127.0.0.1:${server.address().port}${APPS[name].page ?? '/'}`;
}
const wait = Number(seconds) * 1000, F12 = 'key F12 F12 123', W = 1400;
const profile = mkdtempSync(join(tmpdir(), 'two-'));
const shot = (name) => [`picture ${resolve(pictures)}/${name}.ppm`, `says ${name}`];
const script = [F12, `wait ${wait}`, ...shot('1-directus'), ...command('key t KeyT 84'), 'wait 500', ...type(at.nocodb), 'key Enter Enter 13', `wait ${wait}`, ...shot('2-nocodb'),
  tab(0, 2, W).on, 'press', 'release', 'wait 700', ...shot('3-directus-again'), `wait ${wait}`, ...shot('4-directus-later'), tab(1, 2, W).on, 'press', 'release', 'wait 700', ...shot('5-nocodb-again'), 'move 1273 62', 'press', 'release', 'wait 1500', ...shot('6-nocodb-panel'), tab(0, 2, W).on, 'press', 'release', 'wait 1500', ...shot('7-directus-panel'), 'close'];
const host = spawn(join(resolve(programs), 'apiclient-host'), ['--user-data-dir', join(profile, 'profile'), '--scripted-window', '-', `--window-size=${W},800`, '--seed', at.directus], { stdio: ['pipe', 'ignore', 'pipe'] });
host.stdin.on('error', () => {}); host.stdin.write(script.join('\n') + '\n');
const began = Date.now(), t = () => ((Date.now() - began) / 1000).toFixed(0);
host.stderr.on('data', (d) => { for (const line of String(d).split('\n')) if (/@SAYS|@SOLVER|@E |@PAUSED|panicked|crash/i.test(line)) console.log(t(), line.slice(0, 400)); });
const every = setInterval(() => {
  const all = [];
  for (const pid of readdirSync('/proc').filter((of) => /^\d+$/.test(of))) try {
    const cmd = readFileSync(`/proc/${pid}/cmdline`, 'utf8'); if (!/apiclient/.test(cmd.split('\0')[0])) continue;
    const rss = /VmRSS:\s+(\d+)/.exec(readFileSync(`/proc/${pid}/status`, 'utf8'))?.[1] ?? 0;
    const ticks = readFileSync(`/proc/${pid}/stat`, 'utf8').split(') ')[1].split(' ');
    all.push(`${pid}:${/renderer/.test(cmd) ? 'r' : /net/.test(cmd) ? 'n' : 'h'} ${(rss / 1024).toFixed(0)}MB ${((Number(ticks[11]) + Number(ticks[12])) / 100).toFixed(0)}s`);
  } catch {}
  console.log(t(), all.join(' | '));
}, 4000);
await new Promise((done) => host.on('close', (code, signal) => { console.log('ended', code, signal); done(); }));
clearInterval(every); process.exit(0);
