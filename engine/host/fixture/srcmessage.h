/* The source message document: a message's data, `window.name` and a parameter of the referrer, each reaching a markup
   sink (fixture/srcreach.h).
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_SRCMESSAGE_H
#define ENGINE_HOST_FIXTURE_SRCMESSAGE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_SRCMESSAGE[] =
    "<!doctype html><html>"
    "<body>"
    "<div id='sr12'></div><div id='sr18'></div><div id='sr19'></div>"
    "<script>"
    TF_SRC_ROW
    "srRow('sr18', function () { return window.name; });"
    "srRow('sr19', function () { return new URL(document.referrer).searchParams.get('srq'); });"
    "window.addEventListener('message', function srMsg(e) {"
    "  if (e.data && e.data.srk) {"
    "    fetch('/api/sr12-arm'); document.getElementById('sr12').insertAdjacentHTML('beforeend', e.data.srk); } });"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
