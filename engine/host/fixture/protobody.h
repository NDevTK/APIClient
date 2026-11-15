/* THE PROTO-BODY DOCUMENT: the page puts an accessor named `body` on Object.prototype, counting each call of its
   getter and its setter, then fetches a reply test_forced.c builds as qjs_provide builds the trusted zone's
   (engine_reply_record over the record's JSON text and its bytes) and reports the text's length with both
   counts. The record is the engine's own object, and the page's own run reads `body` on no plain object, so a
   browser reports both counts as 0. One of test_forced.c's exploring documents. It ends with TF_CANVAS_INK,
   which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_PROTOBODY_H
#define ENGINE_HOST_FIXTURE_PROTOBODY_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_PROTOBODY[] =
    "<!doctype html><html><body>"
    "<script>"
    "var pbSets = 0, pbGets = 0;"
    "Object.defineProperty(Object.prototype, 'body', { configurable: true,"
    "  get: function () { pbGets++; return undefined; }, set: function (v) { pbSets++; } });"
    "fetch('/api/pb-owed').then(function (r) { return r.text(); })"
    "  .then(function (t) { fetch('/api/pb-done?b=' + t.length + '&s=' + pbSets + '&g=' + pbGets); });"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
