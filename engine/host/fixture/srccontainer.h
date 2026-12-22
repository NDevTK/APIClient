/* The source container document: a parameter of the address that reaches a markup sink through an array's join, a Map, a
   Set and an object's member (fixture/srcreach.h).
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_SRCCONTAINER_H
#define ENGINE_HOST_FIXTURE_SRCCONTAINER_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_SRCCONTAINER[] =
    "<!doctype html><html>"
    "<body>"
    "<div id='sr8'></div><div id='sr10'></div><div id='sr11'></div><div id='sr14'></div>"
    "<script>"
    TF_SRC_ROW
    "srRow('sr8', function () { return ['<i>', new URLSearchParams(location.search).get('srg'), '</i>'].join(''); });"
    "srRow('sr10', function () { return new Map([['k', new URLSearchParams(location.search).get('sri')]]).get('k'); });"
    "srRow('sr11', function () { return Array.from(new Set([new URLSearchParams(location.search).get('srj')]))[0]; });"
    "srRow('sr14', function () { return "
    "  Object.assign({}, { d: { __html: new URLSearchParams(location.search).get('srm') } }).d.__html; });"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
