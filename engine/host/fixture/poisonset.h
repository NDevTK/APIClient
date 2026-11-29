/* THE POISONED-SETTER DOCUMENT: a page that puts setters on %Array.prototype%'s first indices and on
   %Object.prototype% for the names this engine's records carry, then runs timers, a child navigable, history and
   hash navigation, fetch bodies, the DOM and the ECMAScript builtins whose steps are CreateDataPropertyOrThrow
   (ECMA-262 §7.3.6). A browser fills its own lists and every record it hands out by [[DefineOwnProperty]], so no
   setter runs; a setter that does is logged by name. Each probe reports 1 (its value is right), 0 (wrong) or E
   (it threw), so an unbuilt API costs its own probe only, in a fixed order so the asynchronous four may settle in
   any order, and spelled in URL-unreserved characters so the report's query carries it unencoded. The page's own writes go to a string and a Map, which no prototype setter sees, and its descriptors
   have a null prototype, since §6.2.6.5 ToPropertyDescriptor's HasProperty would find the poisoned `value`. One of
   test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines
   before including it. */
#ifndef ENGINE_HOST_FIXTURE_POISONSET_H
#define ENGINE_HOST_FIXTURE_POISONSET_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

#define TF_POISONSET_SCRIPT \
    "(function () {" \
    "  var log = '', res = new Map(), names = ['type', 'value', 'done', 'status', 'url', 'name', 'data'," \
    "      'detail', 'read', 'written', 'index', 'input', 'groups', 'x', 'y', 'width', 'height', 'top', 'left'," \
    "      'target', 'state', 'oldURL', 'newURL', 'key', 'headers', 'href', 'id', 'length'];" \
    "  function poison(o, k) {" \
    "    Object.defineProperty(o, k, { __proto__: null, set: function () { log += String(k) + '.'; }, configurable: true });" \
    "  }" \
    "  for (var i = 0; i < 4; i++) poison(Array.prototype, i);" \
    "  names.forEach(function (k) { poison(Object.prototype, k); });" \
    "  function probe(name, f) {" \
    "    try { res.set(name, f() ? '1' : '0'); } catch (e) { res.set(name, 'E'); }" \
    "  }" \
    "  var order = 'json split exec map from entries spread dom rect encode headers push frame timer all body hash';" \
    "  function line() {" \
    "    var s = '';" \
    "    order.split(' ').forEach(function (k) { if (res.has(k)) s += k + '-' + res.get(k) + '.'; });" \
    "    return s;" \
    "  }" \
    "  probe('json', function () {" \
    "    var j = JSON.parse('{\"type\":\"t\",\"a\":[5,6]}'); return j.type === 't' && j.a[0] === 5; });" \
    "  probe('split', function () { return 'p,q'.split(',')[0] === 'p'; });" \
    "  probe('exec', function () { var m = /(b)/.exec('abc'); return m[0] === 'b' && m[1] === 'b' && m.index === 1; });" \
    "  probe('map', function () { return [7].map(function (v) { return v + 1; })[0] === 8; });" \
    "  probe('from', function () { return Array.from('ab')[0] === 'a'; });" \
    "  probe('entries', function () { var e = Object.entries({ k: 'v' })[0]; return e[0] === 'k' && e[1] === 'v'; });" \
    "  probe('spread', function () { return [...'xy'][1] === 'y'; });" \
    "  probe('dom', function () {" \
    "    var d = document.createElement('div'); d.id = 'pz'; document.body.appendChild(d);" \
    "    return document.querySelectorAll('#pz')[0] === d; });" \
    "  probe('rect', function () { var r = document.body.getBoundingClientRect().toJSON(); return typeof r.width === 'number'; });" \
    "  probe('encode', function () {" \
    "    var r = new TextEncoder().encodeInto('hi', new Uint8Array(4)); return r.read === 2 && r.written === 2; });" \
    "  probe('headers', function () { var h = new Headers([['a', '1']]); return [...h][0][0] === 'a'; });" \
    "  probe('push', function () { history.pushState({ type: 's' }, '', '?pz=1'); return history.state.type === 's'; });" \
    "  probe('frame', function () {" \
    "    var f = document.createElement('iframe'); f.srcdoc = '<p>c</p>'; document.body.appendChild(f);" \
    "    return window.length === 1; });" \
    "  fetch('/api/poisonset-sync?probes=' + encodeURIComponent(line()) + '&setters=' + encodeURIComponent(log || 'none'));" \
    "  var async = 0;" \
    "  function settle(name, ok) {" \
    "    res.set(name, ok ? '1' : '0');" \
    "    if (++async === 4)" \
    "      fetch('/api/poisonset-async?probes=' + encodeURIComponent(line()) + '&setters=' + encodeURIComponent(log || 'none'));" \
    "  }" \
    "  setTimeout(function (a, b) { settle('timer', a === 'p' && b === 'q'); }, 0, 'p', 'q');" \
    "  Promise.all([1, 2]).then(function (v) { settle('all', v[0] === 1 && v[1] === 2); });" \
    "  new Response('{\"type\":\"r\"}').json().then(function (j) { settle('body', j.type === 'r'); }," \
    "                                            function () { settle('body', false); });" \
    "  window.addEventListener('hashchange', function (e) { settle('hash', e.newURL.indexOf('#pz') > 0); });" \
    "  location.hash = 'pz';" \
    "})();"

static const char HTML_POISONSET[] =
    "<!doctype html><html><body>"
    "<script>" TF_POISONSET_SCRIPT "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
