/* The typed-array count document: a reply's members, whose types nothing states, given to %TypedArray% (ECMAScript
   §23.2.5.1, whose step 7 asks whether the first argument is an Object). A number is an element count and an array is
   walked, each on the path its value takes, and a length built from an encoded string's is a Number, never asked.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_TACOUNT_H
#define ENGINE_HOST_FIXTURE_TACOUNT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_TACOUNT[] =
    "<!doctype html><html><body><script>"
    "fetch('/api/tac-in').then(function (r) { return r.json(); }).then(function (v) {"
    "  fetch('/api/tac-count?len=' + new Uint8Array(v.count).length);"
    "  fetch('/api/tac-list?len=' + new Uint8Array(v.list).length);"
    "  var text = new TextEncoder().encode(v.name), whole = new Uint8Array(2 + text.length);"
    "  whole.set([18, 3], 0); whole.set(text, 2);"
    "  fetch('/api/tac-text?len=' + whole.length + '&first=' + whole[2]);"
    "});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
