/* THE RE-FIRE-OF-AN-OPEN DOCUMENT: a load carrying a fragment saves it as localStorage's `rfoDraft`, and a later
   load writes the saved value to markup, so the finding fires only in the window the attacker opens on the address
   again (solver/engine.c's engine_open_again), and its recipe states that open as an `A` entry by the attacker.
   Once its search fires, the host asks one re-fire under a session marker, whose member performs the open from the
   recipe and fires on its path. A chain of timers keeps the frontier from draining in the step that fires, since
   the host asks between steps. One of test_forced.c's exploring documents (its TF_DOCS table). It ends with
   TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_REFIREOPEN_H
#define ENGINE_HOST_FIXTURE_REFIREOPEN_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_REFIREOPEN[] =
    "<!doctype html><html><body>"
    "<div id='rfoOut'></div>"
    "<script>"
    "var rfoDraft = localStorage.getItem('rfoDraft');"
    "if (rfoDraft !== null) document.getElementById('rfoOut').innerHTML = rfoDraft;"
    "else if (location.hash.length > 1)"
    " localStorage.setItem('rfoDraft', decodeURIComponent(location.hash.slice(1)));"
    "var rfoTicks = 0;"
    "(function rfoTick() { if (++rfoTicks < 2000) setTimeout(rfoTick, 0); })();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
