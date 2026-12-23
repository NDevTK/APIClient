/* The park-marks document (its TF_DOCS row runs it under a RAM share that sells every member it can): a world on the arm
   of `location.hash` its example contradicts asks for an address at each tick of a timer chain, so wherever pressure
   parks it, its next request comes right after the park. A request of that arm is never the page's own act, whatever
   its rebuild raised (solver/flow.c's flow_mark_held). The page's own run asks nothing past the read.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_PARKMARKS_H
#define ENGINE_HOST_FIXTURE_PARKMARKS_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_PARKMARKS[] =
    "<!doctype html><html><body>"
    "<script>"
    "if (location.hash === '#pm') {"
    "  var pmKept = [], pmAt = 0;"
    "  setTimeout(function pmTick() {"
    "    for (var i = 0; i < 3000; i++) pmKept.push({ at: pmAt, i: i });"
    "    fetch('/api/pm-held?at=' + pmAt);"
    "    if (++pmAt < 12) setTimeout(pmTick, 1);"
    "  }, 1);"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
