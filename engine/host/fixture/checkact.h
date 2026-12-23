/* A person's click on a checkbox and on a label, performed for the listeners it reaches: a `change` listener on a
   checkbox or a radio button runs under a click on that control, so it reads the toggled state and a trusted event,
   and a label's click listener runs before the change of its labeled control. A `change` listener of a control the
   click would not change (a disabled one) is called alone, as other listeners with no act of their own are.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_CHECKACT_H
#define ENGINE_HOST_FIXTURE_CHECKACT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_CHECKACT[] =
    "<!doctype html><html><body>"
    "<input type='checkbox' id='caBox'>"
    "<input type='radio' name='can' id='caRad1' checked><input type='radio' name='can' id='caRad2'>"
    "<label id='caLab'>terms<input type='checkbox' id='caTerms'></label>"
    "<input type='checkbox' id='caWorld'>"
    "<script>"
    "var caVia = false;"
    "function caGet(id) { return document.getElementById(id); }"
    "caGet('caBox').addEventListener('change', function caBoxChange(e) {"
    "  fetch('/api/ca/box?on=' + caGet('caBox').checked + '&t=' + e.isTrusted);"
    "});"
    "caGet('caRad2').onchange = function caRadChange() {"
    "  fetch('/api/ca/radio?s=' + caGet('caRad1').checked + caGet('caRad2').checked);"
    "};"
    "caGet('caLab').addEventListener('click', function caLabClick() { caVia = true; });"
    "caGet('caTerms').addEventListener('change', function caTermsChange() {"
    "  if (caVia) fetch('/api/ca/terms?on=' + caGet('caTerms').checked);"
    "});"
    /* The handler property that one world replaces: each world's click runs that world's handler. The replaced one is
       code that world never calls, so the engine may call it there, under no event. */
    "var caArm = 'kept';"
    "caGet('caWorld').onchange = function caWorldFirst() { fetch('/api/ca/world?h=' + caArm + (event ? '_first' : '_called')); };"
    "if (location.hash.length > 3) {"
    "  caArm = 'set'; caGet('caWorld').onchange = function caWorldSecond() { fetch('/api/ca/world?h=' + caArm + (event ? '_second' : '_called')); };"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
