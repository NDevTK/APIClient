/* The undetermined id document: DOM §4.2.4 Mixin NonElementParentNode's getElementById() over an element whose `id` is a
   source, which it answers both ways.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_BYIDSEAM_H
#define ENGINE_HOST_FIXTURE_BYIDSEAM_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_BYIDSEAM[] =
    "<!doctype html><html>"
    "<body>"
    "<span id=bidseed></span>"
    "<script>"
    "var bidu = location.hash.slice(1);"
    "var bidel = document.getElementById('bidseed');"
    "bidel.setAttribute('id', bidu);"
    "fetch('/api/byidseam?arm=' + (document.getElementById('bidwant') ? 'is' : 'isnot'));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
