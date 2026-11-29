/* The step-domain document. One of test_forced.c's exploring documents (its TF_DOCS table). One unknown value (a
   prefix of Date.now()'s decimal digits, `1` from 2001 until 2286) is stepped up by two number controls whose
   allowed value steps differ. HTML §4.10.5.4 stepUp(n) steps from the step base to the next aligned value, so
   with step 2 the value becomes `2` and with step 3 `3`: two values. Both are asked one question, `=== '2'`, so
   the observed run reports `St`. It ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_STEPDOMAIN_H
#define ENGINE_HOST_FIXTURE_STEPDOMAIN_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_STEPDOMAIN[] =
    "<!doctype html><html><body>"
    "<script>"
    "(function () {"
    "  var t = String(Date.now()).slice(0, 1);"
    "  var a = document.createElement('input'), b = document.createElement('input');"
    "  a.type = 'number'; a.step = '2'; a.value = t; a.stepUp();"
    "  b.type = 'number'; b.step = '3'; b.value = t; b.stepUp();"
    "  fetch('/api/stepdq?v=' + (a.value === '2' ? 'S' : 's') + (b.value === '2' ? 'T' : 't'));"
    "})();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
