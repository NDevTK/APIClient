/* THE PoC-ADDRESS DOCUMENT: two markup writes whose PoCs open the victim's address. paHash writes the decoded
   fragment; paQuery writes the query's `q` parameter only where the fragment is exactly `#dev`, so its PoC's
   address carries the payload's tuple in the query and the gate in the fragment. Nothing in the page sets either
   component. One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_POCADDR_H
#define ENGINE_HOST_FIXTURE_POCADDR_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_POCADDR[] =
    "<!doctype html><html><body>"
    "<div id='paHash'></div><div id='paQuery'></div>"
    "<script>"
    "document.getElementById('paHash').innerHTML = decodeURIComponent(location.hash.slice(1));"
    "if (location.hash === '#dev') {"
    "  fetch('/api/pa-dev');"
    "  document.getElementById('paQuery').innerHTML = new URLSearchParams(location.search).get('q');"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
