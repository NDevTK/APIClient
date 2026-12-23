/* fixture/routemessage.h's page where the visit's first posted message only readies the listener: on a path whose setup is left
   out the first message is written, and on the visit's own the second. One listener's two events are one search.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines
   before including it. */
#ifndef ENGINE_HOST_FIXTURE_ROUTELATER_H
#define ENGINE_HOST_FIXTURE_ROUTELATER_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_ROUTELATER[] =
    "<!doctype html><html><body><div id='rlOut'></div>"
    "<script>"
    "var rlReady = !!window.__rlFast, rlN = 0;"
    "if (!rlReady) for (var rlI = 0; rlI < 60000; rlI++) rlN = (rlN + rlI) % 1000003;"
    "addEventListener('message', function rlOnMessage(e) {"
    "  if (rlReady) document.getElementById('rlOut').innerHTML = e.data.rlHtml;"
    "  rlReady = true;"
    "});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
