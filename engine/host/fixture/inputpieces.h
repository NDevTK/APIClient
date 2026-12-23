/* fixture/inputtests.h's page with tests of other kinds: a pattern over a piece of the query, a text searched in it, the part
   after its `=`, and a number read of one parameter.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines
   before including it. */
#ifndef ENGINE_HOST_FIXTURE_INPUTPIECES_H
#define ENGINE_HOST_FIXTURE_INPUTPIECES_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_INPUTPIECES[] =
    "<!doctype html><html><body><p id='ipAO0'></p><p id='ipAO1'></p><p id='ipAO2'></p><p id='ipAO3'></p>"
    "<script>"
    "var ipAQ = location.search;"
    "if (/^ab+c$/.test(ipAQ.slice(1))) document.getElementById('ipAO0').innerHTML = decodeURIComponent(location.hash.slice(1));"
    "if (ipAQ.indexOf('z') > 0) document.getElementById('ipAO1').innerHTML = decodeURIComponent(location.hash.substring(1));"
    "if (ipAQ.split('=')[1] === 'v') document.getElementById('ipAO2').innerHTML = decodeURIComponent(location.hash.substr(1));"
    "if (new URLSearchParams(ipAQ).get('p') > 2) document.getElementById('ipAO3').innerHTML = decodeURIComponent(location.hash.replace('#', ''));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
