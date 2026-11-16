/* THE DETERMINISM DOCUMENT: a markup write of the decoded fragment, beside two requests whose addresses carry what
   the page reads from inputs a browser does not fix. `/api/dt-path` carries the ones this engine answers as a
   function of the path — Math.random, crypto.getRandomValues and randomUUID, performance.now, and a WeakRef whose
   target the page holds — and `/api/dt-clock` carries Date.now(), whose session start is the environment
   record's wall-clock reading, and whether the root response's `dtexp` cookie, whose Max-Age the jar resolves
   against that reading at receipt (its TF_DOCS row), is live. engine/determinism.mjs runs it, again under the first run's environment, and
   re-fires its finding's recipe, in fresh instances and compares their result documents. One of test_forced.c's exploring documents (its TF_DOCS table). It ends with
   TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_DETERMINISM_H
#define ENGINE_HOST_FIXTURE_DETERMINISM_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_DETERMINISM[] =
    "<!doctype html><html><body>"
    "<div id='dtOut'></div>"
    "<script>"
    "var dtFrag = decodeURIComponent(location.hash.slice(1));"
    "var dtBytes = new Uint8Array(8); crypto.getRandomValues(dtBytes);"
    "var dtHeld = { k: 1 }, dtRef = new WeakRef(dtHeld);"
    "var dtVals = [Math.random(), Array.prototype.join.call(dtBytes, '.'), crypto.randomUUID(),"
    "              performance.now(), dtRef.deref() === dtHeld ? 'held' : 'gone'];"
    "fetch('/api/dt-path?v=' + encodeURIComponent(dtVals.join('|')));"
    "fetch('/api/dt-clock?t=' + Date.now() + '&c=' + (document.cookie.indexOf('dtexp=1') < 0 ? 'none' : 'live'));"
    "document.getElementById('dtOut').innerHTML = dtFrag;"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
