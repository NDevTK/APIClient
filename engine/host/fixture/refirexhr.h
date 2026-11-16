/* THE RE-FIRE-PAST-AN-XHR DOCUMENT: the decoded fragment reaches its markup write only in an XMLHttpRequest's load
   handler, so the fired path consumed the send's reply, which the engine records (solver/engine.h's
   engine_host_reply) and the finding's recipe names as an `R` entry. A re-fire of it under a session marker
   (solver/solve.h's solve_refire) meets that entry. A chain of timers keeps the frontier from draining in the step
   that fires, since the host asks between steps. One of test_forced.c's exploring documents (its TF_DOCS table).
   It ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_REFIREXHR_H
#define ENGINE_HOST_FIXTURE_REFIREXHR_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_REFIREXHR[] =
    "<!doctype html><html><body>"
    "<div id='rxOut'></div>"
    "<script>"
    "var rxFrag = decodeURIComponent(location.hash.slice(1));"
    "var rxX = new XMLHttpRequest();"
    "rxX.open('GET', 'https://x.test/data/jsonrest-x.json');"
    "rxX.onload = function rxLoad() { document.getElementById('rxOut').innerHTML = rxFrag; };"
    "rxX.send();"
    "var rxTicks = 0;"
    "(function rxTick() { if (++rxTicks < 2000) setTimeout(rxTick, 0); })();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
