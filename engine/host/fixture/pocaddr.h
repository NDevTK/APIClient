/* THE PoC-ADDRESS DOCUMENT: two markup writes whose PoCs open the victim's address. paHash writes the decoded
   fragment after the page has moved its URL to /moved with pushState, so its PoC opens the address the
   navigation answered, not the rewritten one; paQuery writes the query's `q` parameter only where the fragment is
   exactly `#dev`, so its PoC's address carries the payload's tuple in the query and the gate in the fragment;
   paName writes the window's name, so its PoC opens the address under the payload as that name; paRef writes the
   decoded referrer, so its PoC opens the address from the attacker page whose address holds the payload. One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_POCADDR_H
#define ENGINE_HOST_FIXTURE_POCADDR_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_POCADDR[] =
    "<!doctype html><html><body>"
    "<div id='paHash'></div><div id='paQuery'></div><div id='paName'></div><div id='paRef'></div>"
    "<script>"
    "var paFrag = decodeURIComponent(location.hash.slice(1));"
    "if (location.hash === '#dev') {"
    "  fetch('/api/pa-dev');"
    "  document.getElementById('paQuery').innerHTML = new URLSearchParams(location.search).get('q');"
    "}"
    "document.getElementById('paName').innerHTML = window.name;"
    "document.getElementById('paRef').innerHTML = decodeURIComponent(document.referrer);"
    "history.pushState(null, '', '/moved');"
    "document.getElementById('paHash').innerHTML = paFrag;"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
