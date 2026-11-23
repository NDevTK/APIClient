/* The typed-array bytes document: element storage is an ArrayBuffer's bytes, captured per flow by the buffer's
   byte entry, and read as ECMAScript §10.4.5.2 [[GetOwnProperty]] ( propertyKey )'s element descriptor.
   The baselines are minted before the first fork, so both `cfg.admin` arms share them. Each arm reads them
   (tb-pre), then writes all of them through every writer with its own values ([[Set]], DataView,
   TypedArray.prototype.set, Atomics.store, a resize and a write into the new tail, a detach,
   crypto.getRandomValues, ArrayBuffer.prototype.slice into what @@species answers, putImageData into a canvas
   bitmap), then reads them again (tb-fork). Whichever arm runs second reads the baseline in tb-pre only if
   every one of those writes was captured. The for-in walk and the read at an attacker-chosen key read
   typed-array elements through the slot read.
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
    "var tbSp = new ArrayBuffer(2), tbSpecies = { [Symbol.species]: function () { return tbSp; } };"
    "var tbSrc = [null, new Uint8Array([3, 4]).buffer, new Uint8Array([5, 6]).buffer];"
    "tbSrc[1].constructor = tbSpecies; tbSrc[2].constructor = tbSpecies;"
    "var tbCv = document.createElement('canvas'); tbCv.width = 1; tbCv.height = 1;"
    "var tbCx = tbCv.getContext('2d'), tbId = [null, new ImageData(1, 1), new ImageData(1, 1)];"
    "tbId[1].data[0] = 101; tbId[1].data[3] = 255; tbId[2].data[0] = 102; tbId[2].data[3] = 255;"
    "function tbRead() {"
    "  return tbBytes.join('.') + '-' + tbRzView.join('.') + '-' + tbDet.byteLength"
    "    + '-' + (tbRand.some(function (b) { return b; }) ? 'r' : 'z') + '-' + new Uint8Array(tbSp).join('.')"
    "    + '-' + tbCx.getImageData(0, 0, 1, 1).data[0]; }"
    "function tbWrite(k) {"
    "  tbBytes[0] = k; tbDv.setUint8(1, 10 + k); tbBytes.set([20 + k], 2); Atomics.store(tbBytes, 3, 30 + k);"
    "  tbRz.resize(2 + k); tbRzView[1 + k] = k; tbDet.transfer(); crypto.getRandomValues(tbRand);"
    "  tbSrc[k].slice(0, 2); tbCx.putImageData(tbId[k], 0, 0); }"
    "var tbKeys = ''; for (var tbK in tbLut) tbKeys += tbK;"
    "fetch('/api/tb-forin?v=' + tbKeys);"
    "</script>"
    "<script>"
    "var tbArm = cfg.admin ? 1 : 2;"
    "fetch('/api/tb-pre?v=' + tbRead());"
    "tbWrite(tbArm);"
    "if (tbArm === 2) { var tbHit = tbLut[location.hash.slice(1)];"
    "  fetch('/api/tb-lut?v=' + (tbHit === undefined ? 'none' : tbHit)); }"
    "fetch('/api/tb-fork?v=' + tbRead());"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
