/* THE RECORD-MISS DOCUMENT: members a record an inline script published (solver/absent.c) does not hold, read
   four ways. `rmO` (a top-level `var`) and `rmApp.state` (a record behind a global) are serialized by
   JSON.stringify, whose §25.5.4.2 SerializeJSONProperty step 2.a reads `toJSON` off each: the member is absent,
   so its unknown's example is `undefined` and the observed world takes step 2.b's not-callable arm, and a
   concrete root's serialization is a String in every world that arm stands for.
   `__RMCONFIG__.admin` is a field the served record lacks and a later script reads: it forks. `__RMCONFIG__.b`
   is deleted by the page; read in the task that deleted it (the second inline script runs in the parser's same
   task), the absence is the program's own write, and read by a timer it is an assumed arm. One of
   test_forced.c's exploring documents (TF_DOCS); it ends with TF_CANVAS_INK, which test_forced.c defines before
   including it. */
#ifndef ENGINE_HOST_FIXTURE_RECORDMISS_H
#define ENGINE_HOST_FIXTURE_RECORDMISS_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_RECORDMISS[] =
    "<!doctype html><html><body>"
    "<script>"
    "var rmO = { a: 1 };"
    "window.rmApp = { state: { a: 2 } };"
    "window.__RMCONFIG__ = { api: 'x', b: 1 };"
    "delete __RMCONFIG__.b;"
    "var rmS = JSON.stringify(rmO), rmT = JSON.stringify(rmApp.state);"
    "fetch('/api/rm-json?o=' + typeof rmS + '&s=' + typeof rmT);"
    "if (typeof rmS !== 'string') fetch('/api/rm-nostr');"
    "fetch('/api/rm-parse?o=' + JSON.parse(rmS).a + '&s=' + JSON.parse(rmT).a);"
    "if (__RMCONFIG__.b) fetch('/api/rm-del-same-t'); else fetch('/api/rm-del-same-f');"
    "</script>"
    "<script>"
    "if (__RMCONFIG__.admin) fetch('/api/rm-cfg-admin'); else fetch('/api/rm-cfg-user');"
    "setTimeout(function () {"
    "  if (__RMCONFIG__.b) fetch('/api/rm-del-later-t'); else fetch('/api/rm-del-later-f'); }, 0);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
