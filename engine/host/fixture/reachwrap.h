/* The reach-wrap document: the boot program builds REACHWRAP_N closures of one body and calls the body once, so
   no take hands it over, then forks on the URL's fragment, an attacker source. Each arm creates an element of its
   own (a node its timeline made, whose wrapper the realm's identity map lists beside every other timeline's) and
   runs a loop of several quanta, so both elements exist before either arm runs out of work. Each arm then asks the
   orphan take, whose reach marks the realm's edges early and walks the closures across rests at the quantum
   (quickjs.c's JS_OrphanWalkStep); the arm whose walk ends first finds nothing and finishes, and its release
   destroys its element while the other arm's take is open. A reach the realm handed that element's wrapper
   (core/dom/node.c's node_wrap_realm_mark) holds a freed object, which quickjs.c's FLOW_MARKS_RELEASE asserts
   against in a dev build.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_REACHWRAP_H
#define ENGINE_HOST_FIXTURE_REACHWRAP_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

#define REACHWRAP_N 500000
#define REACHWRAP_STR_(x) #x
#define REACHWRAP_STR(x) REACHWRAP_STR_(x)

static const char HTML_REACHWRAP[] =
    "<!doctype html><html><body>"
    "<script>"
    "var rwBox = [], rwR = 0, rwEl;"
    "for (var i = 0; i < " REACHWRAP_STR(REACHWRAP_N) "; i++) rwBox.push(function () { return i; });"
    "rwBox[0]();"
    "if (location.hash === '#rw') rwR = 1;"
    "rwEl = document.createElement('p');"
    "fetch('/api/reachwrap/end?r=' + rwR + '&n=' + rwBox.length + '&el=' + rwEl.localName);"
    "for (var rwK = 0; rwK < 300000; rwK++) {}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
