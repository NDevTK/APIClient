/* The source fragment document: the fragment that reaches a markup sink decoded, through String match, through
   RegExp exec and through a split of the whole address (fixture/srcreach.h). Only the decoded write can receive an
   element: the fragment percent-encode set (URL §1.3) holds `<`.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_SRCFRAGMENT_H
#define ENGINE_HOST_FIXTURE_SRCFRAGMENT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_SRCFRAGMENT[] =
    "<!doctype html><html>"
    "<body>"
    "<div id='sr4'></div><div id='sr5'></div><div id='sr6'></div><div id='sr20'></div>"
    "<script>"
    TF_SRC_ROW
    "srRow('sr4', function () { return decodeURIComponent(location.hash.slice(1)); });"
    "srRow('sr5', function () { return (location.hash.match(/^#srd=(.*)$/) || [])[1]; });"
    "srRow('sr6', function () { return (/^#\\/sre\\/([^/]+)$/.exec(location.hash) || [])[1]; });"
    "srRow('sr20', function () { return String(location).split('#')[1]; });"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
