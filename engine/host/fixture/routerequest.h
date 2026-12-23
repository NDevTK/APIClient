/* fixture/routehash.h's page with a request to the address the fragment gives in the markup write's place.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines
   before including it. */
#ifndef ENGINE_HOST_FIXTURE_ROUTEREQUEST_H
#define ENGINE_HOST_FIXTURE_ROUTEREQUEST_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_ROUTEREQUEST[] =
    "<!doctype html><html><body>"
    "<script>"
    "var rrN = 0, rrTo = location.hash.slice(1);"
    "if (!window.__rrFast && !localStorage.getItem('rrSoon')) for (var rrI = 0; rrI < 60000; rrI++) rrN = (rrN + rrI) % 1000003;"
    "function rrLoad() { if (rrTo !== '') fetch(rrTo, { credentials: 'include' }); }"
    "rrLoad();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
