/* Whether real apps stand in the window: each of testing/published_apps.mjs is opened in a window with no screen, from its files on loopback and
 * with 401 for the rest, as a person without an account finds it, who clicks, types, scrolls and makes the window smaller.
 *
 *   node testing/apps_window.mjs <programs> <dir> [--seconds 12] [--slowly <parts>] [--pictures <dir>] [<app>...]
 *
 * <dir> keeps the archives. `--slowly`: each file comes in so many parts with 50 ms between them, as over a slow connection: 45 seconds
 * then, since NocoDB asks for 330 files, six at a time. An app fails where the host, the network process, its page or its solver ended, or
 * where the window shows one colour alone where the page is. */
import { spawn } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, statSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { extname, join, resolve, sep } from 'node:path';
import { APPS, die, prepared } from './published_apps.mjs';
import { solverResult } from './solver_result.mjs';
import { TOP, click, type } from './window_places.mjs';

const opt = { seconds: null, slowly: 1, pictures: null }, rest = [];
for (let i = 2; i < process.argv.length; i++) {
  const a = process.argv[i];
  if (a.startsWith('--') && a.slice(2) in opt) opt[a.slice(2)] = process.argv[++i]; else rest.push(a);
}
opt.seconds ??= opt.slowly > 1 ? 45 : 12;
const [programs, dir, ...names] = rest;
if (!programs || !dir || !names.every((name) => name in APPS)) die(`usage: node testing/apps_window.mjs <programs> <dir> [--seconds n] [--slowly parts] [--pictures <dir>] [${Object.keys(APPS).join(' | ')}]...`);
mkdirSync(dir, { recursive: true });
if (opt.pictures) mkdirSync(opt.pictures, { recursive: true });

const TYPES = { '.html': 'text/html', '.js': 'text/javascript', '.mjs': 'text/javascript', '.css': 'text/css', '.json': 'application/json', '.svg': 'image/svg+xml',
  '.png': 'image/png', '.jpg': 'image/jpeg', '.webp': 'image/webp', '.ico': 'image/x-icon', '.woff2': 'font/woff2', '.woff': 'font/woff', '.wasm': 'application/wasm' };
async function sends(res, bytes) {
  const length = Math.ceil(bytes.length / opt.slowly) || 1;
  for (let at = 0; at < bytes.length && !res.destroyed; at += length) {
    if (at) await new Promise((done) => setTimeout(done, 50));
    res.write(bytes.subarray(at, at + length));
  }
  res.end();
}
const serving = (site) => createServer((req, res) => {
  let file = join(site, decodeURIComponent(new URL(req.url, 'http://app.test').pathname));
  if (existsSync(file) && statSync(file).isDirectory()) file = join(file, 'index.html');
  if (file.startsWith(site + sep) && existsSync(file)) {
    res.writeHead(200, { 'Content-Type': TYPES[extname(file)] ?? 'application/octet-stream' });
    return sends(res, readFileSync(file));
  }
  return res.writeHead(401, { 'Content-Type': 'application/json' }).end('{"detail":"Not authenticated"}');
});

const [WIDTH, HEIGHT] = [1280, 800];
/* The colours in the page's part of a picture, up to a few. */
function colours(file, width) {
  const all = readFileSync(file), seen = new Set(), pixels = all.subarray(all.length - width * HEIGHT * 3 + width * TOP * 3);
  for (let i = 0; i < pixels.length && seen.size < 4; i += 3) seen.add(pixels.readUIntBE(i, 3));
  return seen.size;
}

async function opened(name) {
  const site = resolve(join(prepared(name, dir), 'site')), server = serving(site);
  await new Promise((done) => server.listen(0, '127.0.0.1', done));
  const profile = mkdtempSync(join(tmpdir(), 'apps-')), picture = join(opt.pictures ? resolve(opt.pictures) : profile, `${name}.ppm`);
  const places = [[640, 300], [640, 420], [200, 200], [1100, 120], [640, 600]];
  const script = ['key F12 F12 123', `resize ${WIDTH} ${HEIGHT}`, `wait ${opt.seconds * 1000}`, `picture ${picture}`,
    ...places.flatMap(([x, y]) => [...click(x, y), 'wait 200', ...type('a1'), 'wheel 0 240', 'wait 200']),
    'resize 700 800', 'wait 500', 'wheel 0 -900', 'key F12 F12 123', 'wait 1500', 'close'];
  const host = spawn(join(resolve(programs), 'apiclient-host'), ['--user-data-dir', join(profile, 'profile'), '--scripted-window', '-',
    '--seed', `http://127.0.0.1:${server.address().port}${APPS[name].page ?? '/'}`], { stdio: ['pipe', 'ignore', 'pipe'] });
  host.stdin.on('error', () => { /* the host ended, which its code says */ });
  host.stdin.write(script.join('\n') + '\n');
  const said = solverResult();
  let last = '', panic = null;
  host.stderr.on('data', (d) => {
    const lines = (last + d).split('\n');
    last = lines.pop();
    for (const line of lines) {
      if (/LOST|panicked/.test(line)) console.log('P', line.slice(0, 6000));
      if (line.startsWith('@E ')) { panic ??= line.slice(3, 500); console.log('E', line.slice(0, 6000)) };
      const record = /^\[host\] (@[A-Z]+) (\{.*)$/.exec(line);
      if (record) said.take(record[1], JSON.parse(record[2]));
    }
  });
  const late = setTimeout(() => host.kill('SIGKILL'), (Number(opt.seconds) + 40) * 1000);
  const [code, signal] = await new Promise((done) => host.on('close', (...how) => done(how)));
  clearTimeout(late);
  server.close();
  server.closeAllConnections();
  const wrong = said.document().gone.map((why) => `a process ended: ${why.replace(/\s+/g, ' ')}`);
  if (code !== 0) wrong.push(`the host ended with ${code ?? signal}${panic ? `: ${panic}` : ''}`);
  if (existsSync(picture) && colours(picture, WIDTH) < 2) wrong.push('the window shows one colour alone');
  rmSync(profile, { recursive: true, force: true });
  return wrong;
}

let isRed = false;
for (const name of names.length ? names : Array(25).fill('directus')) {
  const wrong = await opened(name);
  isRed ||= wrong.length > 0;
  console.log(`${wrong.length ? 'FAIL' : 'ok  '} ${name}${wrong.map((of) => `\n     ${of}`).join('')}`);
}
process.exit(Number(isRed));
