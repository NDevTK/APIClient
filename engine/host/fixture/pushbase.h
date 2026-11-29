/* The pushed-relative-base document: HTML §7.2.5 step 5 parses a relative URL against this Document's address,
   so after `location.hash = x` over a reply's value, `pushState(null, '', '?q=1')` keeps the path the hash write
   kept, and a pathname read after it is the page's own path in every world. Chrome for Testing 155.0.8059.84,
   headless, with the reply {"route":"/a","hash":"h"}: pbsame.
   One of test_forced.c's exploring documents (its TF_DOCS table); it ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_PUSHBASE_H
#define ENGINE_HOST_FIXTURE_PUSHBASE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_PUSHBASE[] =
    "<!doctype html><html><body>"
    "<script>"
    "(async function () {"
    "  var u = await (await fetch('/api/lhprec')).json();"
    "  var p0 = location.pathname;"
    "  location.hash = u.hash;"
    "  history.pushState(null, '', '?q=1');"
    "  fetch(location.pathname === p0 ? '/api/pbsame' : '/api/pbother');"
    "})();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
