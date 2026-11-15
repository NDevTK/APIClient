/* THE ACTS-AGAIN DOCUMENT: two buttons whose click listeners send a different request on a later click. `agBtn`'s
   listener reads a flag a timer task sets, so a click after that task reaches `/api/ag/after` and a click before
   it reaches `/api/ag/before`. `agSelfBtn`'s listener counts its calls and the page clicks that button itself
   once at load (HTMLElement's click()), so the person's click is the listener's second call and the only one that
   reaches `/api/ag/person`. Each request is learned only if a person's click is offered at a task boundary after
   page state changed, including on a listener the page has already called.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_ACTSAGAIN_H
#define ENGINE_HOST_FIXTURE_ACTSAGAIN_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_ACTSAGAIN[] =
    "<!doctype html><html><body>"
    "<button id='agBtn'>go</button><button id='agSelfBtn'>self</button>"
    "<script>"
    "var agLater = false;"
    "document.getElementById('agBtn').addEventListener('click', function agClick() {"
    "  fetch(agLater ? '/api/ag/after' : '/api/ag/before');"
    "});"
    "setTimeout(function () { agLater = true; }, 500);"
    "var agSelfN = 0;"
    "document.getElementById('agSelfBtn').addEventListener('click', function agSelf() {"
    "  agSelfN++;"
    "  fetch(agSelfN === 1 ? '/api/ag/page' : '/api/ag/person');"
    "});"
    "document.getElementById('agSelfBtn').click();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
