/* The form-action sink document: a form's action written from the attacker's fragment, then submitted, so
   HTML §4.10.22.3's step 26 navigation is a URL sink a candidate's delivery reaches; the candidate's measurement
   there ends its run. The document's own run goes on to its `fsdone` request.
   One of test_forced.c's exploring documents (its TF_DOCS table); it ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_FORMSINK_H
#define ENGINE_HOST_FIXTURE_FORMSINK_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_FORMSINK[] =
    "<!doctype html><html><body>"
    "<script>"
    "var f = document.createElement('form');"
    "f.action = location.hash.slice(1);"
    "document.body.appendChild(f);"
    "f.submit();"
    "fetch('/api/formsinkdone');"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
