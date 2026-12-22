/* The assumeloop document: a function nothing calls walks an unknown object's prototypes, as axios's isPlainObject and
   Vue's do, and sends one request after the walk. Each turn is one more world at that request, resting on one more
   assumption than the last.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_ASSUMELOOP_H
#define ENGINE_HOST_FIXTURE_ASSUMELOOP_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_ASSUMELOOP[] =
    "<!doctype html><html><body>"
    "<script>"
    "function alWalk(n) {"
    "  while (n != null && n !== Object.prototype) n = Object.getPrototypeOf(n);"
    "  fetch('/api/al-walk');"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
