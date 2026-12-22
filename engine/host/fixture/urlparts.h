/* The parts of a URL parsed from an unknown address (URL §6.1), read through a URL object. A part that is one component
   of the page's address is that component's own getter: `new URL(location.href).hash` and `location.hash` are one
   value, so the page's comparison of the second is decided by its comparison of the first, for the pathname, the
   search, the hash and a parameter alike. A part the page wrote between two unknown parts is known, in the URL's
   members and in searchParams's get, getAll, has and iteration. A path joined of page bytes and the address's path is
   neither, and is explored as its own. One of test_forced.c's exploring documents (its TF_DOCS table); it ends with
   TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_URLPARTS_H
#define ENGINE_HOST_FIXTURE_URLPARTS_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_URLPARTS[] =
    "<!doctype html><html><body><p id=upH></p><script>"
    "var upU = new URL(location.href), upO = location.origin;"
    "if (upU.pathname === '/up/path') fetch('/api/up-path?same=' + (location.pathname === '/up/path'));"
    "if (upU.search === '?up=1') fetch('/api/up-search?same=' + (location.search === '?up=1'));"
    "if (upU.hash === '#up') fetch('/api/up-hash?same=' + (location.hash === '#up'));"
    "if (upU.searchParams.get('r') === 'one')"
    "  fetch('/api/up-param?same=' + (new URLSearchParams(location.search).get('r') === 'one' ? 'true' : 'false'));"
    "var upK = new URL(upO + '/known/dir' + location.search + location.hash);"
    "fetch('/api/up-known?h=' + upK.host + '&p=' + upK.pathname);"
    "var upQ = new URL(upO + location.pathname + '?k=1&k=2' + location.hash), upS = upQ.searchParams;"
    "fetch('/api/up-query?s=' + encodeURIComponent(upQ.search) + '&g=' + upS.get('k') + '&a=' +"
    "  upS.getAll('k').join('.') + '&i=' + Array.from(upS).join('.') + '&n=' + upS.has('no'));"
    "if (new URL(upO + '/x' + location.pathname).pathname === '/x/mixed') fetch('/api/up-mixed');"
    "upH.innerHTML = decodeURIComponent(upU.hash.slice(1));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
