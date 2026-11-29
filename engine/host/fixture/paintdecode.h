/* The paint decode document: an `img` showing a 480x480 24-bit BMP of 691,254 bytes, built by the page and loaded
   from a blob URL, painted by two frames. Update the rendering step 22 lays its mark before its first decode and
   decodes it one rest unit at a time (solver/rest_unit.h's REST_UNIT_IMAGE_DECODE_BYTES) before the frame
   finishes, so the paint rests inside the decode (`_layoutPaintDecodeRests`) and each unit is charged as it runs
   (`twImageDecodeSpans`, `twImageDecodeBytes`); at core/timing/thread_work.h's rate the decode is more than one
   ENGINE_QUANTUM_WORK of work. The second frame reads the frame the first decoded, so it spends no unit. The
   witness fetch runs from a task queued after the second frame's callbacks.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_PAINTDECODE_H
#define ENGINE_HOST_FIXTURE_PAINTDECODE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_PAINTDECODE[] =
    "<!doctype html><html><body>"
    "<script>"
    "var W = 480, H = 480, n = 54 + W * H * 3, b = new Uint8Array(n), v = new DataView(b.buffer);"
    "b[0] = 66; b[1] = 77; v.setUint32(2, n, true); v.setUint32(10, 54, true); v.setUint32(14, 40, true);"
    "v.setInt32(18, W, true); v.setInt32(22, H, true); v.setUint16(26, 1, true); v.setUint16(28, 24, true);"
    "v.setUint32(34, W * H * 3, true); b.fill(128, 54);"
    "var im = document.createElement('img');"
    "im.onload = function () {"
    "  requestAnimationFrame(function () { requestAnimationFrame(function () {"
    "    setTimeout(function () { fetch('/api/paintdecode?w=' + im.naturalWidth); }, 0);"
    "  }); });"
    "};"
    "im.src = URL.createObjectURL(new Blob([b], { type: 'image/bmp' }));"
    "document.body.appendChild(im);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
