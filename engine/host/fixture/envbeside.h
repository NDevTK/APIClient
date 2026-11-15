/* THE ENVIRONMENT-BESIDE DOCUMENT: the decoded fragment is written to markup beside `Math.random()`, an environment
   unknown, so the string a candidate's write hands the sink is unknown through the environment alone once its
   payload is delivered. Its example is what this world makes of the payload, and the search fires on it.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_ENVBESIDE_H
#define ENGINE_HOST_FIXTURE_ENVBESIDE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_ENVBESIDE[] =
    "<!doctype html><html><body>"
    "<div id='ebOut'></div>"
    "<script>"
    "document.getElementById('ebOut').innerHTML ="
    "  decodeURIComponent(location.hash.slice(1)) + '<i>' + Math.random() + '</i>';"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
