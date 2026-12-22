/* The orphanlist document: eight functions the page declares and never calls, each asking its own address, and a
   client whose methods are closures of one body over a name, one of which the page calls. The path held the first
   closure of each body when it was made, so the functions are handed over with no walk, and the methods by the asks
   one walk goes on answering.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_ORPHANLIST_H
#define ENGINE_HOST_FIXTURE_ORPHANLIST_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

#define OL_FN(n) "olClient.f" #n " = function (q) { return fetch('/api/ol/f" #n "?q=' + q); };"

static const char HTML_ORPHANLIST[] =
    "<!doctype html><html><body>"
    "<script>"
    "const olClient = {};"
    OL_FN(0) OL_FN(1) OL_FN(2) OL_FN(3) OL_FN(4) OL_FN(5) OL_FN(6) OL_FN(7)
    "for (const t of ['a', 'b', 'c', 'd', 'e', 'f'])"
    "  olClient['get_' + t] = function (id) { return fetch('/api/ol-get/' + t + '/' + id); };"
    "olClient.get_a(1);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#undef OL_FN
#endif
