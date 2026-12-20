/* THE NAMESPACE-NAME DOCUMENT: a decision over a call on %Math%, as tldraw's `Math.abs(t - Date.now()) > 1000`.
   The call's identity is composed from its receiver, so %Math%, which its realm's function list defines and the
   global's lazy slot realizes with no creation ordinal, needs a name for the comparison to have a key. One of
   test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_MATHNAME_H
#define ENGINE_HOST_FIXTURE_MATHNAME_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_MATHNAME[] =
    "<!doctype html><html><body>"
    "<script>"
    "var n = Number(localStorage.getItem('n'));"
    "fetch('/api/mathname?big=' + (Math.abs(n) > 1000 ? 1 : 0));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
