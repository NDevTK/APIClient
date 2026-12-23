/* Markup writes of the fragment, each behind a test of the query that the visit's own empty one fails: that a piece of it is
   not empty, its length, a number read of it, and a text it equals. An attack passes each with a query of its own.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines
   before including it. */
#ifndef ENGINE_HOST_FIXTURE_INPUTTESTS_H
#define ENGINE_HOST_FIXTURE_INPUTTESTS_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_INPUTTESTS[] =
    "<!doctype html><html><body><p id='itAO0'></p><p id='itAO1'></p><p id='itAO2'></p><p id='itAO3'></p>"
    "<script>"
    "var itAQ = location.search;"
    "if (itAQ.slice(1)) document.getElementById('itAO0').innerHTML = decodeURIComponent(location.hash.slice(1));"
    "if (itAQ.length > 4) document.getElementById('itAO1').innerHTML = decodeURIComponent(location.hash.substring(1));"
    "if (parseInt(itAQ.slice(1), 10) > 3) document.getElementById('itAO2').innerHTML = decodeURIComponent(location.hash.substr(1));"
    "if (itAQ.slice(1) === 'live') document.getElementById('itAO3').innerHTML = decodeURIComponent(location.hash.replace('#', ''));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
