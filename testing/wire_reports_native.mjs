// The reports that a document sends of itself (Reporting API §3.5), against real Chrome's: one loopback server serves two pages over HTTPS whose policies
// name endpoints, of their own origin and of another. What each endpoint was sent, its fields in order and its reports, is compared, once for
// the first report, which goes at once, and once for those that go as the document leaves.
//
//   node testing/wire_reports_native.mjs --chrome <binary> --host <apiclient-host>
"use strict";
import { spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { createServer } from 'node:https';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { launchChrome } from './chrome_launch.mjs';
import { hostArguments, hostSession, report } from './host_session.mjs';

const args = hostArguments('wire_reports_native.mjs', ['chrome', 'host']);
const wait = (ms) => new Promise((r) => setTimeout(r, ms));

const certs = mkdtempSync(join(tmpdir(), 'reports-cert-')), cert = join(certs, 'cert.pem'), key = join(certs, 'key.pem');
const made = spawnSync('openssl', ['req', '-x509', '-newkey', 'rsa:2048', '-nodes', '-keyout', key, '-out', cert, '-days', '1',
                                   '-subj', '/CN=localhost', '-addext', 'subjectAltName=DNS:localhost,IP:127.0.0.1'], { stdio: 'ignore' });
if (made.status !== 0) { console.log('  FAIL openssl could not make the server certificate'); process.exit(1); }

const picture = (name) => `new Image().src = ${JSON.stringify(name)};`;
const PAGES = {
  // Chrome keeps a page that is left for a way back, and its reports to the end of the minute. The document of a frame that is taken away leaves.
  '/': {
    headers: () => ({}),
    script: `const frame = document.createElement("iframe"); frame.src = "/framed"; document.body.append(frame);
      setTimeout(() => { frame.remove(); setTimeout(() => { location.href = "/next?q"; }, 500); }, 2500);`,
  },
  '/framed': {
    headers: (other) => ({
      'reporting-endpoints': `own="/own?1", far="${other}/far"`,
      'content-security-policy': "img-src 'none'; report-to own; report-uri /unused",
      'content-security-policy-report-only': "script-src 'unsafe-inline' 'report-sample'; report-to far",
    }),
    script: `${picture('/first.png?q#f')} setTimeout(() => { ${picture('/second.png')} eval("1"); }, 1500);`,
  },
  '/next': {
    headers: () => ({ 'reporting-endpoints': 'own="/own?2"', 'content-security-policy': "img-src 'none'; report-to nobody; report-uri /uri" }),
    script: `${picture('/third.png')} setTimeout(() => fetch("/end", { method: "POST" }), 1500);`,
  },
};

const LEFT_OUT = /^(sec-ch-ua|user-agent|accept-encoding|accept-language|connection|host)/i;
/* What one browser sent to endpoints, and whether it came to the end. */
let run = null;

/* A body as it is compared: how old a report is depends on the machine, and what sent it on the browser. */
const said = (body) => body.replaceAll(/"age":\d+/g, '"age":AGE').replaceAll(/"user_agent":"[^"]+"/g, '"user_agent":"AGENT"')
  .replaceAll(`:${server.address().port}`, ':PORT');

const server = createServer({ key: readFileSync(key), cert: readFileSync(cert) }, (req, res) => {
  const [path] = req.url.split('?'), other = `https://127.0.0.1:${server.address().port}`;
  const page = PAGES[path];
  if (page) {
    res.writeHead(200, { 'content-type': 'text/html', ...page.headers(other) });
    return res.end(`<!doctype html><body><script>${page.script}</script>`);
  }
  let body = '';
  req.on('data', (d) => { body += d; });
  req.on('end', () => {
    if (path === '/end') { run.over = true; return res.end(); }
    if (path === '/favicon.ico') { res.writeHead(404); return res.end(); }
    const fields = [];
    for (let i = 0; i < req.rawHeaders.length; i += 2) if (!LEFT_OUT.test(req.rawHeaders[i])) fields.push(`${req.rawHeaders[i]}: ${said(req.rawHeaders[i + 1])}`);
    run.push([`${req.method} ${req.url}`, fields, said(body)]);
    res.writeHead(200, { 'access-control-allow-origin': req.headers.origin ?? '*', 'access-control-allow-headers': 'content-type' });
    return res.end();
  });
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const seed = `https://localhost:${server.address().port}/`;
const ended = () => run.over === true;
const chrome = run = [];
const c = launchChrome(args.chrome, seed, ['--no-proxy-server', '--ignore-certificate-errors']);
for (const until = Date.now() + 40000; !ended() && Date.now() < until;) await wait(200);
await wait(500);
await c.stop();
const host = run = [];
const last = await hostSession(args, seed, { done: ended, ms: 40000, extra: ['--additional-trust-anchors', cert] });
server.close();
rmSync(certs, { recursive: true, force: true });

const rows = [["Chrome reached the pages' end", chrome.over === true, `${chrome.length} things`], ["the host reached the pages' end", host.over === true, `${host.length} things`]];
/* Those to one endpoint, whose lengths depend on what was left out of the bodies. */
const to = (sent, name) => sent.filter((of) => of[0] === name).map(([, fields, body]) => [fields.filter((of) => !/^content-length/i.test(of)), body]);
for (const name of new Set([...chrome, ...host].map((of) => of[0]))) {
  const [want, got] = [chrome, host].map((sent) => JSON.stringify(to(sent, name)));
  rows.push([name, want === got, want === got ? want.slice(0, 160) : `Chrome ${want}, host ${got}`]);
}
report(rows, last);
