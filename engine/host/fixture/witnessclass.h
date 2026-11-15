/* THE WITNESS-CLASS DOCUMENT: two markup writes behind filters over the witness's bytes (solver/solve.h). wcOut
   writes the decoded fragment unless it holds `z`, a character the witness and its marker's class do not use,
   so its search fires; wcIn writes the query's `q` unless it holds `7`, a digit of the marker's class that the
   fixture's marker holds, so its search reaches the write and cannot fire. One of test_forced.c's exploring
   documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_WITNESSCLASS_H
#define ENGINE_HOST_FIXTURE_WITNESSCLASS_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_WITNESSCLASS[] =
    "<!doctype html><html><body>"
    "<div id='wcOut'></div><div id='wcIn'></div>"
    "<script>"
    "var wcFrag = decodeURIComponent(location.hash.slice(1));"
    "if (wcFrag.indexOf('z') < 0) document.getElementById('wcOut').innerHTML = wcFrag;"
    "var wcQ = new URLSearchParams(location.search).get('q');"
    "if (wcQ !== null && wcQ.indexOf('7') < 0) document.getElementById('wcIn').innerHTML = wcQ;"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
