// A TLS, HTTP and QUIC endpoint that records what a client puts on the wire, so a send stack can be compared
// against real Chrome, whose sends it must match. Per connection it writes one JSON line: the ClientHello as sent
// (RFC 8446 §4.1.2 Client Hello, extensions in order with GREASE named), the negotiated ALPN, whether the server
// resumed a session, and either the HTTP/2 frames the client sent before and around its requests (RFC 9113 §3.4
// HTTP/2 connection preface, §6 frame definitions; header blocks decoded per RFC 7541 with each field's
// representation) or the HTTP/1.1 request head as raw lines. Every request is answered 200 "ok", or, with --site,
// by that module's reply(): a module exporting `hosts` (mapped to loopback), `start` (the path Chrome is pointed
// at on the first host), `wait` (milliseconds Chrome runs) and reply({ method, authority, path }) answering
// { status, headers: [[name, value]], body, close }, `close` ending the connection after the reply. With --quic
// it also reads QUIC on the same UDP port (serveQuic), and Chrome reaches the hosts over QUIC.
//   node testing/wire_capture.mjs <port> <out.jsonl> [cert-dir] [--site <module>] [--quic]   (a self-signed
//                                                  certificate for wire.test, kept in cert-dir when one is named)
//   node testing/wire_capture.mjs --chrome <chrome binary> <out.jsonl> <port> [--site <module>] [--quic]
//                                                                 (Chrome's own navigation, captured)
//   node testing/wire_capture.mjs (--compare | --compare-hellos) <a.jsonl> <b.jsonl>   (all facts, or hellos only)
"use strict";
import { createServer } from 'node:net';
import { TLSSocket, createSecureContext } from 'node:tls';
import { createSocket } from 'node:dgram';
import { appendFileSync, existsSync, mkdtempSync, readFileSync, readdirSync, rmSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { createCipheriv, createDecipheriv, createHash, createHmac } from 'node:crypto';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

// RFC 7541 Appendix B Huffman code, symbol order 0..256 (256 is EOS).
const HUFFMAN_CODES = [8184,8388568,268435426,268435427,268435428,268435429,268435430,268435431,268435432,16777194,1073741820,268435433,268435434,1073741821,268435435,268435436,268435437,268435438,268435439,268435440,268435441,268435442,1073741822,268435443,268435444,268435445,268435446,268435447,268435448,268435449,268435450,268435451,20,1016,1017,4090,8185,21,248,2042,1018,1019,249,2043,250,22,23,24,0,1,2,25,26,27,28,29,30,31,92,251,32764,32,4091,1020,8186,33,93,94,95,96,97,98,99,100,101,102,103,104,105,106,107,108,109,110,111,112,113,114,252,115,253,8187,524272,8188,16380,34,32765,3,35,4,36,5,37,38,39,6,116,117,40,41,42,7,43,118,44,8,9,45,119,120,121,122,123,32766,2044,16381,8189,268435452,1048550,4194258,1048551,1048552,4194259,4194260,4194261,8388569,4194262,8388570,8388571,8388572,8388573,8388574,16777195,8388575,16777196,16777197,4194263,8388576,16777198,8388577,8388578,8388579,8388580,2097116,4194264,8388581,4194265,8388582,8388583,16777199,4194266,2097117,1048553,4194267,4194268,8388584,8388585,2097118,8388586,4194269,4194270,16777200,2097119,4194271,8388587,8388588,2097120,2097121,4194272,2097122,8388589,4194273,8388590,8388591,1048554,4194274,4194275,4194276,8388592,4194277,4194278,8388593,67108832,67108833,1048555,524273,4194279,8388594,4194280,33554412,67108834,67108835,67108836,134217694,134217695,67108837,16777201,33554413,524274,2097123,67108838,134217696,134217697,67108839,134217698,16777202,2097124,2097125,67108840,67108841,268435453,134217699,134217700,134217701,1048556,16777203,1048557,2097126,4194281,2097127,2097128,8388595,4194282,4194283,33554414,33554415,16777204,16777205,67108842,8388596,67108843,134217702,67108844,67108845,134217703,134217704,134217705,134217706,134217707,268435454,134217708,134217709,134217710,134217711,134217712,67108846,1073741823];
const HUFFMAN_LENGTHS = [13,23,28,28,28,28,28,28,28,24,30,28,28,30,28,28,28,28,28,28,28,28,30,28,28,28,28,28,28,28,28,28,6,10,10,12,13,6,8,11,10,10,8,11,8,6,6,6,5,5,5,6,6,6,6,6,6,6,7,8,15,6,12,10,13,6,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,8,7,8,13,19,13,14,6,15,5,6,5,6,5,6,6,6,5,7,7,6,6,6,5,6,7,6,5,5,6,7,7,7,7,7,15,11,14,13,28,20,22,20,20,22,22,22,23,22,23,23,23,23,23,24,23,24,24,22,23,24,23,23,23,23,21,22,23,22,23,23,24,22,21,20,22,22,23,23,21,23,22,22,24,21,22,23,23,21,21,22,21,23,22,23,23,20,22,22,22,23,22,22,23,26,26,20,19,22,23,22,25,26,26,26,27,27,26,24,25,19,21,26,27,27,26,27,24,21,21,26,26,28,27,27,27,20,24,20,21,22,21,21,23,22,22,25,25,24,24,26,23,26,27,26,26,27,27,27,27,27,28,27,27,27,27,27,26,30];
// RFC 7541 Appendix A static table, index 1..61.
const STATIC_TABLE = [[":authority",""],[":method","GET"],[":method","POST"],[":path","/"],[":path","/index.html"],[":scheme","http"],[":scheme","https"],[":status","200"],[":status","204"],[":status","206"],[":status","304"],[":status","400"],[":status","404"],[":status","500"],["accept-charset",""],["accept-encoding","gzip, deflate"],["accept-language",""],["accept-ranges",""],["accept",""],["access-control-allow-origin",""],["age",""],["allow",""],["authorization",""],["cache-control",""],["content-disposition",""],["content-encoding",""],["content-language",""],["content-length",""],["content-location",""],["content-range",""],["content-type",""],["cookie",""],["date",""],["etag",""],["expect",""],["expires",""],["from",""],["host",""],["if-match",""],["if-modified-since",""],["if-none-match",""],["if-range",""],["if-unmodified-since",""],["last-modified",""],["link",""],["location",""],["max-forwards",""],["proxy-authenticate",""],["proxy-authorization",""],["range",""],["referer",""],["refresh",""],["retry-after",""],["server",""],["set-cookie",""],["strict-transport-security",""],["transfer-encoding",""],["user-agent",""],["vary",""],["via",""],["www-authenticate",""]];

// RFC 8701 §2 GREASE values are 0x?A?A with both bytes equal.
const isGrease = (v) => (v & 0x0f0f) === 0x0a0a && (v >> 8) === (v & 0xff);
const hex16 = (v) => '0x' + v.toString(16).padStart(4, '0');
const named = (v) => (isGrease(v) ? 'GREASE' : hex16(v));

class Reader {
  constructor(buf) { this.b = buf; this.o = 0; }
  u8() { return this.b[this.o++]; }
  u16() { const v = this.b.readUInt16BE(this.o); this.o += 2; return v; }
  u24() { const v = this.b.readUIntBE(this.o, 3); this.o += 3; return v; }
  take(n) { if (this.o + n > this.b.length) throw new Error('short read'); const s = this.b.subarray(this.o, this.o + n); this.o += n; return s; }
  vec8() { return new Reader(this.take(this.u8())); }
  vec16() { return new Reader(this.take(this.u16())); }
  done() { return this.o >= this.b.length; }
  list16() { const out = []; while (!this.done()) out.push(this.u16()); return out; }
}

// draft-ietf-tls-trust-anchor-ids-03 §4.1 Overview: a TrustAnchorIDList, each ID a relative OID (§3 Trust Anchor
// Identifiers), written here in dotted form. The draft leaves the codepoint TBD; 0xca34 is where Chrome sends it.
function trustAnchorIds(body) {
  const l = new Reader(body).vec16(); const ids = [];
  while (!l.done()) {
    const raw = l.vec8().b; const arcs = []; let v = 0;
    for (const b of raw) { v = v * 128 + (b & 0x7f); if (!(b & 0x80)) { arcs.push(v); v = 0; } }
    ids.push(arcs.join('.'));
  }
  return ids;
}

function decodeExtension(type, body) {
  const r = new Reader(body);
  switch (type) {
    case 0: { const l = r.vec16(); const t = l.u8(); return { server_name: t === 0 ? l.vec16().b.toString() : null }; }
    case 10: return { groups: r.vec16().list16().map(named) };
    case 11: return { ec_point_formats: [...r.vec8().b] };
    case 13: return { signature_algorithms: r.vec16().list16().map(named) };
    case 16: case 17513: case 17613: {
      const l = r.vec16(); const p = [];
      while (!l.done()) p.push(l.vec8().b.toString());
      return { protocols: p };
    }
    case 27: return { algorithms: r.vec8().list16().map(hex16) };
    case 43: return { versions: r.vec8().list16().map(named) };
    case 45: return { modes: [...r.vec8().b] };
    case 51: {
      const l = r.vec16(); const s = [];
      while (!l.done()) { const g = l.u16(); s.push([named(g), l.vec16().b.length]); }
      return { key_shares: s };
    }
    case 5: return { status_type: r.u8(), rest: body.length - 1 };
    case 41: {
      // RFC 8446 §4.2.11 Pre-Shared Key Extension, the ClientHello's OfferedPsks: each identity (its ticket's
      // length and digest, which names a ticket across connections) with its obfuscated_ticket_age, then the binders.
      const ids = r.vec16(); const identities = [];
      while (!ids.done()) {
        const t = ids.vec16().b; const age = ids.take(4).readUInt32BE(0);
        identities.push({ length: t.length, sha256: createHash('sha256').update(t).digest('hex').slice(0, 16), age });
      }
      const bs = r.vec16(); const binders = [];
      while (!bs.done()) binders.push(bs.vec8().b.length);
      return { identities, binders };
    }
    case 65037: {
      // draft-ietf-tls-esni-25 §5 The "encrypted_client_hello" Extension: the outer variant carries suite, id, enc, payload.
      const t = r.u8(); if (t !== 0) return { ech_type: t };
      const kdf = r.u16(), aead = r.u16(); r.u8();
      return { ech_type: 0, kdf: hex16(kdf), aead: hex16(aead), enc: r.vec16().b.length, payload: r.vec16().b.length };
    }
    case 57: return { transport_parameters: transportParameters(body) };
    default: return body.length <= 8 ? { length: body.length, bytes: body.toString('hex') }
                                     : { length: body.length, sha256: createHash('sha256').update(body).digest('hex').slice(0, 16),
                                         ...(type === 0xca34 ? { trust_anchor_ids: trustAnchorIds(body) } : {}) };
  }
}

// RFC 8446 §4.1.2: the ClientHello's fields in wire order; random, session id and key material are reduced to lengths.
function parseClientHello(rec) {
  const r = new Reader(rec);
  const handshakes = [];
  while (!r.done()) {
    const ct = r.u8(); r.u16(); const frag = r.vec16().b;
    if (ct !== 22) throw new Error('first record is not a handshake');
    handshakes.push(frag);
  }
  return { record_length: rec.length, ...clientHelloMessage(Buffer.concat(handshakes)) };
}

// The ClientHello handshake message itself, as TLS records or QUIC CRYPTO frames carry it.
function clientHelloMessage(message) {
  const h = new Reader(message);
  if (h.u8() !== 1) throw new Error('not a ClientHello');
  const body = new Reader(h.take(h.u24()));
  const out = { legacy_version: hex16(body.u16()) };
  body.take(32);
  out.session_id = body.vec8().b.length;
  out.cipher_suites = body.vec16().list16().map(named);
  out.compression = [...body.vec8().b];
  out.extensions = [];
  const ex = body.vec16();
  while (!ex.done()) {
    const t = ex.u16(); const b = ex.vec16().b;
    out.extensions.push({ type: named(t), ...decodeExtension(isGrease(t) ? -1 : t, b), ...(isGrease(t) ? { length: b.length } : {}) });
  }
  return out;
}

// RFC 9000 §16 Variable-Length Integer Encoding: a value past 2^53 stays a decimal string.
function varint(r) {
  const first = r.take(1)[0];
  let v = BigInt(first & 0x3f);
  for (let i = 1; i < 1 << (first >> 6); i++) v = (v << 8n) | BigInt(r.take(1)[0]);
  return v <= BigInt(Number.MAX_SAFE_INTEGER) ? Number(v) : v.toString();
}

// RFC 9000 §18.2 Transport Parameter Definitions, with the extensions quiche's TransportParameterIdToString names
// (quic/core/crypto/transport_parameters.cc at 0b2bc13f). §18.1 Reserved Transport Parameters: an identifier
// 31 * N + 27 is GREASE.
const TRANSPORT_PARAMETERS = new Map([
  [0x00, ['original_destination_connection_id', 'cid']], [0x01, ['max_idle_timeout', 'int']],
  [0x02, ['stateless_reset_token', 'bytes']], [0x03, ['max_udp_payload_size', 'int']],
  [0x04, ['initial_max_data', 'int']], [0x05, ['initial_max_stream_data_bidi_local', 'int']],
  [0x06, ['initial_max_stream_data_bidi_remote', 'int']], [0x07, ['initial_max_stream_data_uni', 'int']],
  [0x08, ['initial_max_streams_bidi', 'int']], [0x09, ['initial_max_streams_uni', 'int']],
  [0x0a, ['ack_delay_exponent', 'int']], [0x0b, ['max_ack_delay', 'int']],
  [0x0c, ['disable_active_migration', 'flag']], [0x0d, ['preferred_address', 'bytes']],
  [0x0e, ['active_connection_id_limit', 'int']], [0x0f, ['initial_source_connection_id', 'cid']],
  [0x10, ['retry_source_connection_id', 'cid']], [0x11, ['version_information', 'versions']],
  [0x20, ['max_datagram_frame_size', 'int']], [0x173e, ['discard', 'bytes']], [0x219e, ['scone_supported', 'flag']],
  [0x26ab, ['google_handshake_message', 'bytes']], [0x219bbcd0, ['debugging_sni', 'bytes']],
  [0x3127, ['initial_round_trip_time', 'int']], [0x3128, ['google_connection_options', 'tags']],
  [0xff04de1b, ['min_ack_delay_us', 'int']], [0x17f7586d2cb571, ['reliable_stream_reset', 'flag']],
]);

// RFC 9000 §18 Transport Parameter Encoding: each parameter's identifier, name and value in wire order. Integers
// are decoded; connection IDs, random bytes and GREASE are reduced to lengths.
function transportParameters(body) {
  const r = new Reader(body), out = [];
  while (!r.done()) {
    const id = varint(r), value = new Reader(r.take(varint(r)));
    const grease = typeof id === 'number' ? id % 31 === 27 : BigInt(id) % 31n === 27n;
    const [name, kind] = grease ? ['GREASE', 'bytes'] : TRANSPORT_PARAMETERS.get(id) || ['unknown', 'bytes'];
    const p = { id: typeof id === 'number' ? '0x' + id.toString(16) : id, name };
    if (kind === 'int') p.value = varint(value);
    else if (kind === 'flag') p.length = value.b.length;
    else if (kind === 'versions') {
      // RFC 9368 §3 Version Information: the chosen version, then the available versions.
      p.chosen = '0x' + value.take(4).toString('hex'); p.available = [];
      while (!value.done()) p.available.push('0x' + value.take(4).toString('hex'));
    } else if (kind === 'tags') {
      p.tags = [];
      while (!value.done()) p.tags.push(value.take(4).toString('latin1'));
    } else p.length = value.b.length;
    if (['int', 'versions', 'tags'].includes(kind) && !value.done()) p.trailing = value.b.length - value.o;
    out.push(p);
  }
  return out;
}

// RFC 8446 §7.1 Key Schedule: HKDF-Expand-Label over SHA-256 with an empty context.
function hkdfExpandLabel(secret, label, length) {
  const full = Buffer.from('tls13 ' + label);
  const info = Buffer.concat([Buffer.from([length >> 8, length & 0xff, full.length]), full, Buffer.from([0])]);
  let t = Buffer.alloc(0), okm = Buffer.alloc(0);
  for (let i = 1; okm.length < length; i++) {
    t = createHmac('sha256', secret).update(Buffer.concat([t, info, Buffer.from([i])])).digest();
    okm = Buffer.concat([okm, t]);
  }
  return okm.subarray(0, length);
}

// RFC 9001 §5.2 Initial Secrets: the client's Initial key, IV and header protection key for QUIC version 1,
// derived from the Destination Connection ID of its first Initial packet.
function clientInitialKeys(dcid) {
  const salt = Buffer.from('38762cf7f55934b34d179ae6a4c80cadccbb7f0a', 'hex');
  const secret = hkdfExpandLabel(createHmac('sha256', salt).update(dcid).digest(), 'client in', 32);
  return { key: hkdfExpandLabel(secret, 'quic key', 16), iv: hkdfExpandLabel(secret, 'quic iv', 12),
           hp: hkdfExpandLabel(secret, 'quic hp', 16) };
}

// RFC 9001 §5.4 Header Protection and §5.3 AEAD Usage: an Initial packet's packet number and payload, given the
// packet's bytes and the offset of its Packet Number field. AES-128-GCM's tag failing throws.
function openInitial(packet, pnOffset, keys) {
  const sample = packet.subarray(pnOffset + 4, pnOffset + 20);
  const ecb = createCipheriv('aes-128-ecb', keys.hp, null);
  const mask = ecb.update(sample);
  const header = Buffer.from(packet.subarray(0, pnOffset + 4));
  header[0] ^= mask[0] & 0x0f;
  const pnLength = (header[0] & 3) + 1;
  let pn = 0;
  for (let i = 0; i < pnLength; i++) { header[pnOffset + i] ^= mask[1 + i]; pn = pn * 256 + header[pnOffset + i]; }
  const nonce = Buffer.from(keys.iv);
  for (let i = 0, v = pn; i < 6; i++, v = Math.floor(v / 256)) nonce[11 - i] ^= v & 0xff;
  const aead = createDecipheriv('aes-128-gcm', keys.key, nonce);
  aead.setAAD(header.subarray(0, pnOffset + pnLength));
  aead.setAuthTag(packet.subarray(packet.length - 16));
  const payload = Buffer.concat([aead.update(packet.subarray(pnOffset + pnLength, packet.length - 16)), aead.final()]);
  return { reserved: (header[0] >> 2) & 3, pnLength, pn, payload };
}

// RFC 9000 §19 Frame Types and Formats, for the frames §12.4 permits in a client's Initial packet: a run of
// PADDING bytes is one entry, and CRYPTO data is kept by offset for the ClientHello.
function initialFrames(payload, crypto) {
  const r = new Reader(payload), frames = [];
  while (!r.done()) {
    const type = varint(r);
    if (type === 0x00) {
      let n = 1;
      while (!r.done() && r.b[r.o] === 0) { r.o++; n++; }
      frames.push({ type: 'PADDING', length: n });
    } else if (type === 0x01) frames.push({ type: 'PING' });
    else if (type === 0x06) {
      const offset = varint(r), length = varint(r);
      crypto.set(offset, r.take(length));
      frames.push({ type: 'CRYPTO', offset, length });
    } else { frames.push({ type: '0x' + type.toString(16), rest: payload.length - r.o }); break; }
  }
  return frames;
}

// The CRYPTO stream from offset 0 while it is contiguous.
function cryptoPrefix(crypto) {
  let out = Buffer.alloc(0);
  for (;;) {
    let next = null;
    for (const [offset, data] of crypto) if (offset <= out.length && offset + data.length > out.length) next = [offset, data];
    if (!next) return out;
    out = Buffer.concat([out, next[1].subarray(out.length - next[0])]);
  }
}

// One datagram's packets (RFC 9000 §12.2 Coalescing Packets, §17.2 Long Header Packets). A version 1 Initial is
// opened; any other packet is recorded by type and length. Returns the connection it belongs to: the one its
// first long-header packet's Destination Connection ID names.
function quicDatagram(d, conns, newConn) {
  const r = new Reader(d), packets = [];
  let conn = null;
  while (!r.done()) {
    const start = r.o, first = r.take(1)[0];
    if (!(first & 0x80)) { packets.push({ type: 'short header', length: d.length - start }); break; }
    const version = r.take(4).readUInt32BE(0);
    const dcid = r.vec8().b, scid = r.vec8().b;
    const type = ['Initial', '0-RTT', 'Handshake', 'Retry'][(first >> 4) & 3];
    conn = conn || conns.get(dcid.toString('hex')) || newConn(dcid);
    if (version !== 1 || type === 'Retry') { packets.push({ type, version: '0x' + version.toString(16), length: d.length - start }); break; }
    const token = type === 'Initial' ? r.take(varint(r)) : null;
    const length = varint(r), pnOffset = r.o - start;
    const packet = r.take(length) && d.subarray(start, r.o);
    const p = { type, dcid_length: dcid.length, scid_length: scid.length, ...(token ? { token_length: token.length } : {}), length };
    if (type === 'Initial') {
      const o = openInitial(packet, pnOffset, conn.keys);
      Object.assign(p, { packet_number: o.pn, pn_length: o.pnLength, reserved_bits: o.reserved,
                         frames: initialFrames(o.payload, conn.crypto) });
    }
    packets.push(p);
  }
  return { conn, datagram: { length: d.length, packets } };
}

// The QUIC endpoint. Per connection it writes each datagram's packets, the client's version 1 Initial packets
// opened with their frames, and the ClientHello its CRYPTO frames carry, whose quic_transport_parameters extension
// is decoded parameter by parameter. It never answers, so a capture is the client's first flight and its
// retransmissions.
function serveQuic(port, out) {
  const conns = new Map();
  const sock = createSocket('udp4');
  sock.on('message', (d) => {
    const newConn = (dcid) => {
      const c = { seq: nextSeq++, quic: { version: '0x00000001', datagrams: [] } };
      Object.defineProperty(c, 'keys', { value: clientInitialKeys(dcid) });
      Object.defineProperty(c, 'crypto', { value: new Map() });
      conns.set(dcid.toString('hex'), c);
      return c;
    };
    const { conn, datagram } = quicDatagram(d, conns, newConn);
    if (!conn) return;
    conn.quic.datagrams.push(datagram);
    const message = cryptoPrefix(conn.crypto);
    if (!conn.client_hello && message.length >= 4 && message.length >= 4 + message.readUIntBE(1, 3)) {
      conn.client_hello = { crypto_length: message.length, ...clientHelloMessage(message) };
    }
    appendFileSync(out, JSON.stringify(conn) + '\n');
  });
  sock.bind(port, '127.0.0.1');
}

function huffmanDecode(buf) {
  const byCode = new Map();
  for (let s = 0; s < 257; s++) byCode.set(HUFFMAN_LENGTHS[s] + ':' + HUFFMAN_CODES[s], s);
  let acc = 0, n = 0, out = '';
  for (const byte of buf) {
    for (let i = 7; i >= 0; i--) {
      acc = acc * 2 + ((byte >> i) & 1); n++;
      const s = byCode.get(n + ':' + acc);
      if (s !== undefined) { if (s === 256) throw new Error('EOS in string'); out += String.fromCharCode(s); acc = 0; n = 0; }
    }
  }
  if (n > 7 || acc !== 2 ** n - 1) throw new Error('bad huffman padding');
  return out;
}

// RFC 7541 §5.1 integer representation with an N-bit prefix.
function hpackInt(r, first, bits) {
  const max = (1 << bits) - 1; let v = first & max;
  if (v < max) return v;
  let m = 0, b;
  do { b = r.u8(); v += (b & 0x7f) * 2 ** m; m += 7; } while (b & 0x80);
  return v;
}

class HpackDecoder {
  constructor() { this.dynamic = []; }
  entry(i) {
    if (i >= 1 && i <= 61) return STATIC_TABLE[i - 1];
    const d = this.dynamic[i - 62]; if (!d) throw new Error('hpack index ' + i); return d;
  }
  str(r) {
    const f = r.u8(); const len = hpackInt(r, f, 7); const raw = r.take(len);
    return (f & 0x80) ? { v: huffmanDecode(raw), huffman: true } : { v: raw.toString('latin1'), huffman: false };
  }
  // RFC 7541 §6: each field with the representation the encoder chose.
  block(buf) {
    const r = new Reader(buf); const fields = [];
    while (!r.done()) {
      const f = r.u8();
      if (f & 0x80) { const [n, v] = this.entry(hpackInt(r, f, 7)); fields.push([n, v, 'indexed']); continue; }
      if ((f & 0xe0) === 0x20) { const size = hpackInt(r, f, 5); fields.push(['', String(size), 'table-size-update']); continue; }
      const incremental = (f & 0xc0) === 0x40;
      const idx = incremental ? hpackInt(r, f, 6) : hpackInt(r, f, 4);
      const kind = incremental ? 'incremental' : (f & 0x10) ? 'never-indexed' : 'without-indexing';
      const name = idx ? { v: this.entry(idx)[0], huffman: null } : this.str(r);
      const value = this.str(r);
      if (incremental) this.dynamic.unshift([name.v, value.v]);
      fields.push([name.v, value.v, kind + (idx ? '/name-indexed' : '') + (value.huffman ? '/huffman' : '')]);
    }
    return fields;
  }
}

const SETTING_NAMES = { 1: 'HEADER_TABLE_SIZE', 2: 'ENABLE_PUSH', 3: 'MAX_CONCURRENT_STREAMS', 4: 'INITIAL_WINDOW_SIZE',
                        5: 'MAX_FRAME_SIZE', 6: 'MAX_HEADER_LIST_SIZE', 8: 'ENABLE_CONNECT_PROTOCOL', 9: 'NO_RFC7540_PRIORITIES' };
const FRAME_NAMES = ['DATA', 'HEADERS', 'PRIORITY', 'RST_STREAM', 'SETTINGS', 'PUSH_PROMISE', 'PING', 'GOAWAY',
                     'WINDOW_UPDATE', 'CONTINUATION'];
const frameHeader = (len, type, flags, stream) => {
  const b = Buffer.alloc(9); b.writeUIntBE(len, 0, 3); b[3] = type; b[4] = flags; b.writeUInt32BE(stream, 5); return b;
};

// The site module's replies, or null for "200 ok" to everything.
let SITE = null;
let QUIC = false;
// Connections over TCP and QUIC share one sequence.
let nextSeq = 0;
const siteReply = (method, authority, path) => (SITE ? SITE.reply({ method, authority, path })
                                                      : { status: 200, headers: [], body: 'ok' });
// RFC 7541 §5.1 integer and §6.2.2 literal header field without indexing, new name, no Huffman coding.
function hpackIntEncode(v, prefixBits, first) {
  const max = (1 << prefixBits) - 1;
  if (v < max) return [first | v];
  const out = [first | max];
  for (v -= max; v >= 128; v >>= 7) out.push((v & 127) | 128);
  out.push(v);
  return out;
}
function hpackLiteral(name, value) {
  const n = Buffer.from(name, 'latin1'), v = Buffer.from(String(value), 'latin1');
  return Buffer.concat([Buffer.from([0x00, ...hpackIntEncode(n.length, 7, 0)]), n, Buffer.from(hpackIntEncode(v.length, 7, 0)), v]);
}
// One reply on `stream`: a HEADERS frame carrying :status and the module's fields, then the body in DATA frames no
// larger than the default SETTINGS_MAX_FRAME_SIZE (RFC 9113 §6.5.2), the last one ending the stream. The body
// is queued on `fc` and sent as the client's flow-control windows allow.
function h2Reply(tls, fc, stream, r) {
  const block = Buffer.concat([hpackLiteral(':status', r.status), ...r.headers.map(([n, v]) => hpackLiteral(n.toLowerCase(), v))]);
  const body = Buffer.from(r.body || '', 'utf8');
  tls.write(Buffer.concat([frameHeader(block.length, 1, body.length ? 4 : 5, stream), block]));
  if (r.close) fc.closeAfter = stream;
  if (body.length) fc.queue.set(stream, { body, sent: 0 });
  pumpH2(tls, fc);
}

// RFC 9113 §6.9.1 The Flow-Control Window: DATA is sent while both the stream's and the connection's send
// windows are positive. A stream's window starts at the client's SETTINGS_INITIAL_WINDOW_SIZE (§6.9.2 Initial
// Flow-Control Window Size), the connection's at 65,535, and the client's WINDOW_UPDATE frames grow them.
function pumpH2(tls, fc) {
  for (const [stream, q] of fc.queue) {
    if (!fc.windows.has(stream)) fc.windows.set(stream, fc.initial);
    while (q.sent < q.body.length) {
      const n = Math.min(16384, q.body.length - q.sent, fc.windows.get(stream), fc.connection);
      if (n <= 0) break;
      const part = q.body.subarray(q.sent, q.sent + n);
      q.sent += n; fc.connection -= n; fc.windows.set(stream, fc.windows.get(stream) - n); fc.connSent += n;
      tls.write(Buffer.concat([frameHeader(n, 0, q.sent === q.body.length ? 1 : 0, stream), part]));
    }
    if (q.sent === q.body.length) fc.queue.delete(stream);
  }
  // A reply that asked to close its connection: once its body is out, RFC 9113 §6.8 GOAWAY naming its stream as
  // the last processed, NO_ERROR, and the connection's end.
  if (fc.closeAfter !== undefined && !fc.queue.has(fc.closeAfter)) {
    const p = Buffer.alloc(8); p.writeUInt32BE(fc.closeAfter, 0);
    tls.end(Buffer.concat([frameHeader(8, 7, 0, 0), p]));
    fc.closeAfter = undefined;
  }
}

function serveH2(tls, conn, flush) {
  const hpack = new HpackDecoder();
  let buf = Buffer.alloc(0), prefaced = false, block = null;
  // The server's send windows, and each stream's reply, which waits for the request's last frame so that a client
  // sending a body is never answered mid-request.
  const fc = { initial: 65535, connection: 65535, connSent: 0, windows: new Map(), queue: new Map(), held: new Map() };
  conn.h2 = { frames: [] };
  tls.write(frameHeader(0, 4, 0, 0));
  tls.on('data', (d) => {
    buf = Buffer.concat([buf, d]);
    if (!prefaced) {
      if (buf.length < 24) return;
      conn.h2.preface = buf.subarray(0, 24).toString('latin1'); buf = buf.subarray(24); prefaced = true;
    }
    while (buf.length >= 9) {
      const len = buf.readUIntBE(0, 3), type = buf[3], flags = buf[4], stream = buf.readUInt32BE(5) & 0x7fffffff;
      if (buf.length < 9 + len) return;
      const p = buf.subarray(9, 9 + len); buf = buf.subarray(9 + len);
      const f = { type: FRAME_NAMES[type] || type, flags, stream };
      if (type === 4) {
        f.settings = [];
        for (let i = 0; i + 6 <= p.length; i += 6) {
          const id = p.readUInt16BE(i), v = p.readUInt32BE(i + 2);
          f.settings.push([SETTING_NAMES[id] || named(id), v]);
          if (id === 4) { for (const [s, w] of fc.windows) fc.windows.set(s, w + v - fc.initial); fc.initial = v; }
        }
        if (!(flags & 1)) tls.write(frameHeader(0, 4, 1, 0));
      } else if (type === 8) {
        // The increment, and how many DATA bytes this server had sent on the stream (on the connection, for
        // stream 0) when it arrived.
        f.increment = p.readUInt32BE(0) & 0x7fffffff;
        if (stream === 0) { f.sent = fc.connSent; fc.connection += f.increment; } else {
          const q = fc.queue.get(stream);
          f.sent = q ? q.sent : null;
          fc.windows.set(stream, (fc.windows.has(stream) ? fc.windows.get(stream) : fc.initial) + f.increment);
        }
      } else if (type === 2) {
        f.priority = { exclusive: !!(p[0] & 0x80), dependency: p.readUInt32BE(0) & 0x7fffffff, weight: p[4] + 1 };
      } else if (type === 1 || type === 9) {
        let o = 0, pad = 0;
        if (type === 1 && (flags & 0x08)) { pad = p[0]; o = 1; }
        if (type === 1 && (flags & 0x20)) {
          f.priority = { exclusive: !!(p[o] & 0x80), dependency: p.readUInt32BE(o) & 0x7fffffff, weight: p[o + 4] + 1 }; o += 5;
        }
        if (type === 1) block = { stream, ends: !!(flags & 0x01), bytes: Buffer.alloc(0) };
        block.bytes = Buffer.concat([block.bytes, p.subarray(o, p.length - pad)]);
        if (flags & 0x04) {
          f.fields = hpack.block(block.bytes);
          const pseudo = Object.fromEntries(f.fields.filter(([n]) => n.startsWith(':')));
          const s = block.stream;
          const r = () => h2Reply(tls, fc, s, siteReply(pseudo[':method'], pseudo[':authority'], pseudo[':path']));
          if (block.ends) r(); else fc.held.set(s, r);
          block = null;
        }
      } else if (type === 0) {
        // RFC 9113 §6.1 DATA: the request body's frame sizes are recorded, and the bytes are returned to the
        // client's windows at once, so the client's sending is paced by its own scheduling alone.
        f.length = len;
        if (len) {
          const wu = Buffer.alloc(4); wu.writeUInt32BE(len);
          tls.write(Buffer.concat([frameHeader(4, 8, 0, 0), wu]));
          if (!(flags & 1)) tls.write(Buffer.concat([frameHeader(4, 8, 0, stream), wu]));
        }
        if (flags & 1) { const h = fc.held.get(stream); fc.held.delete(stream); if (h) h(); }
      } else if (type === 6) {
        if (!(flags & 1)) tls.write(Buffer.concat([frameHeader(8, 6, 1, 0), p]));
      } else if (type === 7) {
        f.error = p.readUInt32BE(4);
      } else if (type === 3) {
        f.error = p.readUInt32BE(0);
      } else {
        f.length = len;
      }
      conn.h2.frames.push(f);
      pumpH2(tls, fc);
      flush();
    }
  });
}

function serveH1(tls, conn, flush) {
  let buf = '';
  conn.h1 = [];
  tls.on('data', (d) => {
    buf += d.toString('latin1');
    let end;
    while ((end = buf.indexOf('\r\n\r\n')) >= 0) {
      const head = buf.slice(0, end).split('\r\n');
      conn.h1.push(head); buf = buf.slice(end + 4);
      const [method, path] = head[0].split(' ');
      const host = (head.find((l) => /^host:/i.test(l)) || '').replace(/^host:\s*/i, '');
      const r = siteReply(method, host, path), body = Buffer.from(r.body || '', 'utf8');
      tls.write(`HTTP/1.1 ${r.status} R\r\n` + r.headers.map(([n, v]) => `${n}: ${v}\r\n`).join('') +
                (r.close ? 'Connection: close\r\n' : '') + `Content-Length: ${body.length}\r\n\r\n`);
      if (r.close) tls.end(body); else tls.write(body);
      flush();
    }
  });
}

// A client that verifies needs the certificate to stay put: `certDir` keeps k.pem and c.pem across runs.
function serve(port, out, certDir) {
  const dir = certDir || mkdtempSync(join(tmpdir(), 'wire-capture-'));
  if (!certDir || !existsSync(join(dir, 'c.pem'))) {
    execFileSync('openssl', ['req', '-x509', '-newkey', 'ec', '-pkeyopt', 'ec_paramgen_curve:P-256', '-nodes', '-days', '30',
                             '-subj', '/CN=wire.test', '-addext', 'subjectAltName=DNS:wire.test',
                             '-keyout', join(dir, 'k.pem'), '-out', join(dir, 'c.pem')], { stdio: 'ignore' });
  }
  const key = readFileSync(join(dir, 'k.pem')), cert = readFileSync(join(dir, 'c.pem'));
  // One context for every connection, so a ticket the server issued on one connection, encrypted under the
  // context's ticket keys, resumes on the next.
  const secureContext = createSecureContext({ key, cert });
  if (!certDir) rmSync(dir, { recursive: true });
  const server = createServer((sock) => {
    const conn = { seq: nextSeq++ };
    let hello = Buffer.alloc(0);
    // Every write to the log rewrites this connection's whole line state as a new line; the reader keeps the last per seq.
    const flush = () => appendFileSync(out, JSON.stringify(conn) + '\n');
    const onData = (d) => {
      hello = Buffer.concat([hello, d]);
      // RFC 8446 §5.1: a handshake message may span records; the hello is complete once its declared length is in.
      let o = 0, got = 0, complete = false;
      while (o + 5 <= hello.length) {
        const len = hello.readUInt16BE(o + 3);
        if (o + 5 + len > hello.length) break;
        o += 5 + len; got += len;
        if (got >= 4 && got >= 4 + hello.readUIntBE(6, 3)) { complete = true; break; }
      }
      if (!complete) return;
      sock.removeListener('data', onData);
      conn.client_hello = parseClientHello(hello.subarray(0, o));
      sock.pause();
      sock.unshift(hello);
      const tls = new TLSSocket(sock, { isServer: true, secureContext, ALPNProtocols: ['h2', 'http/1.1'] });
      tls.on('secure', () => {
        conn.alpn = tls.alpnProtocol; conn.tls_version = tls.getProtocol(); conn.cipher = tls.getCipher().standardName;
        conn.resumed = tls.isSessionReused();
        flush();
        (conn.alpn === 'h2' ? serveH2 : serveH1)(tls, conn, flush);
      });
      tls.on('error', (e) => { conn.error = String(e.message); flush(); });
      flush();
    };
    sock.on('data', onData);
    sock.on('error', () => {});
  });
  server.listen(port, '127.0.0.1');
  if (QUIC) serveQuic(port, out);
}

// The last line written for each connection, in connection order.
function connections(file) {
  const bySeq = new Map();
  for (const l of readFileSync(file, 'utf8').split('\n')) if (l) { const c = JSON.parse(l); bySeq.set(c.seq, c); }
  return [...bySeq.values()].sort((a, b) => a.seq - b.seq);
}

// The facts compared between two captures. Requests compare in arrival order, and each request's connection
// compares with the connection carrying the other side's request of the same ordinal, so a transport fact is
// read from a connection that completed a request on both sides. How many connections a navigation opens is the
// client's pooling: a connection that carries no request (a preconnect) compares only its ClientHello, with the
// other side's nearest one. Chrome permutes ClientHello extensions per connection (BoringSSL's
// SSL_set_permute_extensions), so extensions compare as a set plus the two ends the permutation keeps; random
// fields (GREASE values, the ECH payload, padding, a resumption's PSK) compare by kind. A field's HPACK
// representation depends on the connection's dynamic table, so it compares only where both requests are the
// same ordinal on their connections.
function hello(c) {
  const ch = c.client_hello;
  const kind = { GREASE: {}, '0xfe0d': null, '0x0015': {}, '0x0029': {} };
  const ext = (e) => JSON.stringify(e.type in kind ? (kind[e.type] ? { type: e.type } :
                                                      { type: e.type, ech_type: e.ech_type, kdf: e.kdf, aead: e.aead, enc: e.enc }) : e,
                                    (k, v) => (typeof v === 'string' && /^0x([0-9a-f])a\1a$/.test(v) ? 'GREASE' : v));
  return { legacy_version: ch.legacy_version, session_id: ch.session_id, cipher_suites: ch.cipher_suites,
           compression: ch.compression, extensions: ch.extensions.map(ext).sort(),
           ends: [ch.extensions[0].type, ch.extensions.at(-1).type],
           resumes: ch.extensions.some((e) => e.type === '0x0029') };
}

// Whether a hello resumes a session depends on what the client's earlier connections settled, so a resuming
// hello compares with a fresh one apart from pre_shared_key, which RFC 8446 §4.2.11 Pre-Shared Key Extension
// places last; `resumes` still lists the difference.
function likeForLike(x, y) {
  if (x.resumes === y.resumes) return [x, y];
  const fresh = (t) => ({ ...t, extensions: t.extensions.filter((e) => e !== '{"type":"0x0029"}'), ends: [t.ends[0]] });
  return [fresh(x), fresh(y)];
}

// A request-carrying connection's ClientHello and what its handshake and HTTP/2 preface settled.
function transport(c) {
  const first = c.h2 ? c.h2.frames.findIndex((f) => f.fields) : -1;
  return { ...hello(c), alpn: c.alpn, tls: c.tls_version, cipher: c.cipher,
           h2_preamble: first >= 0 ? JSON.stringify(c.h2.frames.slice(0, first).map(({ sent, ...f }) => f)) : 'h1' };
}

// The keys on which two transport shapes differ; extensions as the entries each side lacks.
function transportDiff(x0, y0) {
  const [x, y] = likeForLike(x0, y0);
  const out = [];
  for (const k of Object.keys(x)) {
    if (k === 'extensions') {
      const sy = new Set(y[k]), sx = new Set(x[k]);
      for (const e of x[k]) if (!sy.has(e)) out.push(`extension only in A ${e}`);
      for (const e of y[k]) if (!sx.has(e)) out.push(`extension only in B ${e}`);
    } else if (JSON.stringify(x[k]) !== JSON.stringify(y[k])) out.push(`${k}: A ${JSON.stringify(x[k])} B ${JSON.stringify(y[k])}`);
  }
  return out;
}

function requests(cs) {
  const out = [];
  for (const c of cs) {
    let n = 0;
    if (c.h2) for (const f of c.h2.frames) if (f.fields) out.push({ conn: c, ordinal: n++, priority: f.priority, flags: f.flags, fields: f.fields });
    if (c.h1) for (const lines of c.h1) out.push({ conn: c, ordinal: n++, lines });
  }
  return out;
}

function compare(a, b) {
  const [CA, CB] = [connections(a), connections(b)].map((cs) => cs.filter((c) => c.client_hello));
  const diffs = [];
  const seen = new Set();
  // A difference is listed once, under the first heading that finds it.
  const note = (heading, d) => { if (!seen.has(d)) { seen.add(d); diffs.push(`${heading}: ${d}`); } };
  const [RA, RB] = [requests(CA), requests(CB)];
  for (let i = 0; i < Math.min(RA.length, RB.length); i++)
    for (const d of transportDiff(transport(RA[i].conn), transport(RB[i].conn))) note('transport', d);
  // A connection with no request on one side is matched to the other side's nearest ClientHello, of any
  // connection; a hello both sides share lists nothing.
  const carries = new Set([...RA, ...RB].map((r) => r.conn));
  for (const [from, to, swap] of [[CA, CB, false], [CB, CA, true]]) {
    for (const c of from.filter((x) => !carries.has(x))) {
      const near = to.map((u) => (swap ? transportDiff(hello(u), hello(c)) : transportDiff(hello(c), hello(u))))
        .sort((p, q) => p.length - q.length)[0];
      for (const d of near || ['no connection on the other side']) note('hello without a request', d);
    }
  }
  const order = (cs) => new Set(cs.map((c) => c.client_hello.extensions.map((e) => e.type).join())).size > 1;
  if (CA.length > 1 && CB.length > 1 && order(CA) !== order(CB)) diffs.push(`extension order permuted: A ${order(CA)} B ${order(CB)}`);
  for (let i = 0; i < Math.max(RA.length, RB.length); i++) {
    const x = RA[i], y = RB[i];
    if (!x || !y) { diffs.push(`request ${i}: only in ${x ? 'A' : 'B'} ${JSON.stringify({ ...(x || y), conn: undefined })}`); continue; }
    if (x.lines || y.lines) { if (JSON.stringify(x.lines) !== JSON.stringify(y.lines)) diffs.push(`request ${i}: A ${JSON.stringify(x.lines)} B ${JSON.stringify(y.lines)}`); continue; }
    const same = x.ordinal === y.ordinal;
    const f = (r) => r.fields.map(([n, v, rep]) => (same ? [n, v, rep] : [n, v]));
    if (JSON.stringify(x.priority) !== JSON.stringify(y.priority)) diffs.push(`request ${i} priority: A ${JSON.stringify(x.priority)} B ${JSON.stringify(y.priority)}`);
    if (x.flags !== y.flags) diffs.push(`request ${i} flags: A ${x.flags} B ${y.flags}`);
    const [FA, FB] = [f(x), f(y)];
    for (let k = 0; k < Math.max(FA.length, FB.length); k++) {
      if (JSON.stringify(FA[k]) !== JSON.stringify(FB[k])) diffs.push(`request ${i} field ${k}: A ${JSON.stringify(FA[k])} B ${JSON.stringify(FB[k])}`);
    }
  }
  diffs.push(`connections: A ${CA.length} (${CA.filter((c) => !carries.has(c)).length} without a request) ` +
             `B ${CB.length} (${CB.filter((c) => !carries.has(c)).length} without a request); ` +
             `requests: A ${RA.length} B ${RB.length}`);
  return diffs;
}

// The ClientHellos alone, for a stack that sends hellos and no request: each hello of B against the nearest of
// A's, and whether each side permutes its extension order across connections.
function compareHellos(a, b) {
  const [CA, CB] = [connections(a), connections(b)].map((cs) => cs.filter((c) => c.client_hello));
  const diffs = [];
  const seen = new Set();
  for (const c of CB) {
    const near = CA.map((u) => transportDiff(hello(u), hello(c))).sort((p, q) => p.length - q.length)[0];
    for (const d of near || ['no hello on the other side']) if (!seen.has(d)) { seen.add(d); diffs.push(`hello: ${d}`); }
  }
  const order = (cs) => new Set(cs.map((c) => c.client_hello.extensions.map((e) => e.type).join())).size > 1;
  if (CA.length > 1 && CB.length > 1 && order(CA) !== order(CB)) diffs.push(`extension order permuted: A ${order(CA)} B ${order(CB)}`);
  diffs.push(`hellos: A ${CA.length} B ${CB.length}`);
  return diffs;
}

// Real Chrome's navigation to the endpoint: a fresh profile, headed (headless Chrome sends a different user-agent),
// under Xvfb on Linux and on the session's own display elsewhere; wire.test mapped to loopback so the hello
// carries SNI, and the certificate error ignored. Chrome for Testing is built with FIELDTRIAL_TESTING_ENABLED and
// so runs testing/variations/fieldtrial_testing_config.json's experiments, which a person's Chrome does not run
// by default; --disable-field-trial-config leaves every feature at its default state. Chrome is stopped with its process tree once its requests have
// had time to arrive: through the process group it was started in, or on Windows, which has none, by taskkill.
// The managed policies a Linux Chrome binary reads, printed to stderr with each capture: a policy file there
// changes the wire (EncryptedClientHelloEnabled false drops ECH GREASE from every ClientHello, AuthSchemes
// changes the schemes a 401 can answer with), so a reading names what its Chrome ran under. The directory is the
// kPolicyPath the binary's branding compiled in (components/policy/core/common/policy_paths.cc: Google Chrome,
// Chrome for Testing or Chromium).
function reportManagedPolicies(chrome) {
  if (process.platform !== 'linux') return;
  const binary = readFileSync(chrome);
  const dirs = ['/etc/opt/chrome_for_testing/policies', '/etc/opt/chrome/policies', '/etc/chromium/policies']
    .filter((d) => binary.includes(d));
  if (dirs.length !== 1) throw new Error(`${chrome} names ${dirs.length} known policy directories: ${dirs}`);
  const managed = join(dirs[0], 'managed');
  const files = existsSync(managed) ? readdirSync(managed).filter((f) => f.endsWith('.json')).sort() : [];
  console.error(`[wire_capture] Chrome's managed policies (${managed}): ${files.length ? '' : 'none'}`);
  for (const f of files) console.error(`[wire_capture]   ${f}: ${readFileSync(join(managed, f), 'utf8').trim().slice(0, 300)}`);
}

async function captureChrome(chrome, out, port) {
  const { spawn, spawnSync } = await import('node:child_process');
  reportManagedPolicies(chrome);
  serve(port, out);
  const hosts = SITE ? SITE.hosts : ['wire.test'];
  const profile = mkdtempSync(join(tmpdir(), 'wire-capture-profile-'));
  const argv = [`--user-data-dir=${profile}`, '--no-sandbox', '--no-first-run', '--disable-field-trial-config',
                '--no-default-browser-check', '--no-proxy-server', '--disable-background-networking',
                '--disable-component-update', '--disable-sync', '--ignore-certificate-errors',
                '--host-resolver-rules=' + hosts.map((h) => `MAP ${h} 127.0.0.1`).join(','),
                ...(QUIC ? ['--enable-quic', '--origin-to-force-quic-on=' + hosts.map((h) => `${h}:${port}`).join(',')] : []),
                `https://${hosts[0]}:${port}${SITE ? SITE.start : '/'}`];
  const windows = process.platform === 'win32';
  const child = process.platform === 'linux'
    ? spawn('xvfb-run', ['-a', chrome, ...argv], { detached: true, stdio: 'ignore' })
    : spawn(chrome, argv, { detached: !windows, stdio: 'ignore' });
  const exited = new Promise((r) => child.on('exit', r));
  await new Promise((r) => setTimeout(r, SITE ? SITE.wait : 8000));
  if (windows) {
    const k = spawnSync('taskkill', ['/PID', String(child.pid), '/T', '/F'], { encoding: 'utf8' });
    if (k.status !== 0) throw new Error('taskkill of Chrome ' + child.pid + ' failed: ' + k.stdout + k.stderr);
    await exited;
  } else {
    process.kill(-child.pid, 'SIGTERM');
    await exited;
    // The group outlives its leader while Chrome's own processes exit; the profile is removed once none is left.
    const alive = () => { try { process.kill(-child.pid, 0); return true; } catch { return false; } };
    while (alive()) await new Promise((r) => setTimeout(r, 200));
  }
  // Windows releases a killed process's files shortly after it ends.
  rmSync(profile, { recursive: true, force: true, maxRetries: 10, retryDelay: 500 });
  process.exit(0);
}

const argv = process.argv.slice(2);
const siteAt = argv.indexOf('--site');
if (siteAt >= 0) SITE = await import(pathToFileURL(resolve(argv.splice(siteAt, 2)[1])).href);
const quicAt = argv.indexOf('--quic');
if (quicAt >= 0) { argv.splice(quicAt, 1); QUIC = true; }
if (argv[0] === '--compare' || argv[0] === '--compare-hellos') {
  const d = (argv[0] === '--compare' ? compare : compareHellos)(argv[1], argv[2]);
  for (const l of d) console.log(l);
  console.log(`${d.length - 1} differences`);
} else if (argv[0] === '--chrome') {
  await captureChrome(argv[1], argv[2], Number(argv[3]));
} else {
  serve(Number(argv[0]), argv[1], argv[2]);
}
