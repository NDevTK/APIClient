/* THE PROTO-BODY DOCUMENT: the page puts accessors named `body` and `stream` (two fields of the engine's reply
   record) and `endings` (a BlobPropertyBag member) on Object.prototype, counting each call. It builds a Blob
   from an empty bag, whose Web IDL conversion reads `endings` once from the bag through its prototype, then
   fetches a reply test_forced.c builds as qjs_provide builds the trusted zone's (engine_reply_record over the
   record's JSON text and its bytes), and reports the text's length with the counts. A browser reports `body`'s
   and `stream`'s as 0 and `endings`' as 1. It also constructs a CustomEvent and a MessageEvent while
   Event.prototype's prototype is a Proxy counting [[Set]] traps, and reports the count with the events' detail
   and data, and whether a CustomEvent subclass's instance is one: a browser reports 0, 3, 7 and 1. One of
   test_forced.c's exploring documents. It ends with
   TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_PROTOBODY_H
#define ENGINE_HOST_FIXTURE_PROTOBODY_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_PROTOBODY[] =
    "<!doctype html><html><body>"
    "<script>"
    "var pbSets = 0, pbGets = 0, pbStream = 0, pbEndings = 0;"
    "Object.defineProperty(Object.prototype, 'body', { configurable: true,"
    "  get: function () { pbGets++; return undefined; }, set: function (v) { pbSets++; } });"
    "Object.defineProperty(Object.prototype, 'stream', { configurable: true,"
    "  get: function () { pbStream++; return undefined; } });"
    "Object.defineProperty(Object.prototype, 'endings', { configurable: true,"
    "  get: function () { pbEndings++; return undefined; } });"
    "var pbBlob = new Blob(['pb'], {});"
    "var pbTraps = 0, pbTrap = { set: function (t, k, v, r) { pbTraps++; return Reflect.set(t, k, v, r); } };"
    "class PbCustom extends CustomEvent {}"
    "var pbSub = new PbCustom('pb') instanceof PbCustom ? 1 : 0;"
    "Object.setPrototypeOf(Event.prototype, new Proxy(Object.prototype, pbTrap));"
    "var pbCe = new CustomEvent('pb', { detail: 3 }), pbMe = new MessageEvent('message', { data: 7 });"
    "Object.setPrototypeOf(Event.prototype, Object.prototype);"
    "fetch('/api/pb-owed').then(function (r) { return r.text(); })"
    "  .then(function (t) { fetch('/api/pb-done?b=' + t.length + '&s=' + pbSets + '&g=' + pbGets +"
    "                            '&t=' + pbStream + '&e=' + pbEndings + '&z=' + pbBlob.size +"
    "                            '&p=' + pbTraps + '&c=' + pbCe.detail + '&m=' + pbMe.data + '&i=' + pbSub); });"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
