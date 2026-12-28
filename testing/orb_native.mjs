// Opaque-response blocking in the engine and in Chrome: a page has a script, an image and a style sheet each load files of another origin, of every
// type that host/zone/src/orb.rs tells and with bodies that it looks into, and says which of them loaded.
//
//   node testing/orb_native.mjs --host <apiclient-host> --chrome <Chrome's binary>
import { spawn } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { launchChrome } from './chrome_launch.mjs';

const args = {};
for (let i = 2; i < process.argv.length; i += 2) args[process.argv[i].replace(/^--/, '')] = process.argv[i + 1];
if (!args.host || !args.chrome) {
  console.log('usage: node testing/orb_native.mjs --host <apiclient-host> --chrome <binary>');
  process.exit(2);
}

const HTML = '<html><head>', DATA = '{"x" : 3}', SCRIPT = 'window.ran = 1;';
const GIF = Buffer.from('R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7', 'base64').toString('latin1');
/* Type, body, further headers. */
const FILES = [
  ...['text/html', 'text/plain', 'text/javascript', 'application/octet-stream', 'application/json', 'application/xml', 'image/png', 'text/css', 'video/mp4', 'x/y', null]
    .flatMap((type) => [HTML, DATA, SCRIPT, GIF, '', '<?xml version="1.0"?>', ")]}'\n[1]", '{}&&[1]'].flatMap((body) => [[type, body], [type, body, { 'X-Content-Type-Options': 'nosniff' }]])),
  ...['application/pdf', 'application/zip', 'text/csv', 'application/x-protobuf', 'text/yaml', 'application/grpc+proto', 'text/event-stream', 'multipart/signed',
    'application/ld+json', 'application/rss+xml', 'image/svg+xml', 'application/dash+xml', 'text/vtt', 'application/ogg', 'application/vnd.oasis.opendocument.text',
    'text/html; charset=utf-8', 'TEXT/HTML', 'garbage'].flatMap((type) => [[type, SCRIPT], [type, HTML], [type, GIF]]),
  ...['<!-- a --><html>', '<!-- a -->\n<html>', '<!-- a -->', `<!--${'.'.repeat(1100)}-->\n<html>`, '<br>', '<htm', '  \n<P>', '\ufeff<html>', '{', '{}', '{ "a\\"b" : 1', '{"a"}',
    '[1, 2]', '{} && 1', 'while(1);', 'for (;;);[1]', '#define a', '\u00ff\u00e0', 'ID3', '....ftyp', '%PDF-', 'BM'].map((body) => ['text/plain', body]),
  ['image/svg+xml', '<svg xmlns="http://www.w3.org/2000/svg"/>'],
  ['text/html', SCRIPT, {}, 404], ['text/html', HTML, {}, 500], ['text/javascript', HTML, {}, 404],
  ['text/javascript', SCRIPT, { 'Content-Range': 'bytes 5-19/20' }, 206], ['text/javascript', SCRIPT, { 'Content-Range': 'bytes 0-14/20' }, 206],
  ['text/html', '', {}, 204],
];
/* A redirect of the other origin to a file of the page's own, and one of the page's to the other's. */
const LEADS = [['back', FILES.findIndex(([type, body]) => type === 'text/html' && body === HTML)], ['away', FILES.findIndex(([type, body]) => type === 'text/html' && body === HTML)]];

const PAGE = `<!doctype html><meta charset=utf-8><body><script>
const other = 'http://other.test:' + location.port, out = {};
const loads = (e, to) => new Promise((r) => { e.onload = () => r('ok'); e.onerror = () => r('fail'); if (e.rel) e.href = to; else e.src = to; document.head.append(e); setTimeout(() => r('none'), 9000); });
const link = () => Object.assign(document.createElement('link'), { rel: 'stylesheet' });
(async () => {
  window.onerror = () => true;
  const one = async (i) => {
    const to = other + '/file?' + i;
    [out['script ' + i], out['image ' + i], out['sheet ' + i], out['fetch ' + i]] = await Promise.all([loads(document.createElement('script'), to), loads(new Image(), to), loads(link(), to),
      fetch(to, { mode: 'no-cors' }).then((r) => r.type + r.status, () => 'fail')]);
  };
  const all = Array.from({ length: ${FILES.length} }, (_, i) => i);
  while (all.length) await Promise.all(all.splice(0, 20).map(one));
  for (const [name, i] of ${JSON.stringify(LEADS)}) out[name] = await loads(document.createElement('script'), (name === 'back' ? other : '') + '/' + name + '?' + i);
  fetch('/said', { method: 'POST', body: JSON.stringify(out) });
})();
</script>`;

const rules = 'MAP * 127.0.0.1';
const theirs = await answers((port) => {
  const chrome = launchChrome(args.chrome, `http://page.test:${port}/`, [`--host-resolver-rules=${rules}`, '--no-proxy-server']);
  return () => chrome.stop();
}, 90000);
const ours = await answers((port) => {
  const profile = mkdtempSync(join(tmpdir(), 'orb-')), env = Object.fromEntries(Object.entries(process.env).filter(([k]) => !/^https?_proxy$/i.test(k)));
  const host = spawn(args.host, ['--user-data-dir', profile, '--disable-solver', '--host-resolver-rules', rules, '--seed', `http://page.test:${port}/`], { stdio: 'ignore', env });
  const ended = new Promise((r) => host.on('close', r));
  return async () => { host.kill('SIGTERM'); await ended; rmSync(profile, { recursive: true, force: true }); };
}, 180000);

let failed = !ours || !theirs;
if (failed) console.log(`  FAIL ${ours ? 'Chrome' : 'the engine'} said nothing`);
else {
  const names = Object.keys(theirs), other = names.filter((k) => ours[k] !== theirs[k]);
  failed = other.length > 0;
  const count = names.filter((k) => theirs[k] === 'fail').length;
  console.log(`  ${failed ? 'FAIL' : 'PASS'} ${names.length} loads, of which ${count} fail in Chrome`);
  for (const k of other) console.log(`    ${k} ${JSON.stringify(FILES[k.split(' ')[1]] ?? '').slice(0, 90)}: Chrome ${theirs[k]}, ours ${ours[k]}`);
}
process.exit(failed ? 1 : 0);

/** What the page said in the browser that `open` starts, or null when `ms` went by. */
async function answers(open, ms) {
  let said;
  const word = new Promise((r) => { said = r; });
  const server = createServer((req, res) => {
    let body = '';
    req.on('data', (d) => { body += d; });
    req.on('end', () => {
      const url = new URL(req.url, 'http://x'), port = server.address().port;
      if (url.pathname === '/said') { res.writeHead(204).end(); return said(JSON.parse(body)); }
      if (url.pathname === '/') return res.writeHead(200, { 'Content-Type': 'text/html' }).end(PAGE);
      const lead = { '/back': 'page.test', '/away': 'other.test' }[url.pathname];
      if (lead) return res.writeHead(302, { Location: `http://${lead}:${port}/file${url.search}` }).end();
      const [type, text, more, status] = FILES[url.search.slice(1)] ?? [null, '', {}, 404];
      const bytes = Buffer.from(text, /[^\u0000-\u00ff]/.test(text) ? 'utf8' : 'latin1');
      res.writeHead(status ?? 200, { ...(type === null ? {} : { 'Content-Type': type }), ...more, ...(status === 204 ? {} : { 'Content-Length': bytes.length }) });
      res.end(bytes);
    });
  });
  await new Promise((r) => server.listen(0, '127.0.0.1', r));
  const close = open(server.address().port);
  const answer = await Promise.race([word, new Promise((r) => setTimeout(() => r(null), ms))]);
  await close();
  server.closeAllConnections();
  server.close();
  return answer;
}
