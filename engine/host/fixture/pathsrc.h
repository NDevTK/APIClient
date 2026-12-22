/* The path as an attacker source (frame/location.c), read by `pathname`, `href` and `document.URL`. A route the page
   compares it with is explored, a decoded path reaching innerHTML is solved, and its PoC states that the server must
   answer the address with this document, which a PoC in the hash beside it does not. The query is still the query's
   through `new URL(location.href)`, solved there too. A path the page itself wrote is its own and forks nothing, and
   one a `?`-only replaceState kept is still the attacker's. One of test_forced.c's exploring documents (its TF_DOCS
   table); it ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_PATHSRC_H
#define ENGINE_HOST_FIXTURE_PATHSRC_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_PATHSRC[] =
    "<!doctype html><html><body><p id=psp></p><p id=psh></p><p id=psq></p><script>"
    "if (location.pathname === '/admin/panel') fetch('/api/ps-admin?at=' + location.pathname);"
    "if (document.URL.indexOf('/from-url') > 0) fetch('/api/ps-url');"
    "var psv = new URL(location.href).searchParams.get('q');"
    "if (psv === 'go') fetch('/api/ps-query');"
    "psp.innerHTML = decodeURIComponent(location.pathname.slice(1));"
    "psq.innerHTML = psv;"
    "psh.innerHTML = decodeURIComponent(location.hash.slice(1));"
    "history.replaceState(null, '', '?kept');"
    "if (location.pathname === '/kept/path') fetch('/api/ps-kept');"
    "history.pushState(null, '', '/own/route');"
    "fetch('/api/ps-own?p=' + location.pathname + '&eq=' + (location.pathname === '/own/other'));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
