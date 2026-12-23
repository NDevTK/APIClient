/* One helper writes the fragment into markup, on the ordinary visit in a document that is not shown and runs no script, and in
   the page where the query says so. Both paths rest on nothing and hand the write the same string: only what they decided
   of the query tells them apart, the one that runs nothing comes first, and the finding is the other's.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines
   before including it. */
#ifndef ENGINE_HOST_FIXTURE_ROUTECLEAN_H
#define ENGINE_HOST_FIXTURE_ROUTECLEAN_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_ROUTECLEAN[] =
    "<!doctype html><html><body><div id='rclnOut'></div>"
    "<script>"
    "function rcPut(root) { root.innerHTML = decodeURIComponent(location.hash.slice(1)); }"
    "setTimeout(function () {"
    "  rcPut(location.search === '?live' ? document.getElementById('rclnOut') : document.implementation.createHTMLDocument('').body);"
    "}, 0);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
