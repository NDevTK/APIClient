/* The `affixgate` document: a page's own router, which filters a list of route prefixes by `startsWith` over an unknown
   String, and an extension test by `endsWith` and `includes` over another. A String begins with two prefixes only where one
   begins the other, so each request names a set of tests some String answers together, and no other set.
   One of test_forced.c's exploring documents (its TF_DOCS table); it ends with TF_CANVAS_INK, which test_forced.c defines
   before including it. */
#ifndef ENGINE_HOST_FIXTURE_AFFIXGATE_H
#define ENGINE_HOST_FIXTURE_AFFIXGATE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_AFFIXGATE[] =
    "<!doctype html><html><body><script>"
    "var p = location.hash.slice(1), s = location.search.slice(1), i, m = '', e;"
    "var routes = ['bits/', 'store/', 'store/new/', 'subs/', 'su'];"
    "for (i = 0; i < 5; i++) if (p.startsWith(routes[i])) m += i;"
    "fetch('/api/ag-p' + m);"
    "e = (s.endsWith('.js') ? 'j' : '') + (s.endsWith('.css') ? 'c' : '') + (s.includes('js') ? 'i' : '');"
    "fetch('/api/ag-s' + e);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
