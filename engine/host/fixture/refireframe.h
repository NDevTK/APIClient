/* THE RE-FIRE-PAST-A-FRAME DOCUMENT: the decoded fragment reaches its markup write only in a same-origin iframe's
   load handler, and only once the frame's Document stands at the address its response came from, so the fired
   path consumed the frame's `document.fetch` reply, which the engine records (solver/engine.h's
   engine_host_reply) and the finding's recipe names as an `R` entry. A re-fire of it under a session marker
   (solver/solve.h's solve_refire) meets that entry. A chain of timers keeps the frontier from draining in the step
   that fires, since the host asks between steps. One of test_forced.c's exploring documents (its TF_DOCS table).
   It ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_REFIREFRAME_H
#define ENGINE_HOST_FIXTURE_REFIREFRAME_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_REFIREFRAME[] =
    "<!doctype html><html><body>"
    "<div id='rfOut'></div>"
    "<script>"
    "var rfFrag = decodeURIComponent(location.hash.slice(1));"
    "var rfF = document.createElement('iframe');"
    "rfF.onload = function rfLoad() {"
    " if (rfF.contentDocument.URL === 'https://x.test/rfframe.html')"
    "  document.getElementById('rfOut').innerHTML = rfFrag; };"
    "rfF.src = 'https://x.test/rfframe.html';"
    "document.body.appendChild(rfF);"
    "var rfTicks = 0;"
    "(function rfTick() { if (++rfTicks < 2000) setTimeout(rfTick, 0); })();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
