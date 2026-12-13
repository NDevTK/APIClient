/* Form submissions scheduled into navigables, which Chrome keys on the target navigable where HTML §4.10.22.3 keys a
   planned navigation on the form. In one task: two forms submit into frame `fa`; one form submits into `fb`, then,
   with its action and target changed, into `fc`; a form submits into `fd` and the parent then assigns `fd`'s
   location. Each frame's `load` after that records its path, and the fourth reports them. Chrome for Testing
   155.0.8059.84, headless: fa=/fs1/b, fb=/fs2/c, fc=/fs2/d and fd=/fs3/loc, one load each. One of test_forced.c's
   exploring documents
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
    "<script>var fsL = [], fsArmed = false;"
    "function fsLoad(f) {"
    "  if (!fsArmed) return;"
    "  var l = f.contentWindow.location;"
    "  fsL.push(f.name + '=' + l.pathname);"
    "  if (fsL.length === 4) setTimeout(function () { fetch('/api/fs-done?frames=' + fsL.sort().join(',')); }, 100);"
    "}</script>"
    "<iframe name='fa' onload='fsLoad(this)'></iframe><iframe name='fb' onload='fsLoad(this)'></iframe>"
    "<iframe name='fc' onload='fsLoad(this)'></iframe><iframe name='fd' id='fd' onload='fsLoad(this)'></iframe>"
    "<script>"
    "setTimeout(function () {"
    "  fsArmed = true;"
    "  document.getElementById('f1').submit();"
    "  document.getElementById('f2').submit();"
    "  var f3 = document.getElementById('f3');"
    "  f3.submit();"
    "  f3.action = '/fs2/d';"
    "  f3.target = 'fc';"
    "  f3.submit();"
    "  document.getElementById('f4').submit();"
    "  document.getElementById('fd').contentWindow.location.href = '/fs3/loc';"
    "}, 0);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
