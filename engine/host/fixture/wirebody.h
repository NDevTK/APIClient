/* The wire-body document: a reply's user is sent back in the encodings solver/body_wire.h reads, by two encoders: one that
   collects bytes and TextEncoder's chunks and joins them, as @protobuf-ts/runtime's BinaryWriter does, and one that writes
   each UTF-8 unit into one buffer it sized first, as protobuf.js's Writer does. One of test_forced.c's exploring
   documents. It ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_WIREBODY_H
#define ENGINE_HOST_FIXTURE_WIREBODY_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_WIREBODY[] =
    "<!doctype html><html><body><script>"
    "class Chunks {"
    "  constructor() { this.chunks = []; this.buf = []; this.stack = []; }"
    "  finish() { this.chunks.push(new Uint8Array(this.buf)); let n = 0;"
    "    for (const c of this.chunks) n += c.length;"
    "    const out = new Uint8Array(n); let at = 0;"
    "    for (const c of this.chunks) { out.set(c, at); at += c.length; }"
    "    this.chunks = []; return out; }"
    "  raw(c) { if (this.buf.length) { this.chunks.push(new Uint8Array(this.buf)); this.buf = []; }"
    "    this.chunks.push(c); return this; }"
    "  uint32(v) { while (v > 127) { this.buf.push(v & 127 | 128); v = v >>> 7; } this.buf.push(v); return this; }"
    "  tag(no, type) { return this.uint32((no << 3 | type) >>> 0); }"
    "  bytes(b) { this.uint32(b.byteLength); return this.raw(b); }"
    "  string(s) { return this.bytes(new TextEncoder().encode(s)); }"
    "  fork() { this.stack.push({ chunks: this.chunks, buf: this.buf }); this.chunks = []; this.buf = []; return this; }"
    "  join() { const c = this.finish(), p = this.stack.pop(); this.chunks = p.chunks; this.buf = p.buf;"
    "    return this.bytes(c); }"
    "}"
    "class Sized {"
    "  constructor() { this.ops = []; this.len = 0; }"
    "  op(fn, len, val) { this.ops.push([fn, val]); this.len += len; return this; }"
    "  uint32(v) { v = v >>> 0; const len = v < 128 ? 1 : v < 16384 ? 2 : v < 2097152 ? 3 : 4;"
    "    return this.op(function (v, b, at) { while (v > 127) { b[at++] = v & 127 | 128; v >>>= 7; } b[at++] = v; return at; },"
    "                   len, v); }"
    "  string(s) { return this.uint32(s.length).op(function (s, b, at) {"
    "      for (let i = 0; i < s.length; i++) b[at++] = s.charCodeAt(i); return at; }, s.length, s); }"
    "  finish() { const b = new Uint8Array(this.len); let at = 0;"
    "    for (const o of this.ops) at = o[0](o[1], b, at); return b; }"
    "}"
    "function user(w, u) {"
    "  w.tag(1, 0).uint32(u.id); w.tag(2, 2).string(u.name);"
    "  w.tag(3, 2).fork(); w.tag(1, 2).string('a plain word'); w.tag(2, 0).uint32(7); w.join();"
    "  w.tag(4, 2).fork().uint32(1).uint32(300).uint32(3).join();"
    "  w.tag(5, 5).raw(new Uint8Array([0, 0, 128, 63]));"
    "  return w.finish(); }"
    "function framed(b) { const f = new Uint8Array(5 + b.length); new DataView(f.buffer).setUint32(1, b.length); f.set(b, 5);"
    "  return f; }"
    "function post(url, type, body) { return fetch(url, { method: 'POST', headers: { 'content-type': type }, body: body }); }"
    "fetch('/api/wire-me').then(function (r) { return r.json(); }).then(function (me) {"
    "  post('/wire.Users/Set', 'application/grpc-web+proto', framed(user(new Chunks(), me.user)));"
    "  post('/wire/message', 'application/x-protobuf',"
    "       new Sized().uint32(8).uint32(me.user.id).uint32(18).string(me.user.name).finish());"
    "  post('/wire/untyped', 'application/octet-stream',"
    "       new Sized().uint32(18).string(me.user.name).finish());"
    "  post('/wire/jspb', 'application/json+protobuf', JSON.stringify([me.user.id, ['fixed', me.user.name]]));"
    "});"
    "post('/wire/text', 'application/grpc-web-text', btoa('\\0\\0\\0\\0\\x04\\x0a\\x02hi'));"
    "post('/wire/fixed', 'application/x-protobuf', user(new Chunks(), { id: 150, name: 'bo l' }));"
    "post('/wire/sized', 'application/x-protobuf', new Sized().uint32(8).uint32(300).uint32(18).string('bo l').finish());"
    "post('/wire/cut', 'application/x-protobuf', new Uint8Array([10, 5, 104, 105]));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
