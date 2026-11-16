/* THE RE-FIRE-OF-A-REQUEST DOCUMENT: the page fetches the address its decoded fragment names, so an attacker picks
   the request's host and the request class fires. Its breakout is an address on the attacker's host and carries
   no witness, so a re-fire of its recipe under a session marker (solver/solve.h's solve_refire) is that marker's
   by its member alone. A chain of timers keeps the frontier from draining in the step that fires, since the host
   asks between steps. One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK,
   which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_REFIREREQ_H
#define ENGINE_HOST_FIXTURE_REFIREREQ_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_REFIREREQ[] =
    "<!doctype html><html><body>"
    "<div id='rrOut'></div>"
    "<script>"
    "var rrTo = decodeURIComponent(location.hash.slice(1));"
    "if (rrTo !== '') fetch(rrTo);"
    "var rrTicks = 0;"
    "(function rrTick() { if (++rrTicks < 2000) setTimeout(rrTick, 0); })();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
