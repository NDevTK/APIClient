/* Form submissions scheduled into navigables, which Chrome keys on the target navigable where HTML §4.10.22.3 keys a
   planned navigation on the form. In one task: two forms submit into frame `fa`; one form submits into `fb`, then,
   with its action and target changed, into `fc`; a form submits into `fd` and the parent then assigns `fd`'s
   location. Chrome for Testing 155.0.8059.84, headless: `fa` loads only the second form's /fs1/b, `fb` and `fc`
   load /fs2/c and /fs2/d, and `fd` loads /fs3/loc and never /fs3/e. One of test_forced.c's exploring documents
   (its TF_DOCS table); it ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_FORMSCHED_H
#define ENGINE_HOST_FIXTURE_FORMSCHED_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_FORMSCHED[] =
    "<!doctype html><html><body>"
    "<form id='f1' action='/fs1/a' target='fa'><input name='q' value='1'></form>"
    "<form id='f2' action='/fs1/b' target='fa'><input name='q' value='2'></form>"
    "<form id='f3' action='/fs2/c' target='fb'><input name='q' value='3'></form>"
    "<form id='f4' action='/fs3/e' target='fd'><input name='q' value='4'></form>"
    "<iframe name='fa'></iframe><iframe name='fb'></iframe><iframe name='fc'></iframe><iframe name='fd' id='fd'>"
    "</iframe>"
    "<script>"
    "setTimeout(function () {"
    "  document.getElementById('f1').submit();"
    "  document.getElementById('f2').submit();"
    "  var f3 = document.getElementById('f3');"
    "  f3.submit();"
    "  f3.action = '/fs2/d';"
    "  f3.target = 'fc';"
    "  f3.submit();"
    "  document.getElementById('f4').submit();"
    "  document.getElementById('fd').contentWindow.location.href = '/fs3/loc';"
    "  setTimeout(function () { fetch('/api/fs-done'); }, 200);"
    "}, 0);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
