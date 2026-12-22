/* A request body sent through each door that takes one: fetch (Fetch §5.6), XMLHttpRequest (XHR §3.5.6), sendBeacon
   (Beacon §3.1) and a form's submission in each enctype (HTML §4.10.22.3) into a child navigable, so the page stays.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_BODYDOORS_H
#define ENGINE_HOST_FIXTURE_BODYDOORS_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_BODYDOORS[] =
    "<!doctype html><html><body>"
    "<iframe name=bd1></iframe><iframe name=bd2></iframe><iframe name=bd3></iframe>"
    "<form id=bdUrl target=bd1 method=post action='/api/bd/form-url'><input name=k value=v></form>"
    "<form id=bdMulti target=bd2 method=post enctype='multipart/form-data' action='/api/bd/form-multi'><input name=k value=v></form>"
    "<form id=bdText target=bd3 method=post enctype='text/plain' action='/api/bd/form-text'><input name=k value=v></form>"
    "<script>"
    "fetch('/api/bd/fetch', { method: 'POST', body: 'k=v' });"
    "var x = new XMLHttpRequest(); x.open('POST', '/api/bd/xhr'); x.send(new URLSearchParams({ k: 'v' }));"
    "navigator.sendBeacon('/api/bd/beacon', 'k=v');"
    "bdUrl.submit(); bdMulti.submit(); bdText.submit();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
