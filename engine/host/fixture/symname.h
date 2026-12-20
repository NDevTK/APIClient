/* THE SYMBOL-NAME DOCUMENT: an unknown compared with a Symbol the page made, as tldraw's
   `queryFn === skipToken` over a driven handler's argument. The comparison's identity is composed from both
   operands, so the page's `Symbol("skip")` needs a creation name for it to have a key. The listener is never
   called by the page; its orphan drive hands it an unknown. One of test_forced.c's exploring documents (its
   TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_SYMNAME_H
#define ENGINE_HOST_FIXTURE_SYMNAME_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_SYMNAME[] =
    "<!doctype html><html><body>"
    "<script>"
    "var SKIP = Symbol('skip');"
    "document.addEventListener('symname', function (e) {"
    "  fetch('/api/symname?skip=' + (e.detail === SKIP ? 1 : 0));"
    "});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
