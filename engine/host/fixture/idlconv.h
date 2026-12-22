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
    /* HTML §9.1 MessageEvent's `sequence<MessagePort> ports` and `MessageEventSource? source`, in the dictionary and
       in initMessageEvent, whose omitted arguments take the IDL's defaults. */
    "var icP = new MessageChannel().port1;"
    "function icM(p, s) { return function () { return new MessageEvent('m', {ports: p, source: s}).ports.length; }; }"
    "function icV(f) { try { return f(); } catch (e) { return e.name; } }"
    "icS('/api/ic-msgev', [icM(new Set([icP])), icM(null), icM({length: 1, 0: icP}), icM([{}]), icM(undefined, {}),"
    "  icM([icP], window), function () { var e = new MessageEvent('m', {data: 1, origin: 'x'});"
    "    e.initMessageEvent('n', undefined, undefined, undefined, undefined, undefined, undefined, new Set([icP]));"
    "    return JSON.stringify([e.data, e.origin, e.lastEventId, e.source, e.ports.length]); }].map(icV).join('|'));"
    /* DOM §2.2: initEvent and the two legacy setters, whose type is boolean. */
    "var icI = new Event('x', {cancelable: true}); icI.returnValue = ''; icI.cancelBubble = 'a';"
    "icS('/api/ic-legacy', [icI.defaultPrevented, icI.cancelBubble, (icI.initEvent('y'), icI.defaultPrevented), icI.type].join());"
    "</script>"
    "<iframe></iframe>"
    /* Web IDL §3.7.6: a Window attribute's getter answers about its receiver, and CSSOM View §10's pageX about the
       event's view. */
    "<script>"
    "icS('/api/ic-window', ['document', 'customElements', 'screen', 'crypto', 'history', 'performance', 'location',"
    "  'navigator', 'menubar'].map(function (k) { var v = Object.getOwnPropertyDescriptor(window, k).get.call(frames[0]);"
    "  return v === frames[0][k] && v !== window[k] ? 1 : 0; }).join('') + icV(function () {"
    "  return Object.getOwnPropertyDescriptor(window, 'document').get.call({}); }) +"
    "  (Object.getOwnPropertyDescriptor(window, 'document').get.call() === document));"
    "icS('/api/ic-pagex', Object.getOwnPropertyDescriptor(frames[0].MouseEvent.prototype, 'pageX').get.call("
    "  new MouseEvent('x', {clientX: 5, view: window})));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
