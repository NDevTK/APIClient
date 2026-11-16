/* THE REGISTRY-CELLS DOCUMENT: two FinalizationRegistry objects and two tokens made before a fork on an
   attacker-chosen fragment. Each arm registers a cell in each registry under its own token, and two tasks later asks
   §26.2.3.3 unregister for the other arm's token in the first registry and for its own in the second. [[Cells]] is
   per-flow state, so the first answers false and the second true in both arms. Each arm registers before it asks,
   so in any order of the two arms one asks after the other registered, and a shared [[Cells]] answers true there.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_FRCELLS_H
#define ENGINE_HOST_FIXTURE_FRCELLS_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_FRCELLS[] =
    "<!doctype html><html><body>"
    "<script>"
    "var frCross = new FinalizationRegistry(function () {}), frOwn = new FinalizationRegistry(function () {});"
    "var frTok = { a: {}, b: {} };"
    "var frArm = location.hash === '#a' ? 'a' : 'b', frOther = frArm === 'a' ? 'b' : 'a';"
    "frCross.register({}, 'held', frTok[frArm]); frOwn.register({}, 'held', frTok[frArm]);"
    "setTimeout(function () {"
    "  setTimeout(function () {"
    "    fetch('/api/frcell?v=' + frArm + '-' + frCross.unregister(frTok[frOther]) + '-' + frOwn.unregister(frTok[frArm]));"
    "  }, 0);"
    "}, 0);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
