// apiclient-net-stack's TLS client (testing/native/tls_client.rs) against a real server: node's tls (OpenSSL), one
// server per row, limited to the suite, group, signature algorithm and options the row names. Each Chrome TLS 1.2
// suite gets a row with a certificate of the key type it authenticates with. A row compares what the client
// reports with what the server saw: the version and suite, the master secret (the client's NSS key log line
// against the server's own), the ALPN protocol, extended_master_secret, the NewSessionTicket, a stapled OCSP
// response, False Start where can_false_start allows it, and the HTTP reply read through the connection. Refusal
// rows name the reason and alert BoringSSL gives for the same server. Certificates are made with the openssl CLI.
// Refusals a conforming OpenSSL server never provokes (a downgrade sentinel, a P-521 leaf, which OpenSSL does not
// select for a client without secp521r1) are handshake_client.rs's unit tests. TLS 1.3 rows resume a session by
// its PSK, whose binders OpenSSL checks before it resumes; their key log lines are not compared, since the client
// prints its resumption secret.
//
//   node testing/tls_server_oracle.mjs [--client <tls_client binary>]
"use strict";
import { execFileSync, spawn } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { createServer } from 'node:tls';
import { fileURLToPath } from 'node:url';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
const args = {};
for (let i = 2; i < process.argv.length; i += 2) args[process.argv[i].replace(/^--/, '')] = process.argv[i + 1];
let client = args.client;
if (!client) {
  const { hostExample } = await import('../engine/native_host.mjs');
  const { objStore } = await import('../engine/obj_store.mjs');
  client = hostExample(ROOT, objStore(join(ROOT, 'engine')), 'apiclient-net-stack', 'tls_client');
}

const work = mkdtempSync(join(tmpdir(), 'tls-oracle-'));
// A self-signed leaf: `keyArgs` for `openssl req -newkey`, and the keyUsage extension if any.
const cert = (name, keyArgs, keyUsage) => {
  const key = join(work, name + '.key'), crt = join(work, name + '.crt');
  const ext = ['-addext', 'subjectAltName=DNS:oracle.test'];
  if (keyUsage) ext.push('-addext', 'keyUsage=critical,' + keyUsage);
  execFileSync('openssl', ['req', '-x509', '-newkey', keyArgs, '-nodes', '-keyout', key, '-out', crt,
                           '-days', '2', '-subj', '/CN=oracle.test', ...ext], { stdio: 'ignore' });
  return { key: readFileSync(key), cert: readFileSync(crt) };
};
const RSA = cert('rsa', 'rsa:2048');
const certs = {
  rsa: RSA,
  p256: (() => { execFileSync('openssl', ['ecparam', '-name', 'prime256v1', '-out', join(work, 'p256.pem')]);
                 return cert('p256e', 'ec:' + join(work, 'p256.pem')); })(),
  p384: (() => { execFileSync('openssl', ['ecparam', '-name', 'secp384r1', '-out', join(work, 'p384.pem')]);
                 return cert('p384e', 'ec:' + join(work, 'p384.pem')); })(),
  rsaEncipherOnly: cert('rsa-ke', 'rsa:2048', 'keyEncipherment'),
  rsaSignOnly: cert('rsa-ds', 'rsa:2048', 'digitalSignature'),
};

// Chrome's TLS 1.2 suites (cipher_suites.rs tls12_cipher_suites) by OpenSSL name, with the key that authenticates
// each and whether can_false_start allows it (ECDHE with an AEAD).
const SUITES = [
  ['0xc02b', 'ECDHE-ECDSA-AES128-GCM-SHA256', 'p256', true],
  ['0xc02f', 'ECDHE-RSA-AES128-GCM-SHA256', 'rsa', true],
  ['0xc02c', 'ECDHE-ECDSA-AES256-GCM-SHA384', 'p256', true],
  ['0xc030', 'ECDHE-RSA-AES256-GCM-SHA384', 'rsa', true],
  ['0xcca9', 'ECDHE-ECDSA-CHACHA20-POLY1305', 'p256', true],
  ['0xcca8', 'ECDHE-RSA-CHACHA20-POLY1305', 'rsa', true],
  ['0xc013', 'ECDHE-RSA-AES128-SHA', 'rsa', false],
  ['0xc014', 'ECDHE-RSA-AES256-SHA', 'rsa', false],
  ['0x009c', 'AES128-GCM-SHA256', 'rsa', false],
  ['0x009d', 'AES256-GCM-SHA384', 'rsa', false],
  ['0x002f', 'AES128-SHA', 'rsa', false],
  ['0x0035', 'AES256-SHA', 'rsa', false],
];

const rows = [];
for (const [id, name, key, fs] of SUITES)
  rows.push({ name: name, server: { ciphers: name, ...certs[key] },
              expect: { cipher: id, false_start: fs, ems: true, ticket: true } });
rows.push({ name: 'no extended_master_secret',
            server: { ciphers: 'ECDHE-RSA-AES128-GCM-SHA256', ...RSA, secureOptions: 1 /* SSL_OP_NO_EXTENDED_MASTER_SECRET */ },
            expect: { cipher: '0xc02f', ems: false } });
rows.push({ name: 'no ticket', server: { ciphers: 'AES128-GCM-SHA256', ...RSA,
                                         secureOptions: 0x4000 /* SSL_OP_NO_TICKET */ },
            expect: { cipher: '0x009c', ticket: false, session_id_len: 32 } });
rows.push({ name: 'no ALPN, so no False Start', alpn: null,
            server: { ciphers: 'ECDHE-RSA-AES128-GCM-SHA256', ...RSA }, expect: { false_start: false, alpn: '' } });
for (const [curve, group] of [['X25519', 29], ['P-256', 23], ['P-384', 24]])
  rows.push({ name: 'group ' + curve, server: { ciphers: 'ECDHE-RSA-AES128-GCM-SHA256', ...RSA, ecdhCurve: curve },
              expect: { group } });
for (const [sigalgs, sigalg, k] of [['RSA+SHA256', '0x0401', 'rsa'], ['RSA+SHA512', '0x0601', 'rsa'],
                                    ['RSA-PSS+SHA384', '0x0805', 'rsa'], ['ECDSA+SHA384', '0x0503', 'p384'],
                                    ['ECDSA+SHA256', '0x0403', 'p384']])
  rows.push({ name: 'signature ' + sigalgs + ' with ' + k,
              server: { ciphers: k === 'rsa' ? 'ECDHE-RSA-AES128-GCM-SHA256' : 'ECDHE-ECDSA-AES128-GCM-SHA256',
                        ...certs[k], sigalgs },
              expect: { sigalg } });
rows.push({ name: 'stapled OCSP response', ocsp: Buffer.from('an opaque OCSP response'),
            server: { ciphers: 'ECDHE-RSA-AES128-GCM-SHA256', ...RSA }, expect: { ocsp_len: 23 } });
rows.push({ name: 'ECDHE with a keyEncipherment-only RSA leaf',
            server: { ciphers: 'ECDHE-RSA-AES128-GCM-SHA256', ...certs.rsaEncipherOnly },
            expect: { error: 'KEY_USAGE_BIT_INCORRECT', alert: null } });
rows.push({ name: 'static RSA with a keyEncipherment-only RSA leaf',
            server: { ciphers: 'AES128-GCM-SHA256', ...certs.rsaEncipherOnly }, expect: { cipher: '0x009c' } });
rows.push({ name: 'static RSA with a digitalSignature-only RSA leaf',
            server: { ciphers: 'AES128-GCM-SHA256', ...certs.rsaSignOnly },
            expect: { error: 'KEY_USAGE_BIT_INCORRECT', alert: null } });
// Resumption: the client's second connection offers the first one's session (a ticket, or with tickets off the
// session ID, which the server's own cache resolves through its newSession and resumeSession events).
for (const [name, ciphers, secureOptions] of [['ticket', 'ECDHE-RSA-AES128-GCM-SHA256', 0],
                                              ['ticket, CBC suite', 'ECDHE-RSA-AES256-SHA', 0],
                                              ['ticket, no extended_master_secret', 'AES128-GCM-SHA256', 1],
                                              ['session ID', 'AES256-GCM-SHA384', 0x4000]])
  rows.push({ name: 'resume by ' + name, resume: true, server: { ciphers, ...RSA, secureOptions }, expect: {} });
// OpenSSL sends two NewSessionTickets after a TLS 1.3 handshake (SSL_CTX_set_num_tickets' default); the client
// offers the last. A SHA-384 suite checks the binder's hash follows the session's suite.
for (const suite of ['TLS_AES_128_GCM_SHA256', 'TLS_AES_256_GCM_SHA384'])
  rows.push({ name: 'TLS 1.3 resume by PSK, ' + suite, resume: true, maxVersion: 'TLSv1.3',
              server: { ciphers: suite, ...RSA },
              expect: { version: '0x0304', cipher: suite.endsWith('384') ? '0x1302' : '0x1301', new_sessions: 2 } });
// Renegotiation: the server sends a HelloRequest once the request arrives, and answers after the new handshake.
// Chrome renegotiates on HTTP/1.1 or with no ALPN protocol and refuses on h2 with no_renegotiation; a
// renegotiation that asks for a client certificate stops for the person's choice.
rows.push({ name: 'renegotiation on HTTP/1.1', renegotiate: {}, server: { ciphers: 'ECDHE-RSA-AES128-GCM-SHA256', ...RSA },
            expect: { renegotiations: 1 } });
rows.push({ name: 'renegotiation without ALPN', alpn: null, renegotiate: {},
            server: { ciphers: 'AES128-SHA', ...RSA }, expect: { renegotiations: 1, alpn: '', false_start: false } });
rows.push({ name: 'renegotiation refused on h2', alpnProtocols: ['h2'], renegotiate: {},
            server: { ciphers: 'ECDHE-RSA-AES128-GCM-SHA256', ...RSA }, expect: { error: 'NO_RENEGOTIATION', alert: 100 } });
rows.push({ name: 'renegotiation asking for a client certificate', renegotiate: { requestCert: true },
            server: { ciphers: 'ECDHE-RSA-AES128-GCM-SHA256', ...RSA },
            expect: { result: 'client certificate requested' } });
const runClient = (port, resume) => new Promise((resolve) => {
  const argv = [String(port), 'oracle.test', ...(resume ? ['resume'] : [])];
  const c = spawn(client, argv, { stdio: ['ignore', 'pipe', 'pipe'] });
  let out = '', err = '';
  c.stdout.on('data', (d) => { out += d; });
  c.stderr.on('data', (d) => { err += d; });
  c.on('exit', (code) => resolve({ code, out, err }));
});

let failed = 0;
for (const row of rows) {
  const seen = { keylog: [] };
  const opts = { minVersion: 'TLSv1.2', maxVersion: row.maxVersion || 'TLSv1.2', ...row.server };
  if (row.alpn !== null) opts.ALPNProtocols = row.alpnProtocols || ['http/1.1'];
  const server = createServer(opts, (sock) => {
    seen.protocol = sock.getProtocol();
    seen.cipher = sock.getCipher().standardName;
    (seen.reused ??= []).push(sock.isSessionReused());
    const reply = 'HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok';
    sock.once('data', () => {
      if (!row.renegotiate) return sock.end(reply);
      sock.renegotiate({ rejectUnauthorized: false, ...row.renegotiate }, (err) => {
        seen.renegotiated = err ? err.code || err.message : 'ok';
        if (!err) sock.end(reply);
      });
    });
    sock.on('error', () => {});
  });
  server.on('keylog', (line) => seen.keylog.push(line.toString().trim()));
  server.on('tlsClientError', (e) => { seen.serverError = e.code || e.message; });
  if (row.ocsp) server.on('OCSPRequest', (_c, _i, cb) => cb(null, row.ocsp));
  const cache = new Map();
  server.on('newSession', (id, data, cb) => { cache.set(id.toString('hex'), data); cb(); });
  server.on('resumeSession', (id, cb) => cb(null, cache.get(id.toString('hex')) || null));
  await new Promise((r) => server.listen(0, '127.0.0.1', r));
  const ran = await runClient(server.address().port, row.resume);
  await new Promise((r) => server.close(r));
  let got, again;
  try { [got, again] = ran.out.trim().split('\n').map((l) => JSON.parse(l)); }
  catch { got = { result: 'no report', out: ran.out, err: ran.err }; }
  const problems = [];
  if (row.resume) {
    if (!again || again.result !== 'ok' || !again.reused || JSON.stringify(seen.reused) !== '[false,true]')
      problems.push('the second connection did not resume on both sides');
    else if ((again.version === '0x0303' && !seen.keylog.includes(again.keylog)) || again.cipher !== got.cipher ||
             again.false_start ||
             again.reply !== 'HTTP/1.1 200 OK')
      problems.push('the resumed connection differs from the server\'s or the first');
  }
  const e = row.expect;
  if (e.result) {
    if (got.result !== e.result) problems.push('expected ' + e.result);
  } else if (e.error) {
    if (got.result !== 'error' || got.reason !== e.error || got.alert !== e.alert)
      problems.push('expected ' + e.error + ' with alert ' + e.alert);
  } else {
    if (got.result !== 'ok') problems.push('the client failed');
    const version = e.version || '0x0303', protocol = version === '0x0304' ? 'TLSv1.3' : 'TLSv1.2';
    if (got.version !== version || seen.protocol !== protocol) problems.push('not ' + protocol + ' on both sides');
    if (e.cipher && got.cipher !== e.cipher) problems.push('suite ' + got.cipher + ', expected ' + e.cipher);
    // After a renegotiation the established session is the new handshake's, whose master secret is the
    // server's latest; the client's line keeps the first client random.
    const master = (line) => line.split(' ')[2];
    if (version === '0x0303' &&
        (row.renegotiate ? master(got.keylog) !== master(seen.keylog.at(-1)) : !seen.keylog.includes(got.keylog)))
      problems.push('the master secret differs from the server\'s');
    if (got.reply !== 'HTTP/1.1 200 OK') problems.push('reply ' + JSON.stringify(got.reply));
    if ('false_start' in e && got.false_start !== e.false_start) problems.push('false_start ' + got.false_start);
    if ('ems' in e && got.ems !== e.ems) problems.push('ems ' + got.ems);
    if (e.ticket === true && !(got.ticket_len > 0)) problems.push('no ticket');
    if (e.ticket === false && got.ticket_len !== 0) problems.push('a ticket');
    if ('session_id_len' in e && got.session_id_len !== e.session_id_len) problems.push('session ID ' + got.session_id_len);
    if (got.new_sessions !== (e.new_sessions || 1)) problems.push(got.new_sessions + ' sessions for the cache');
    if ('alpn' in e && got.alpn !== e.alpn) problems.push('alpn ' + got.alpn);
    if (row.alpn !== null && !('alpn' in e) && got.alpn !== (row.alpnProtocols || ['http/1.1'])[0])
      problems.push('alpn ' + got.alpn);
    if (e.group && got.group !== e.group) problems.push('group ' + got.group);
    if (e.sigalg && got.sigalg !== e.sigalg) problems.push('sigalg ' + got.sigalg);
    if (e.ocsp_len && got.ocsp_len !== e.ocsp_len) problems.push('ocsp ' + got.ocsp_len);
    if ((e.renegotiations || 0) !== got.renegotiations) problems.push(got.renegotiations + ' renegotiations');
    if (e.renegotiations && seen.renegotiated !== 'ok') problems.push('the server saw ' + seen.renegotiated);
  }
  if (problems.length) failed++;
  console.log((problems.length ? 'FAIL ' : 'ok   ') + row.name +
              (problems.length ? ': ' + problems.join('; ') + '\n     client ' + JSON.stringify(got) +
                                 '\n     server ' + JSON.stringify(seen) : ''));
}
rmSync(work, { recursive: true, force: true });
console.log(rows.length - failed + '/' + rows.length + ' rows hold (node ' + process.version + ', OpenSSL ' +
            process.versions.openssl + ')');
process.exit(failed ? 1 : 0);
