/* THE REGISTRY-CELLS DOCUMENT: one FinalizationRegistry made before a fork, a cell registered with a token in one
   arm of an attacker-chosen fragment and not in the other, and each arm asking §26.2.3.3 unregister for that token
   two tasks later. [[Cells]] is per-flow state, so the arm that registered removes its cell and the arm that did
   not removes none, whichever arm the scheduler runs first. One of test_forced.c's exploring documents (its
   TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_FRCELLS_H
#define ENGINE_HOST_FIXTURE_FRCELLS_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_FRCELLS[] =
    "<!doctype html><html><body>"
    "<script>"
    "var frReg = new FinalizationRegistry(function () {});"
    "var frTok = {};"
    "var frArm = location.hash === '#reg' ? 'reg' : 'none';"
    "if (frArm === 'reg') frReg.register({}, 'held', frTok);"
    "setTimeout(function () {"
    "  setTimeout(function () { fetch('/api/frcell?v=' + frArm + '-' + frReg.unregister(frTok)); }, 0);"
    "}, 0);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
