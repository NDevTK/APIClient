/* The Location hash-path document: HTML §7.2.4's hash setter writes the fragment of a copy of this Document's
   address, so the destination's other members are the address's. A pathname read after `location.hash = x` over
   a reply's value is the page's own path in every world, and after a pushed route read out of a reply, a literal
   hash write keeps the pathname's dependence on the route. Chrome for Testing 155.0.8059.84, headless, with the
   reply {"route":"/a","hash":"h"}: lhpsame, then lhpbase.
   One of test_forced.c's exploring documents (its TF_DOCS table); it ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_LOCHASHPATH_H
#define ENGINE_HOST_FIXTURE_LOCHASHPATH_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_LOCHASHPATH[] =
    "<!doctype html><html><body>"
    "<script>"
    "(async function () {"
    "  var u = await (await fetch('/api/lhprec')).json();"
    "  var p0 = location.pathname;"
    "  location.hash = u.hash;"
    "  fetch(location.pathname === p0 ? '/api/lhpsame' : '/api/lhpother');"
    "  history.pushState(null, '', u.route);"
    "  location.hash = 'lit';"
    "  fetch(location.pathname === '/a' ? '/api/lhpbase' : '/api/lhpbaseother');"
    "})();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
