/* THE RE-FIRE-OF-A-CLICK-THEN-MESSAGE DOCUMENT: a message's data reaches the markup write only after a click
   listener armed the page, so the fired path calls the click's drive and then delivers the message, and its
   recipe holds an `O` entry and a `D` entry. Once its search fires, the host asks one re-fire under a session
   marker (solver/solve.h's solve_refire), which seats the drive and delivers the message after it. A chain of
   timers keeps the frontier from draining in the step that fires, since the host asks between steps. One of
   test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines
   before including it. */
#ifndef ENGINE_HOST_FIXTURE_REFIRECLICKMSG_H
#define ENGINE_HOST_FIXTURE_REFIRECLICKMSG_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_REFIRECLICKMSG[] =
    "<!doctype html><html><body>"
    "<button id='rcGo'>go</button><div id='rcOut'></div>"
    "<script>"
    "var rcArmed = false;"
    "document.getElementById('rcGo').addEventListener('click', function rcClick(e) {"
    " if (e.isTrusted) rcArmed = true; });"
    "addEventListener('message', function rcMsg(e) {"
    " if (rcArmed) document.getElementById('rcOut').innerHTML = e.data; });"
    "var rcTicks = 0;"
    "(function rcTick() { if (++rcTicks < 2000) setTimeout(rcTick, 0); })();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
