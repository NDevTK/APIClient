/* THE UNNEEDED-ACT DOCUMENT: the second button's click writes the decoded fragment into markup, after a long loop
   unless the first button was clicked before. So the first proof is of both clicks, and the engine's run of that proof
   without the first click fires too, later, and takes its place (solver/solve.c's finding_leaner).
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_LEANACTS_H
#define ENGINE_HOST_FIXTURE_LEANACTS_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_LEANACTS[] =
    "<!doctype html><html>"
    "<body>"
    "<button id='laFirst'>first</button><button id='laGo'>go</button><div id='laOut'></div>"
    "<script>"
    "var laReady = false, laSum = 0;"
    "document.getElementById('laFirst').addEventListener('click', function () { laReady = true; });"
    "document.getElementById('laGo').addEventListener('click', function () {"
    " for (var i = 0, n = laReady ? 1 : 400000; i < n; i++) laSum += i;"
    " document.getElementById('laOut').innerHTML = decodeURIComponent(location.hash.slice(1));"
    "});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
