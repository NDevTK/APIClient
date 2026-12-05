/* The input class document: four requests behind four constraints on `location.hash`, so each record's
   `inputClass` (solver/endpoint.h) names that source with a different class: none before any check (`any`), a
   typeof test (`type`), a substring test past a failed equality (`domain`), and a holding equality (`exact`).
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_INPUTCLASS_H
#define ENGINE_HOST_FIXTURE_INPUTCLASS_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_INPUTCLASS[] =
    "<!doctype html><html><body>"
    "<script>"
    "var icH = location.hash;"
    "fetch('/api/icany?h=' + encodeURIComponent(icH));"
    "if (icH === '#icadmin') fetch('/api/icexact');"
    "else if (icH.indexOf('ictok') >= 0) fetch('/api/icdomain');"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
