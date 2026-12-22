/* The query visit document: a URLSearchParams parsed from `location.search`, walked by forEach and by keys(), which
   fork per index as fixture/uspiter.h's for-of does.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_USPEACH_H
#define ENGINE_HOST_FIXTURE_USPEACH_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_USPEACH[] =
    "<!doctype html><html>"
    "<body>"
    "<script>"
    "var uspQ = new URLSearchParams(location.search);"
    "uspQ.forEach(function uspEach(v, k) { if (v === 'on') fetch('/api/uspf-val'); });"
    "var uspK = uspQ.keys().next();"
    "fetch('/api/uspk-first?done=' + (uspK.done ? 'yes' : 'no'));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
