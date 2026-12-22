/* The BYOB minimum document: Streams §4.5.3 Constructor, methods, and properties' read(view, options) over an unknown
   `min`. Step 4's TypeError, step 5.1's RangeError and the read that passes both are three worlds. The minimum's
   example is within the view's length and the stream holds that many bytes, so the third world settles.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_BYOBMIN_H
#define ENGINE_HOST_FIXTURE_BYOBMIN_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_BYOBMIN[] =
    "<!doctype html><html>"
    "<body>"
    "<script>"
    " try {"
    "  var bsSt = new ReadableStream({ type: 'bytes',"
    "    start: function (bsC) { bsC.enqueue(new Uint8Array([1, 2, 3, 4, 5, 6, 7, 8])); } });"
    "  var bsRd = bsSt.getReader({ mode: 'byob' });"
    "  var bsMin = (screen.width & 7) + 1;"
    "  fetch('/api/bsreach?d=ok');"
    "  bsRd.read(new Uint8Array(8), { min: bsMin }).then("
    "   function (bsR) { fetch('/api/bsmin?w=read'); fetch('/api/bsdone?d=' + bsR.done); },"
    "   function (bsE) { fetch('/api/bsmin?w=' + bsE.name); });"
    " } catch (bsX) { fetch('/api/bsreach?d=no&n=' + bsX.name); }"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
