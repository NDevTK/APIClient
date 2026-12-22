/* The source member document: a parameter of the fragment and a member of the JSON text it holds, each reaching a
   markup sink (fixture/srcreach.h).
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_SRCMEMBER_H
#define ENGINE_HOST_FIXTURE_SRCMEMBER_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_SRCMEMBER[] =
    "<!doctype html><html>"
    "<body>"
    "<div id='sr3'></div><div id='sr7'></div>"
    "<script>"
    TF_SRC_ROW
    "srRow('sr3', function () { return new URLSearchParams(location.hash.slice(1)).get('src'); });"
    "srRow('sr7', function () { return (JSON.parse(decodeURIComponent(location.hash.slice(1))) || {}).srf; });"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
