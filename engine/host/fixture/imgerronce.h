/* One `innerHTML` write of `<img src="">`: HTML §4.8.4.3.2 Reacting to DOM mutations counts the parser's `src` and
   the insertion steps as relevant mutations, and each starts §4.8.4.3.5 Updating the image data, whose microtask
   returns when another instance was started after it. So the write's null-source arm queues one `error`. The
   listener reports each event's ordinal. One of test_forced.c's exploring documents (its TF_DOCS table). It ends
   with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_IMGERRONCE_H
#define ENGINE_HOST_FIXTURE_IMGERRONCE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_IMGERRONCE[] =
    "<!doctype html><html>"
    "<body>"
    "<div id=\"ie\"></div>"
    "<script>"
    "var ieN = 0, ieBox = document.getElementById('ie');"
    "ieBox.innerHTML = '<img src=\"\">';"
    "ieBox.firstChild.addEventListener('error', function () { ieN++; fetch('/api/imgerronce?k=' + ieN); });"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
