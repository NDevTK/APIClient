// A page's WebSockets against real Chrome's, over HTTP/1.1 (RFC 6455) and over the HTTP/2 connection that the page came by (RFC 8441): one
// loopback server serves a page that opens a socket, sends messages of which one is longer than either side has room for, has each sent
// back, closes it, and has another refused. Chrome loads it headed from a fresh profile, then apiclient-host --seed on the same port, and
// what each sent is compared: the handshakes' fields in order, but for the key's value; each message's opcode, flags and bytes on the
// wire, however many frames they came in; the cookies of a request behind them; and what the page saw.
//
//   node testing/wire_websocket_native.mjs --chrome <binary> --host <apiclient-host>
"use strict";
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { createServer } from 'node:http';
import { createSecureServer } from 'node:http2';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { createInflateRaw } from 'node:zlib';
import { launchChrome } from './chrome_launch.mjs';
import { hostArguments, hostSession, report } from './host_session.mjs';

const args = hostArguments('wire_websocket_native.mjs', ['chrome', 'host']);

const PAGE = `<!doctype html><script>
const at = location.origin.replace("http", "ws"), said = [];
const s = new WebSocket(at + "/chat?x=1", ["a", "b"]);
s.binaryType = "arraybuffer";
const long = Array.from({ length: 60000 }, (_, i) => (i * i % 9973).toString(36)).join(" ");
const all = ["hello hello hello hello", new Uint8Array([1, 2, 3]), "", long, "\\u20ac".repeat(9)];
s.onopen = () => { said.push(["open", s.protocol, s.extensions]); all.forEach(of => s.send(of)); said.push(s.bufferedAmount); };
let count = 0;
s.onmessage = e => {
  said.push(typeof e.data === "string" ? [e.data.length, e.data === all[count]] : Array.from(new Uint8Array(e.data)));
  if (++count === all.length) { said.push(s.bufferedAmount); s.close(3001, "why"); }
};
s.onclose = e => {
  said.push([e.wasClean, e.code, e.reason]);
  const other = new WebSocket(at + "/refuse");
  other.onerror = () => said.push("error");
  other.onclose = async e => {
    said.push([e.wasClean, e.code, e.reason]);
    await fetch("/end", { method: "POST", body: JSON.stringify(said) });
  };
};
</script>`;

/* What one browser sent: the handshakes, the messages and the end. */
let run = null;

/** Speaks as a server on the bytes of an open socket: sends each message back in frames of up to 40000 bytes, and answers a close. */
function speaks(stream) {
  const inflate = createInflateRaw();
  let bytes = Buffer.alloc(0), message = null;
  const waits = [];
  const frame = (first, body) => {
    const n = body.length;
    const head = n < 126 ? [first, n] : n < 65536 ? [first, 126, n >> 8, n & 255] : [first, 127, 0, 0, 0, 0, n >>> 24, n >> 16 & 255, n >> 8 & 255, n & 255];
    stream.write(Buffer.concat([Buffer.from(head), body]));
  };
  // The compression goes on from message to message, so each is inflated behind the one before it.
  const next = () => {
    const [first, body] = waits[0];
    const out = [];
    const take = (d) => out.push(d);
    inflate.on('data', take);
    inflate.write(Buffer.concat([body, Buffer.from([0, 0, 255, 255])]));
    inflate.flush(() => {
      inflate.off('data', take);
      const whole = Buffer.concat(out);
      for (let from = 0; from === 0 || from < whole.length; from += 40000) {
        const is_last = from + 40000 >= whole.length;
        frame((is_last ? 128 : 0) | (from === 0 ? first & 15 : 0), whole.subarray(from, from + 40000));
      }
      waits.shift();
      if (waits.length) next();
    });
  };
  stream.on('data', (d) => {
    bytes = Buffer.concat([bytes, d]);
    for (;;) {
      if (bytes.length < 2) return;
      const [first, second] = bytes;
      let count = second & 127, at = 2;
      if (count === 126) { if (bytes.length < 4) return; count = bytes.readUInt16BE(2); at = 4; }
      else if (count === 127) { if (bytes.length < 10) return; count = Number(bytes.readBigUInt64BE(2)); at = 10; }
      if (!(second & 128)) run.push(['a frame without a mask', first]);
      if (bytes.length < at + 4 + count) return;
      const mask = bytes.subarray(at, at + 4), body = Buffer.from(bytes.subarray(at + 4, at + 4 + count));
      body.forEach((b, i) => { body[i] = b ^ mask[i & 3]; });
      bytes = bytes.subarray(at + 4 + count);
      if ((first & 15) === 8) {
        run.push(['close', first, body.toString('hex')]);
        frame(136, body);
        stream.end();
        return;
      }
      message ??= [first & 127, []];
      message[1].push(body);
      if (first & 128) {
        const whole = Buffer.concat(message[1]);
        run.push([`message ${run.length}`, message[0], whole.length, createHash('sha256').update(whole).digest('hex')]);
        waits.push([message[0], whole]);
        if (waits.length === 1) next();
        message = null;
      }
    }
  });
  stream.on('error', () => {});
}

const redacted = (raw) => {
  const out = [];
  for (let i = 0; i < raw.length; i += 2) out.push(`${raw[i]}: ${/^sec-websocket-key$/i.test(raw[i]) ? raw[i + 1].length : raw[i + 1]}`);
  return out;
};
const HEAD = { 'content-type': 'text/html', 'cache-control': 'no-store' };

/** The page and its end, over either version. */
function serves(req, res) {
  if (req.url === '/end') {
    let body = '';
    req.on('data', (d) => { body += d; });
    req.on('end', () => {
      run.push(['cookies', [req.headers.cookie].flat().join('; ')]);
      run.push(['the page saw', body]);
      run.over = true;
      res.end();
    });
    return;
  }
  res.writeHead(req.url === '/' ? 200 : 404, { ...HEAD, 'set-cookie': 'c=1; Path=/' });
  res.end(req.url === '/' ? PAGE : '');
}

const first = createServer(serves);
first.on('upgrade', (req, socket) => {
  run.push([`GET ${req.url}`, ...redacted(req.rawHeaders)]);
  if (req.url === '/refuse') return void socket.end('HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n');
  const accept = createHash('sha1').update(req.headers['sec-websocket-key'] + '258EAFA5-E914-47DA-95CA-C5AB0DC85B11').digest('base64');
  socket.write('HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Protocol: b\r\nSet-Cookie: d=2\r\n' +
               `Sec-WebSocket-Accept: ${accept}\r\nSec-WebSocket-Extensions: permessage-deflate\r\n\r\n`);
  speaks(socket);
});

const certs = mkdtempSync(join(tmpdir(), 'websocket-cert-'));
const cert = join(certs, 'cert.pem'), key = join(certs, 'key.pem');
const made = spawnSync('openssl', ['req', '-x509', '-newkey', 'rsa:2048', '-nodes', '-keyout', key, '-out', cert, '-days', '1',
                                   '-subj', '/CN=localhost', '-addext', 'subjectAltName=DNS:localhost'], { stdio: 'ignore' });
if (made.status !== 0) { console.log('  FAIL openssl could not make the server certificate'); process.exit(1); }
const second = createSecureServer({ key: readFileSync(key), cert: readFileSync(cert), allowHTTP1: true, settings: { enableConnectProtocol: true } });
second.on('stream', (stream, headers, flags, raw) => {
  const path = headers[':path'];
  if (headers[':method'] === 'CONNECT') {
    run.push([`CONNECT ${path}`, ...redacted(raw)]);
    if (path === '/refuse') return stream.respond({ ':status': 403 }, { endStream: true });
    stream.respond({ ':status': 200, 'sec-websocket-protocol': 'b', 'sec-websocket-extensions': 'permessage-deflate', 'set-cookie': 'd=2' });
    return speaks(stream);
  }
  stream.url = path;
  stream.headers = headers;
  serves(stream, {
    writeHead: (status, of) => stream.respond({ ':status': status, ...of }),
    end: (body = '') => { if (!stream.headersSent) stream.respond({ ':status': 200 }); stream.end(body); },
  });
});
// A socket that came by a connection of its own.
second.on('upgrade', (req, socket) => { run.push([`GET ${req.url}`, ...redacted(req.rawHeaders)]); socket.end(); });

const rows = [];
let last = null;
for (const [name, server, scheme, forChrome, forHost] of [
  ['HTTP/1.1', first, 'http', [], []],
  ['HTTP/2', second, 'https', ['--ignore-certificate-errors'], ['--additional-trust-anchors', cert]],
]) {
  await new Promise((r) => server.listen(0, '127.0.0.1', r));
  const seed = `${scheme}://localhost:${server.address().port}/`;
  const ended = () => run.over === true;
  // Chrome 159 now and then has the sockets of a page that came over HTTP/2 come by connections of their own, both of them, though its other requests go
  // over that one. It is asked again then: what is compared is a socket over HTTP/2.
  let chrome, tries = 0;
  do {
    chrome = run = [];
    const c = launchChrome(args.chrome, seed, ['--no-proxy-server', ...forChrome]);
    const until = Date.now() + 30000;
    while (!ended() && Date.now() < until) await new Promise((r) => setTimeout(r, 200));
    await c.stop();
  } while (scheme === 'https' && chrome.some(([what]) => what.startsWith('GET /chat')) && ++tries < 5);
  const host = run = [];
  last = await hostSession(args, seed, { done: ended, ms: 30000, extra: forHost });
  server.close();
  rows.push([`${name}: Chrome reached the page's end`, chrome.over === true, `${chrome.length} things, at launch ${tries + 1}`]);
  for (let i = 0; i < Math.max(chrome.length, host.length); i++) {
    const [want, got] = [chrome[i], host[i]].map((of) => JSON.stringify(of ?? 'nothing'));
    rows.push([`${name}: ${(chrome[i] ?? host[i])[0]}`, want === got, want === got ? want.slice(0, 160) : `Chrome ${want}, host ${got}`]);
  }
}
rmSync(certs, { recursive: true, force: true });
report(rows, last);
