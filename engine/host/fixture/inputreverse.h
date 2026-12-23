/* A markup write of the fragment behind a test of the query's units in reverse, which the page makes through a list whose
   length the path decides.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines
   before including it. */
#ifndef ENGINE_HOST_FIXTURE_INPUTREVERSE_H
#define ENGINE_HOST_FIXTURE_INPUTREVERSE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_INPUTREVERSE[] =
    "<!doctype html><html><body><p id='irvOut'></p>"
    "<script>"
    "if (location.search.slice(1).split('').reverse().join('') === 'dcba')"
    "  document.getElementById('irvOut').innerHTML = decodeURIComponent(location.hash.slice(1));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
