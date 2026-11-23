/* The typed-array bytes document: element storage is an ArrayBuffer's bytes, captured per flow by the buffer's
   byte entry, and read as ECMAScript §10.4.5.2 [[GetOwnProperty]] ( propertyKey )'s element descriptor.
   The baselines are minted before the first fork, so both `cfg.admin` arms share them. Each arm writes the
   shared bytes through different writers ([[Set]] and DataView in one; TypedArray.prototype.set,
   Atomics.store, crypto.getRandomValues, ArrayBuffer.prototype.slice into what @@species answers and
   putImageData into a canvas bitmap in the other). The first arm also resizes a resizable buffer and the
   second detaches one. Each reads all of them back in a timer task, so the sibling's script can run between
   one arm's writes and its read, and a write that leaked across shows as a mixed value. The for-in walk and the read at an attacker-chosen key
   read typed-array elements through the slot read.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_TABYTES_H
#define ENGINE_HOST_FIXTURE_TABYTES_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_TABYTES[] =
    "<!doctype html><html><body>"
    "<script>"
    "var cfg = { admin: state.admin };"
    "var tbBytes = new Uint8Array([10, 20, 30, 40]), tbDv = new DataView(tbBytes.buffer);"
    "var tbRz = new ArrayBuffer(2, { maxByteLength: 8 }), tbRzView = new Uint8Array(tbRz); tbRzView[0] = 5;"
    "var tbDet = new ArrayBuffer(3), tbLut = new Uint8Array([7, 8]), tbRand = new Uint8Array(8);"
    "var tbSp = new ArrayBuffer(2), tbSrc = new Uint8Array([3, 4]).buffer;"
    "tbSrc.constructor = { [Symbol.species]: function () { return tbSp; } };"
    "var tbCv = document.createElement('canvas'); tbCv.width = 1; tbCv.height = 1;"
    "var tbCx = tbCv.getContext('2d'), tbId = new ImageData(1, 1); tbId.data[0] = 200; tbId.data[3] = 255;"
    "var tbKeys = ''; for (var tbK in tbLut) tbKeys += tbK;"
    "fetch('/api/tb-forin?v=' + tbKeys);"
    "</script>"
    "<script>"
    "if (cfg.admin) { tbBytes[1] = 21; tbDv.setUint8(3, 41); tbRz.resize(4); tbRzView[3] = 9; }"
    "else { tbBytes.set([31], 2); Atomics.store(tbBytes, 0, 11); tbDet.transfer();"
    "  crypto.getRandomValues(tbRand); tbSrc.slice(0, 2); tbCx.putImageData(tbId, 0, 0);"
    "  var tbHit = tbLut[location.hash.slice(1)];"
    "  fetch('/api/tb-lut?v=' + (tbHit === undefined ? 'none' : tbHit)); }"
    "setTimeout(function () {"
    "fetch('/api/tb-fork?v=' + tbBytes.join('.') + '-' + tbRzView.join('.') + '-' + tbDet.byteLength"
    "  + '-' + (tbRand.some(function (b) { return b; }) ? 'r' : 'z') + '-' + new Uint8Array(tbSp).join('.')"
    "  + '-' + tbCx.getImageData(0, 0, 1, 1).data[0]); }, 0);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
