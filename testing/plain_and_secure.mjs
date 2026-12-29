// One loopback port that speaks HTTP both in the clear and through TLS, told apart by the first byte of a connection, for a check of which of the two
// a browser asks by. Its certificate is made for the run: Chrome is told its key, and apiclient-host the certificate.
import { spawnSync } from 'node:child_process';
import { createHash, X509Certificate } from 'node:crypto';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { createServer as plain } from 'node:http';
import { createServer as secure } from 'node:https';
import { createServer as raw } from 'node:net';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

/** `answers(scheme)` gives the listener of the requests that come by it. Of a WebSocket it has no response to write to, and none opens. `names`: the hosts of the certificate. `plain()`: how many connections came in the clear. */
export async function plainAndSecure(names, answers) {
  const dir = mkdtempSync(join(tmpdir(), 'plain-and-secure-')), [key, cert] = ['key.pem', 'cert.pem'].map((name) => join(dir, name));
  const made = spawnSync('openssl', ['req', '-x509', '-newkey', 'rsa:2048', '-nodes', '-keyout', key, '-out', cert, '-days', '1', '-subj', `/CN=${names[0]}`,
    '-addext', `subjectAltName=${names.map((name) => `DNS:${name}`)}`], { stdio: 'ignore' });
  if (made.status !== 0) { console.log('  FAIL openssl could not make the server certificate'); process.exit(1); }
  const pair = { key: readFileSync(key), cert: readFileSync(cert) };
  const speaks = [plain(answers('http')), secure(pair, answers('https'))];
  speaks.forEach((of, i) => of.on('upgrade', (req, socket) => { answers(['http', 'https'][i])(req, null); socket.destroy(); }));
  const hash = createHash('sha256').update(new X509Certificate(pair.cert).publicKey.export({ type: 'spki', format: 'der' })).digest('base64');
  let clear = 0;
  const server = raw((socket) => {
    socket.on('error', () => { /* it was left */ });
    socket.once('data', (first) => {
      const isSecure = first[0] === 0x16;
      clear += isSecure ? 0 : 1;
      socket.pause();
      socket.unshift(first);
      speaks[isSecure ? 1 : 0].emit('connection', socket);
      process.nextTick(() => socket.resume());
    });
  });
  await new Promise((r) => server.listen(0, '127.0.0.1', r));
  return {
    port: String(server.address().port),
    chrome: ['--no-proxy-server', '--ignore-certificate-errors-spki-list=' + hash, '--host-resolver-rules=MAP * 127.0.0.1'],
    host: ['--additional-trust-anchors', cert],
    plain: () => clear,
    closes() { speaks.forEach((of) => of.closeAllConnections()); server.close(); rmSync(dir, { recursive: true, force: true }); },
  };
}
