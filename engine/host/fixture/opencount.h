/* The open-count document: each load reads a counter in localStorage, stores it one higher and states the count it
   read. Every load changes the user agent's local shed, so the attacker opening the page again in a new window
   (core/frame/open_again.h) is offered after each load, and the third load reads the count the second stored.
   One of test_forced.c's exploring documents (its TF_DOCS table); it ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_OPENCOUNT_H
#define ENGINE_HOST_FIXTURE_OPENCOUNT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_OPENCOUNT[] =
    "<!doctype html><html><body>"
    "<script>"
    "var ocN = localStorage.getItem('ocN');"
    "var ocAt = ocN === null ? 0 : Number(ocN);"
    "localStorage.setItem('ocN', String(ocAt + 1));"
    "fetch('/api/oc-visit?n=' + ocAt);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
