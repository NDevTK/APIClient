/* THE ACTS-KEY DOCUMENT: a person's click on a target is one act however many click listeners its path holds,
   because it is one event dispatched along that path (DOM §2.9). `tkBtn` holds two click listeners, so a click
   on it runs both and reaches `/api/tk/second` under the act found through `tkFirst`; the document and the
   Window each hold one, and a click on the page's blank area, which lands on the document element, reaches
   the Window's at the end of the same path. Chrome for Testing 155.0.8059.84, headless, a mouse click at a
   blank point: both listeners see e.target as the HTML element. An act asked per listener names `tkSecond` or
   `tkWin` as the listener its act was found through.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_ACTSKEY_H
#define ENGINE_HOST_FIXTURE_ACTSKEY_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_ACTSKEY[] =
    "<!doctype html><html><body>"
    "<button id='tkBtn'>go</button>"
    "<script>"
    "var tkBtn = document.getElementById('tkBtn');"
    "tkBtn.addEventListener('click', function tkFirst() { fetch('/api/tk/first'); });"
    "tkBtn.addEventListener('click', function tkSecond() { fetch('/api/tk/second'); });"
    "document.addEventListener('click', function tkDoc(e) {"
    "  if (e.target === document.documentElement) fetch('/api/tk/doc');"
    "});"
    "window.addEventListener('click', function tkWin(e) {"
    "  if (e.target === document.documentElement) fetch('/api/tk/win');"
    "});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
