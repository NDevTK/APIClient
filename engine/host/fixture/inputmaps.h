/* fixture/inputtests.h's page with tests of values the page made out of the query's units: reversed, picked by a table of
   indices, and a number read of one part. The last test is of a value that is no map of units, which no attack passes.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines
   before including it. */
#ifndef ENGINE_HOST_FIXTURE_INPUTMAPS_H
#define ENGINE_HOST_FIXTURE_INPUTMAPS_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_INPUTMAPS[] =
    "<!doctype html><html><body><p id='imAO0'></p><p id='imAO1'></p><p id='imAO2'></p><p id='imAO3'></p>"
    "<script>"
    "var imAQ = location.search;"
    "if (imAQ.slice(1).split('').reverse().join('') === 'dcba') document.getElementById('imAO0').innerHTML = decodeURIComponent(location.hash.slice(1));"
    "if ([3, 0, 2].map(function (i) { return imAQ.slice(1)[i]; }).join('') === 'xyz') document.getElementById('imAO1').innerHTML = decodeURIComponent(location.hash.substring(1));"
    "if (parseInt(imAQ.split('=')[1], 10) > 40) document.getElementById('imAO2').innerHTML = decodeURIComponent(location.hash.substr(1));"
    "if (btoa(imAQ.slice(1)) === 'YWJj') document.getElementById('imAO3').innerHTML = decodeURIComponent(location.hash.replace('#', ''));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
