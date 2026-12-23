/* `document.referrer` of the documents a page makes, the values from Chrome 159.0.8154.112 on the same page: the one the
   request had for a frame that was fetched, none under `no-referrer`, the container's origin for a srcdoc document, the
   creator's URL for an initial about:blank and none for the about:blank a navigation shows, or for a parser's document. */
#ifndef ENGINE_HOST_FIXTURE_DOCREFERRER_H
#define ENGINE_HOST_FIXTURE_DOCREFERRER_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_DOCREFERRER[] =
    "<!doctype html><html><head></head><body>\n"
    "<iframe id=drF src='/dr-frame.html'></iframe><iframe id=drN referrerpolicy=no-referrer src='/dr-none.html'></iframe>\n"
    "<iframe id=drS srcdoc='<p>s'></iframe><iframe id=drA src='about:blank#a'></iframe><iframe id=drB></iframe>\n"
    "<script>\n"
    "var drOwn = drB.contentDocument.referrer === document.URL;\n"
    "window.addEventListener('load', function () {\n"
    "  var said = function (r) { return r === '' ? 'none' : r === origin + '/' ? 'origin' : 'other'; };\n"
    "  var of = function (f) { return said(f.contentDocument.referrer); };\n"
    "  fetch('/api/dr-done?frame=' + of(drF) + '&none=' + of(drN) + '&srcdoc=' + of(drS) + '&about=' + of(drA) + '&blank=' + drOwn\n"
    "        + '&parsed=' + said(new DOMParser().parseFromString('', 'text/html').referrer));\n"
    "});\n"
    "</script>\n"
    TF_CANVAS_INK
    "</body></html>";

#endif
