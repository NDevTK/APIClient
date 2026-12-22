/* The stored token document: a load carrying a fragment saves it, and a later load sends it in a POST's header and body
   (fixture/storedreq.h).
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_STOREDTOKEN_H
#define ENGINE_HOST_FIXTURE_STOREDTOKEN_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_STOREDTOKEN[] =
    "<!doctype html><html>"
    "<body>"
    "<script>"
    "var srTok = localStorage.getItem('srTok');"
    "if (srTok !== null) {"
    "  fetch('/api/sr-sync', { method: 'POST', headers: { 'X-Sr-Tok': srTok }, body: srTok });"
    "} else if (location.hash.length > 1) {"
    "  localStorage.setItem('srTok', decodeURIComponent(location.hash.slice(1)));"
    "  fetch('/api/sr-tok-saved');"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
