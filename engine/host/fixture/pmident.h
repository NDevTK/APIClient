/* The posted-derivation document: HTML §2.7's StructuredDeserialize rebuilds an unknown the page posted to itself,
   a JSON.stringify of its own address, as that derivation rather than as a read of the address's query, so the
   query's read and the posted string stay two identities with one example each. Chrome for Testing
   155.0.8059.84, headless: n=1. One of test_forced.c's exploring documents (its TF_DOCS table); it ends with
   TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_PMIDENT_H
#define ENGINE_HOST_FIXTURE_PMIDENT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_PMIDENT[] =
    "<!doctype html><html><body>"
    "<script>"
    "window.addEventListener('message', function (e) {"
    "  fetch('/api/pmident?n=' + JSON.parse(e.data).length);"
    "});"
    "window.postMessage(JSON.stringify([location.href]), '*');"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
