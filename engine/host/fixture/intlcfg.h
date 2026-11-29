/* The Intl-configuration document: two DateTimeFormats of one locale and different options format one unknown
   date (Date.now(), an environment unknown in an exploring session), and the page walks each parts list. The
   parts are a function of the instance's resolved slots as well as the date, so the two lists are two values:
   ECMA-402 §11.5.5 PartitionDateTimePattern formats with the instance's [[Pattern]]. The observed run reports
   whether each list's part types are the ones Chrome for Testing 155.0.8059.84 answers ("day" and
   "year,literal,day"). One of test_forced.c's exploring documents (its TF_DOCS table); it ends with
   TF_CANVAS_INK, which test_forced.c defines before including it. */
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
    "  function types(o) {"
    "    return new Intl.DateTimeFormat('de', o).formatToParts(d).map(function (p) { return p.type; }).join(',');"
    "  }"
    "  var a = types({ day: '2-digit' }), b = types({ day: 'numeric', year: '2-digit' });"
    "  fetch('/api/intlcfg?a=' + (a === 'day') + '&b=' + (b === 'year,literal,day'));"
    "})();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
