/* The parked symbol-name document: `symname`'s comparison with a page Symbol, in a document whose frontier parks
   (engine/replaygate.mjs's cold half), so a park and a resume replay a decision keyed by a Symbol's creation
   name. What makes the --cold-park moment come (test_forced.c's park hook) is `cold`'s: a fork, a loop, an @S
   sink over the injected state, and an uncalled function holding a nested sink. One of test_forced.c's
   exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines before
   including it. */
#ifndef ENGINE_HOST_FIXTURE_SYMCOLD_H
#define ENGINE_HOST_FIXTURE_SYMCOLD_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_SYMCOLD[] =
    "<!doctype html><html><body>"
    "<script>"
    "var SKIP = Symbol('skip'), acc = 0;"
    "for (var i = 0; i < 6; i++) { acc += i; }"
    "if (state.symMode === SKIP) { fetch('/api/symcold?skip=1&a=' + acc); }"
    " else { fetch('/api/symcold?skip=0&a=' + acc); }"
    "eval(\"'\" + state.symCode + \"'\");"
    "function symcoldOrphan(q) {"
      "var s = 0; for (var j = 0; j < 4; j++) { s += j; }"
      "function symcoldOrphanInner(r) { fetch('/api/symcold/orphan2?r=' + r); eval(\"'\" + state.symNote + \"'\"); }"
      "if (q === SKIP) { fetch('/api/symcold/orphanA?s=' + s); } else { fetch('/api/symcold/orphanB?s=' + s); }"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
