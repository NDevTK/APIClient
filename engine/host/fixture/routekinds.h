/* One helper writes a posted message's text into markup, escaped for one kind of message and raw for another. Both kinds are
   an attacker's to send, the escaped one is asked first, and the finding is the raw one's.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines
   before including it. */
#ifndef ENGINE_HOST_FIXTURE_ROUTEKINDS_H
#define ENGINE_HOST_FIXTURE_ROUTEKINDS_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_ROUTEKINDS[] =
    "<!doctype html><html><body><div id='rkOut'></div>"
    "<script>"
    "function rkPut(s) { document.getElementById('rkOut').innerHTML = s; }"
    "addEventListener('message', function (e) {"
    "  if (!e.data) return;"
    "  if (e.data.kind === 'text') rkPut(String(e.data.rkBody).replace(/&/g, '&amp;').replace(/</g, '&lt;'));"
    "  else if (e.data.kind === 'html') rkPut(e.data.rkBody);"
    "});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
