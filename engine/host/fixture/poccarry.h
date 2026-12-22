/* The poc-carry document: each sink is fed from one query tuple behind a test that the address has a fragment, which
   the observed address does not. The test is met by an example the engine proposes for `location.hash`, and a browser
   meets it only where the attack address carries a fragment, so a PoC stated for either sink must carry one. The
   first test is a truthiness, which pins nothing and files no facet; the second an exclusion of "". */
#ifndef ENGINE_HOST_FIXTURE_POCCARRY_H
#define ENGINE_HOST_FIXTURE_POCCARRY_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_POCCARRY[] =
    "<!doctype html><html><body>"
    "<div id='ycTruthy'></div><div><div id='ycNotEmpty'></div></div>"
    "<script>"
    "if (location.hash) {"
    "  fetch('/api/yc-truthy');"
    "  document.getElementById('ycTruthy').innerHTML = new URLSearchParams(location.search).get('yt');"
    "}"
    "</script>"
    "<script>"
    "if (location.hash !== '') {"
    "  fetch('/api/yc-notempty');"
    "  document.getElementById('ycNotEmpty').outerHTML = new URLSearchParams(location.search).get('yn');"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
