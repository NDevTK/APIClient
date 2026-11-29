/* The environment-length document. One of test_forced.c's exploring documents (its TF_DOCS table). Two boxes are
   sized off the initial containing block's width (`50vw`, `25vw`), so each resolved width is a function of that
   one fact and the two are two values: at the fixture's 1280px viewport, `640px` and `320px`. The first is
   compared to its own example, and the second is reported from that arm. It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_ENVLENGTH_H
#define ENGINE_HOST_FIXTURE_ENVLENGTH_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_ENVLENGTH[] =
    "<!doctype html><html><body>"
    "<div id=a style=\"width:50vw;height:1px\"></div>"
    "<div id=b style=\"width:25vw;height:1px\"></div>"
    "<script>"
    "(function () {"
    "  var wa = getComputedStyle(document.getElementById('a')).width;"
    "  if (wa === '640px') {"
    "    var wb = getComputedStyle(document.getElementById('b')).width;"
    "    fetch('/api/envlenq?b=' + wb);"
    "  }"
    "})();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
