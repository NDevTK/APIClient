/* The Web IDL document: what a page observes of an interface's members and of a conversion over values it wrote
   itself. Each statement sends one string, and each string is Chrome 159.0.8154.112's. One of test_forced.c's
   exploring documents (its TF_DOCS table); it ends with TF_CANVAS_INK, which test_forced.c defines before
   including it. */
#ifndef ENGINE_HOST_FIXTURE_IDLCONV_H
#define ENGINE_HOST_FIXTURE_IDLCONV_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_IDLCONV[] =
    "<!doctype html><html><body>"
    "<script>"
    "function icT(f) { try { f(); return 'ok'; } catch (e) { return e.name; } }"
    "function icS(u, v) { fetch(u + '?v=' + encodeURIComponent(v)); }"
    /* §3.2.19 Callback function types at a required position. */
    "icS('/api/ic-callback', [function () { requestAnimationFrame(undefined); },"
    "  function () { new MutationObserver(undefined); }, function () { new ResizeObserver(); },"
    "  function () { requestIdleCallback(undefined); }, function () { new IntersectionObserver(null); }"
    " ].map(icT).join());"
    /* §3.7.5 to §3.7.7: an interface's members are enumerable, and §3.4.10 [LegacyUnforgeable] isTrusted is each
       event's own. `d` names a descriptor's flags. */
    "function icD(o, k) { var d = Object.getOwnPropertyDescriptor(o, k); return d ? (d.get ? 'a' : 'v') +"
    "  (d.writable ? 'w' : '') + (d.enumerable ? 'e' : '') + (d.configurable ? 'c' : '') : 'none'; }"
    "var icE = new MouseEvent('x'), icK = []; for (var icX in icE) icK.push(icX);"
    "icS('/api/ic-forin', ['isTrusted', 'pageX', 'view', 'type', 'preventDefault', 'NONE', 'initEvent', 'constructor']"
    "  .map(function (k) { return icK.includes(k) ? 1 : 0; }).join(''));"
    "icS('/api/ic-desc', [[Event.prototype, 'type'], [Event.prototype, 'composedPath'], [Event, 'AT_TARGET'],"
    "  [Event.prototype, 'isTrusted'], [icE, 'isTrusted'], [Request.prototype, 'url'], [Request.prototype, 'clone'],"
    "  [Response.prototype, 'body'], [Response, 'error'], [ProgressEvent.prototype, 'loaded'], [WebSocket, 'OPEN'],"
    "  [Node.prototype, 'TEXT_NODE']].map(function (a) { return icD(a[0], a[1]); }).join());"
    "icS('/api/ic-trusted', [JSON.stringify(new Event('x')), Object.getOwnPropertyDescriptor(icE, 'isTrusted').get ==="
    "  Object.getOwnPropertyDescriptor(new MouseEvent('y'), 'isTrusted').get, icT(function () {"
    "  Object.defineProperty(icE, 'isTrusted', {value: true}); }), Object.keys(icE).join(), Object.keys(Event.prototype).join()].join('|'));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
