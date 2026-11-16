/* THE REQUEST-DOORS DOCUMENT: four requests whose whole address a query value supplies, one per door that is not
   `fetch()` or XMLHttpRequest: an image load, a beacon, a script load and an EventSource. In each the attacker picks
   the host, so each is a request-class finding whose fire is the request leaving the engine for the attacker's
   host, whichever door sent it. A chain of timers keeps the frontier from draining in the step that fires.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_REQUESTDOORS_H
#define ENGINE_HOST_FIXTURE_REQUESTDOORS_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_REQUESTDOORS[] =
    "<!doctype html><html><head></head><body>"
    "<div id='qdOut'></div>"
    "<script>"
    "var qdQ = new URLSearchParams(location.search);"
    "var qdImg = qdQ.get('img');"
    "if (qdImg !== null) new Image().src = qdImg;"
    "var qdBeacon = qdQ.get('beacon');"
    "if (qdBeacon !== null) navigator.sendBeacon(qdBeacon);"
    "var qdScript = qdQ.get('script');"
    "if (qdScript !== null) { var qdS = document.createElement('script'); qdS.src = qdScript;"
    "                         document.head.appendChild(qdS); }"
    "var qdEs = qdQ.get('es');"
    "if (qdEs !== null) new EventSource(qdEs);"
    "var qdTicks = 0;"
    "(function qdTick() { if (++qdTicks < 2000) setTimeout(qdTick, 0); })();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
