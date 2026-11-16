/* THE RE-FIRE-UNDER-A-DRIVE DOCUMENT: the decoded fragment reaches its markup write only in a click listener, so
   the fired path calls a drive and its recipe holds an `O` entry. Once its search fires, the host asks one
   re-fire under a session marker (solver/solve.h's solve_refire), whose member is seated on that drive at Begin
   of its own replay (solver/engine.c's engine_orphan_wait_seat). A chain of timers keeps the frontier from
   draining in the step that fires, since the host asks between steps. One of test_forced.c's exploring documents
   (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_REFIREDRIVE_H
#define ENGINE_HOST_FIXTURE_REFIREDRIVE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_REFIREDRIVE[] =
    "<!doctype html><html><body>"
    "<button id='rdGo'>go</button><div id='rdOut'></div>"
    "<script>"
    "var rdFrag = decodeURIComponent(location.hash.slice(1));"
    "document.getElementById('rdGo').addEventListener('click', function rdClick() {"
    " document.getElementById('rdOut').innerHTML = rdFrag; });"
    "var rdTicks = 0;"
    "(function rdTick() { if (++rdTicks < 2000) setTimeout(rdTick, 0); })();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
