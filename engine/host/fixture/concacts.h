/* THE CONCURRENT-ACTS DOCUMENT: the page's own run calls fetch() twice on one address before either is
   answered. Each call runs Fetch §4.1 "Fetching" (Fetch §5.6 "Fetch methods"), so the bill lists the request at
   two occurrences (solver/pending_index.h's PendRequestKey) and each line is answered; once both settle the page
   reports it at /api/concacts-done.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_CONCACTS_H
#define ENGINE_HOST_FIXTURE_CONCACTS_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_CONCACTS[] =
    "<!doctype html><html>"
    "<body>"
    "<script>"
    "Promise.all([fetch('/api/concacts'), fetch('/api/concacts')]).then(function (v) {"
    " fetch('/api/concacts-done?n=' + v.length);"
    "});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
