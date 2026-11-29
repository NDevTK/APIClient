/* The Intl-configuration document: two DateTimeFormats of one locale and different options format one unknown
   date (Date.now(), an environment unknown in an exploring session), and the page asks one question of each parts
   list's length. The parts are a function of the instance's resolved slots as well as the date, so the two lengths
   are two values: ECMA-402 §11.5.5 PartitionDateTimePattern formats with the instance's [[Pattern]]. Chrome for
   Testing 155.0.8059.84 answers one part for the first and three for the second, so the observed run reports
   ok=1. A length is compared rather than the list walked, so the document's exploration is finite. One of
   test_forced.c's exploring documents (its TF_DOCS table); it ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_INTLCFG_H
#define ENGINE_HOST_FIXTURE_INTLCFG_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_INTLCFG[] =
    "<!doctype html><html><body>"
    "<script>"
    "(function () {"
    "  var d = Date.now();"
    "  function many(o) { return new Intl.DateTimeFormat('de', o).formatToParts(d).length > 1; }"
    "  var a = many({ day: '2-digit' }), b = many({ day: 'numeric', year: '2-digit' });"
    "  fetch('/api/intlcfg?ok=' + (!a && b ? '1' : '0'));"
    "})();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
