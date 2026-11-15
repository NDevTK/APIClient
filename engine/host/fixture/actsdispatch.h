/* THE ACTS-DISPATCH DOCUMENT: a person's click is DOM §2.9's dispatch of one event along its path, so the capture
   listener the document registers runs before each button's own listener in the same dispatch. It records that
   it ran, so `adBtn`'s listener reaches `/api/ad/ordered` and never `/api/ad/alone`; and it stops propagation of
   a click whose target is `adStop`, whose listener therefore never runs a person's click and never reaches
   `/api/ad/stopped`. An act that calls one listener alone reaches the two requests no click reaches.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_ACTSDISPATCH_H
#define ENGINE_HOST_FIXTURE_ACTSDISPATCH_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_ACTSDISPATCH[] =
    "<!doctype html><html><body>"
    "<button id='adBtn'>go</button><button id='adStop'>stop</button>"
    "<script>"
    "var adSeen = false;"
    "document.addEventListener('click', function adCapture(e) {"
    "  adSeen = true;"
    "  if (e.target.id === 'adStop') e.stopPropagation();"
    "}, true);"
    "document.getElementById('adBtn').addEventListener('click', function adClick() {"
    "  fetch(adSeen ? '/api/ad/ordered' : '/api/ad/alone');"
    "});"
    "document.getElementById('adStop').addEventListener('click', function adStopped() {"
    "  fetch('/api/ad/stopped');"
    "});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
