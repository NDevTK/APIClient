/* An unknown nonce under a policy that admits a style sheet by its nonce alone (CSP §6.7.2.3 "Does nonce match source
   list?"). Two links are given one, by the IDL attribute and by the content attribute: in the world where it is the
   policy's the sheet loads, and in the other its request is refused, which is the link's `error`. Chrome
   159.0.8154.112 answers `load` for both at `#abc` and `error` elsewhere. One of test_forced.c's exploring documents
   (its TF_DOCS table); it ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_NONCEASK_H
#define ENGINE_HOST_FIXTURE_NONCEASK_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_NONCEASK[] =
    "<!doctype html><html><head>"
    "<meta http-equiv=Content-Security-Policy content=\"style-src 'nonce-abc'\">"
    "<script>"
    "function naLink(p, set) { var l = document.createElement('link'); l.rel = 'stylesheet'; set(l);"
    "  l.onload = l.onerror = function (e) { fetch('/api/nonceask-' + p + '?e=' + e.type); };"
    "  l.href = '/sheet/ls1.css'; document.head.appendChild(l); }"
    "var nau = location.hash.slice(1);"
    "naLink('idl', function (l) { l.nonce = nau; });"
    "naLink('attr', function (l) { l.setAttribute('nonce', nau); });"
    "</script></head><body>"
    TF_CANVAS_INK
    "</body></html>";

#endif
