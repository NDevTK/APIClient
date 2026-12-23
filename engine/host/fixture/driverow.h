/* The drive-row document: a script of 600 functions the page never calls, beside a chain of timers that ends in the
   page's own request. The drives of the uncalled functions stand as one row until the order picks them, so the page's
   own run reaches its request without waiting for them and at no instant do more than a few drives stand unrun. One of
   test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines
   before including it. */
#ifndef ENGINE_HOST_FIXTURE_DRIVEROW_H
#define ENGINE_HOST_FIXTURE_DRIVEROW_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_DRIVEROW[] =
    "<!doctype html><html><body><script>"
    "var drText = '', drEl = document.createElement('script');"
    "for (var i = 0; i < 600; i++) drText += 'function drF' + i + '() { fetch(\"/api/driverow/f?i=' + i + '\"); }\\n';"
    "drEl.textContent = drText;"
    "document.body.appendChild(drEl);"
    "(function tick(n) { if (n) setTimeout(function () { tick(n - 1); }, 0); else fetch('/api/driverow/own'); })(6);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
