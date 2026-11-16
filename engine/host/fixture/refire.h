/* THE RE-FIRE DOCUMENT: one markup write of the decoded fragment unless it holds `88`, which the host's marker
   does not. Once its search fires, the host asks two re-fires under session markers outside it and one under a
   marker holding `88` (solver/solve.h's solve_refire): the first two fire with their own marker in every byte of
   their record, and the third's replay meets the filter. A chain of timers keeps the frontier from draining in
   the step that fires, since the host asks between steps. One of test_forced.c's exploring documents (its TF_DOCS
   table). It ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_REFIRE_H
#define ENGINE_HOST_FIXTURE_REFIRE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_REFIRE[] =
    "<!doctype html><html><body>"
    "<div id='rfOut'></div>"
    "<script>"
    "var rfFrag = decodeURIComponent(location.hash.slice(1));"
    "if (rfFrag.indexOf('88') < 0) document.getElementById('rfOut').innerHTML = rfFrag;"
    "var rfTicks = 0;"
    "(function rfTick() { if (++rfTicks < 2000) setTimeout(rfTick, 0); })();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
