// apiclient-net-stack's TLS socket (testing/native/tls_client.rs) against node's tls (OpenSSL): one server per row,
// limited to the suite, group, signature algorithm and options the row names, each Chrome TLS 1.2 suite with a
// leaf of the key type it authenticates with. Every leaf comes from the oracle's root, which the client's verifier
// holds as an additional trust anchor; a leaf from an unknown root and one for another name are the verifier's
// negative controls. A row compares the client's report with what the server saw: version, suite, the master
// secret (key log lines), ALPN, extended_master_secret, the ticket, a stapled OCSP response, False Start where
// can_false_start allows it, and the reply. Refusal rows name the net error Chrome's socket gives and the
// operation that gave it. Refusals a conforming OpenSSL server never provokes (a downgrade sentinel, a P-521 leaf)
// are handshake_client.rs's unit tests. TLS 1.3 rows resume by PSK, whose binders OpenSSL checks; their key log
// lines are not compared, since the client prints its resumption secret.
//
//   node testing/tls_server_oracle.mjs [--client <tls_client binary>]
"use strict";
import { execFileSync, spawn } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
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
const openssl = (...argv) => execFileSync('openssl', argv, { stdio: 'ignore' });
// A root CA. The client trusts the oracle's root, whose DER it reads from ROOT_DER, and not the other.
const root = (name) => {
  const key = join(work, name + '.key'), crt = join(work, name + '.crt');
  openssl('req', '-x509', '-newkey', 'rsa:2048', '-nodes', '-keyout', key, '-out', crt, '-days', '2', '-sha256',
          '-subj', '/CN=' + name, '-addext', 'keyUsage=critical,keyCertSign,cRLSign');
  return { key, crt };
};
const CA = root('oracle root'), OTHER_CA = root('other root');
const ROOT_DER = join(work, 'root.der');
openssl('x509', '-in', CA.crt, '-outform', 'DER', '-out', ROOT_DER);
// A leaf for `dns` issued by `issuer`: `keyArgs` for `openssl req -newkey`, and the keyUsage extension if any.
let serial = 1;
const cert = (name, keyArgs, keyUsage, issuer = CA, dns = 'oracle.test') => {
  const key = join(work, name + '.key'), csr = join(work, name + '.csr'), crt = join(work, name + '.crt');
  const ext = join(work, name + '.ext');
  writeFileSync(ext, ['subjectAltName=DNS:' + dns, 'basicConstraints=critical,CA:FALSE',
                      'extendedKeyUsage=serverAuth', 'authorityKeyIdentifier=keyid',
                      ...(keyUsage ? ['keyUsage=critical,' + keyUsage] : [])].join('\n') + '\n');
  openssl('req', '-new', '-newkey', keyArgs, '-nodes', '-keyout', key, '-out', csr, '-subj', '/CN=' + dns);
  openssl('x509', '-req', '-in', csr, '-CA', issuer.crt, '-CAkey', issuer.key, '-set_serial', String(serial++),
          '-days', '2', '-sha256', '-extfile', ext, '-out', crt);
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
            expect: { error: -181 /* ERR_SSL_KEY_USAGE_INCOMPATIBLE */, at: 'connect' } });
rows.push({ name: 'static RSA with a keyEncipherment-only RSA leaf',
            server: { ciphers: 'AES128-GCM-SHA256', ...certs.rsaEncipherOnly }, expect: { cipher: '0x009c' } });
rows.push({ name: 'static RSA with a digitalSignature-only RSA leaf',
            server: { ciphers: 'AES128-GCM-SHA256', ...certs.rsaSignOnly },
            expect: { error: -181 /* ERR_SSL_KEY_USAGE_INCOMPATIBLE */, at: 'connect' } });
// The verifier's negative controls: a chain to a root the client does not hold, and a leaf for another name.
rows.push({ name: 'a leaf from an unknown root',
            server: { ciphers: 'ECDHE-RSA-AES128-GCM-SHA256', ...cert('unknown', 'rsa:2048', null, OTHER_CA) },
            expect: { error: -202 /* ERR_CERT_AUTHORITY_INVALID */, at: 'connect' } });
rows.push({ name: 'a leaf for another name',
            server: { ciphers: 'ECDHE-RSA-AES128-GCM-SHA256', ...cert('other', 'rsa:2048', null, CA, 'other.test') },
            expect: { error: -200 /* ERR_CERT_COMMON_NAME_INVALID */, at: 'connect' } });
// Resumption: the client's second connection offers what its session cache kept from the first (a ticket, or with
// tickets off the session ID, which the server's own cache resolves through its newSession and resumeSession
// events).
for (const [name, ciphers, secureOptions] of [['ticket', 'ECDHE-RSA-AES128-GCM-SHA256', 0],
                                              ['ticket, CBC suite', 'ECDHE-RSA-AES256-SHA', 0],
                                              ['ticket, no extended_master_secret', 'AES128-GCM-SHA256', 1],
                                              ['session ID', 'AES256-GCM-SHA384', 0x4000]])
  rows.push({ name: 'resume by ' + name, resumes: [false, true], server: { ciphers, ...RSA, secureOptions }, expect: {} });
// OpenSSL sends two NewSessionTickets after a full TLS 1.3 handshake (SSL_CTX_set_num_tickets' default) and none
// after a resumption. A TLS 1.3 session is single-use, so the cache offers the last ticket to the second
// connection, the first to the third, and nothing to the fourth, as Chrome 155 does against the same server
// (testing/tls_resume_site.mjs). A SHA-384 suite checks the binder's hash follows the session's suite.
for (const suite of ['TLS_AES_128_GCM_SHA256', 'TLS_AES_256_GCM_SHA384'])
  rows.push({ name: 'TLS 1.3 resume by PSK, ' + suite, resumes: [false, true, true, false], maxVersion: 'TLSv1.3',
              server: { ciphers: suite, ...RSA },
              expect: { version: '0x0304', cipher: suite.endsWith('384') ? '0x1302' : '0x1301', new_sessions: 2 } });
// Renegotiation: the server sends a HelloRequest once the request arrives, and answers after the new handshake.
// Chrome renegotiates on HTTP/1.1 or with no ALPN protocol and refuses on h2 with no_renegotiation, which
// MapOpenSSLErrorSSL leaves a protocol error; a renegotiation that asks for a client certificate stops for the
// person's choice. A renegotiation is witnessed by the server's own callback and by the reply, which the server
// sends only after it, read under the new keys.
rows.push({ name: 'renegotiation on HTTP/1.1', renegotiate: {}, server: { ciphers: 'ECDHE-RSA-AES128-GCM-SHA256', ...RSA },
            expect: { renegotiated: true } });
rows.push({ name: 'renegotiation without ALPN', alpn: null, renegotiate: {},
            server: { ciphers: 'AES128-SHA', ...RSA }, expect: { renegotiated: true, alpn: '', false_start: false } });
rows.push({ name: 'renegotiation refused on h2', alpnProtocols: ['h2'], renegotiate: {},
            server: { ciphers: 'ECDHE-RSA-AES128-GCM-SHA256', ...RSA }, expect: { error: -107 /* ERR_SSL_PROTOCOL_ERROR */, at: 'read' } });
rows.push({ name: 'renegotiation asking for a client certificate', renegotiate: { requestCert: true },
            server: { ciphers: 'ECDHE-RSA-AES128-GCM-SHA256', ...RSA },
            expect: { error: -110 /* ERR_SSL_CLIENT_AUTH_CERT_NEEDED */, at: 'read' } });
const runClient = (port, connections) => new Promise((resolve) => {
  const argv = [String(port), 'oracle.test', ROOT_DER, ...(connections ? [String(connections)] : [])];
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
  const ran = await runClient(server.address().port, row.resumes && row.resumes.length);
  await new Promise((r) => server.close(r));
  let got, later;
  try { [got, ...later] = ran.out.trim().split('\n').map((l) => JSON.parse(l)); }
  catch { got = { result: 'no report', out: ran.out, err: ran.err }; }
  const problems = [];
  if (row.resumes) {
    const all = [got, ...later];
    const resumed = all.filter((a) => a.reused);
    if (all.length !== row.resumes.length || all.some((a) => a.result !== 'ok') ||
        JSON.stringify(all.map((a) => a.reused)) !== JSON.stringify(row.resumes) ||
        JSON.stringify(seen.reused) !== JSON.stringify(row.resumes))
      problems.push('the connections did not resume as ' + JSON.stringify(row.resumes) + ' on both sides');
    else if (resumed.some((a) => (a.version === '0x0303' && !seen.keylog.includes(a.keylog)) || a.cipher !== got.cipher ||
                                 a.false_start || a.reply !== 'HTTP/1.1 200 OK'))
      problems.push('a resumed connection differs from the server\'s or the first');
    else if (all.some((a) => (a.offered !== '') !== a.reused))
      problems.push('a connection offered a session it did not resume, or resumed one it did not offer');
    else if (new Set(resumed.map((a) => a.offered)).size !== resumed.length && row.maxVersion === 'TLSv1.3')
      problems.push('a TLS 1.3 ticket was offered twice');
  }
  const e = row.expect;
  if (e.error) {
    if (got.result !== 'error' || got.net_error !== e.error || got.at !== e.at)
      problems.push('expected ' + e.error + ' from ' + e.at);
    if (row.renegotiate && seen.renegotiated === 'ok') problems.push('the server renegotiated');
  } else {
    if (got.result !== 'ok') problems.push('the client failed');
    const version = e.version || '0x0303', protocol = version === '0x0304' ? 'TLSv1.3' : 'TLSv1.2';
    if (got.version !== version || seen.protocol !== protocol) problems.push('not ' + protocol + ' on both sides');
    if (e.cipher && got.cipher !== e.cipher) problems.push('suite ' + got.cipher + ', expected ' + e.cipher);
    // The key log line is the first handshake's: a renegotiation's session is not resumable, so the cache gets
    // none, and the reply read under the renegotiated keys is that handshake's witness.
    if (version === '0x0303' && !seen.keylog.includes(got.keylog))
      problems.push('the master secret differs from the server\'s');
    if (got.cert_status !== 0 || got.known_root || got.verified_chain !== 2)
      problems.push('the chain did not verify to the oracle\'s root');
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
    if ((e.renegotiated ? 'ok' : undefined) !== seen.renegotiated) problems.push('the server saw ' + seen.renegotiated);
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
