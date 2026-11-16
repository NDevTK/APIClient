/* THE COMPUTED-KEY DOCUMENT: a routing table read at an attacker-chosen key. ECMAScript §13.3.2.1 Runtime
   Semantics: Evaluation of `routes[k]` reaches §10.1.8.1 OrdinaryGet at the key the fragment names, so the read
   partitions into one arm per key the table holds and one where it holds none, and each handler's request is the
   page's own act on its arm, never a drive.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_KEYFORK_H
#define ENGINE_HOST_FIXTURE_KEYFORK_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_KEYFORK[] =
    "<!doctype html><html><body>"
    "<script>"
    "var kfRoutes = { inbox: function () { fetch('/api/kf-inbox'); },"
    "                 settings: function () { fetch('/api/kf-settings'); } };"
    "var kfHandler = kfRoutes[location.hash.slice(1)];"
    "if (kfHandler) kfHandler(); else fetch('/api/kf-none');"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
