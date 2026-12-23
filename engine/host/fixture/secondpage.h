/* A page that moves itself to a second one of its own site, both reading their address. The first hands its own query on, so
   the second's comes from the attack's address; the second's path is the first's word, and no attack that opens the first
   chooses it. The second is declared a page of the application, and what it does with its own address is searched there. */
#ifndef ENGINE_HOST_FIXTURE_SECONDPAGE_H
#define ENGINE_HOST_FIXTURE_SECONDPAGE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_SECONDPAGE[] =
    "<!doctype html><html><body><script>"
    "fetch('/api/sp-first?p=' + location.pathname);"
    "location.href = '/secondpage-b' + location.search + '#spFrag';"
    "</script>" TF_CANVAS_INK "</body></html>";

/* The document at /secondpage-b. */
static const char SECONDPAGE_B[] =
    "<!doctype html><html><body><div id='spQuery'></div><div id='spFrag'></div><script>"
    "fetch('/api/sp-second?p=' + location.pathname + '&f=' + location.hash.slice(1));"
    "document.getElementById('spQuery').innerHTML = decodeURIComponent(location.search.slice(1));"
    "document.getElementById('spFrag').outerHTML = decodeURIComponent(location.hash.slice(1));"
    "</script></body></html>";

#endif
