/* The page's own run as the result states it (solver/engine.h's engine_page_run_json): a page asks one address, and in that
   answer's task another whose answer never comes, so its own run rests there while a branch over its path makes other
   worlds. One of test_forced.c's exploring documents (its TF_DOCS table); it ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_PAGERUN_H
#define ENGINE_HOST_FIXTURE_PAGERUN_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_PAGERUN[] =
    "<!doctype html><html><body><script>"
    "if (location.hash === '#pr') fetch('/api/pgrun-other');"
    "fetch('/api/pgrun-first').then(function () { return fetch('/api/pgrun-held'); });"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
