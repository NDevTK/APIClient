/* THE XHR-REDIRECT DOCUMENT: what an XMLHttpRequest reads of a redirected reply, and of a document in a legacy
   encoding. The chunk at /chunk/xrchunk.js redirects to /moved/deep/xrchunk.js#f (test_forced.c's TF_SERVED), so
   `responseURL` (XHR §3.6.1 The responseURL getter) is that address without its fragment, and the chunk's own
   relative import resolves there. The second request's document is windows-1252, which §3.6.6 Response body parses with that encoding and
   states as `characterSet`. Every value is Chrome 159.0.8154.112's.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_XHRREDIRECT_H
#define ENGINE_HOST_FIXTURE_XHRREDIRECT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_XHRREDIRECT[] =
    "<!doctype html><html><body>"
    "<script>"
    "function xrDep(v) { fetch('/api/xr-dep?v=' + v); }"
    "var xrA = new XMLHttpRequest(); xrA.open('GET', '/chunk/xrchunk.js');"
    "xrA.onload = function () { fetch('/api/xr-url?u=' + encodeURIComponent(xrA.responseURL)); };"
    "xrA.send();"
    "var xrD = new XMLHttpRequest(); xrD.open('GET', '/files/xr1252.html'); xrD.responseType = 'document';"
    "xrD.onload = function () {"
    " var d = xrD.response;"
    " fetch('/api/xr-doc?c=' + d.characterSet + '&n=' + d.body.textContent.length);"
    "};"
    "xrD.send();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
