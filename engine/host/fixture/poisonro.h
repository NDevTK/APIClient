/* The read-only-prototype document: poisonset.h's companion, with a non-writable data property in place of each
   setter, on %Array.prototype%'s first indices and on %Object.prototype% for the names this engine's records
   carry. ECMA-262 §10.1.9.2 OrdinarySetWithOwnDescriptor step 2.a refuses a write the prototype chain holds
   non-writable, so a [[Set]] where the spec defines loses the member and, from C, leaves a TypeError; a define
   (§7.3.6 CreateDataPropertyOrThrow, Web IDL §3.2.17's dictionary conversion) creates it. Each probe reports 1
   (its own value is right), 0 (wrong) or E (it threw), in a fixed order so the asynchronous ones may settle in
   any order, spelled in URL-unreserved characters. One of test_forced.c's exploring documents (its TF_DOCS
   table); it ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_POISONRO_H
#define ENGINE_HOST_FIXTURE_POISONRO_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

#define TF_POISONRO_SCRIPT \
    "(function () {" \
    "  var res = new Map(), names = ['type', 'value', 'done', 'status', 'url', 'name', 'data', 'detail', 'read'," \
    "      'written', 'index', 'input', 'groups', 'x', 'y', 'width', 'height', 'top', 'left', 'target', 'state'," \
    "      'oldURL', 'newURL', 'key', 'headers', 'href', 'id', 'quota', 'usage', 'version'];" \
    "  function freeze(o, k) {" \
    "    Object.defineProperty(o, k, { __proto__: null, value: 'RO', writable: false, configurable: true });" \
    "  }" \
    "  for (var i = 0; i < 4; i++) freeze(Array.prototype, i);" \
    "  names.forEach(function (k) { freeze(Object.prototype, k); });" \
    "  function own(o, k, v) { return Object.prototype.hasOwnProperty.call(o, k) && o[k] === v; }" \
    "  function probe(name, f) {" \
    "    try { res.set(name, f() ? '1' : '0'); } catch (e) { res.set(name, 'E'); }" \
    "  }" \
    "  var order = 'json split exec map from entries spread dom rect encode headers push req timer all body hash est dbs';" \
    "  function line() {" \
    "    var s = '';" \
    "    order.split(' ').forEach(function (k) { if (res.has(k)) s += k + '-' + res.get(k) + '.'; });" \
    "    return s;" \
    "  }" \
    "  probe('json', function () { var j = JSON.parse('{\"type\":\"t\",\"a\":[5]}'); return own(j, 'type', 't') && own(j.a, 0, 5); });" \
    "  probe('split', function () { return own('p,q'.split(','), 0, 'p'); });" \
    "  probe('exec', function () { var m = /(b)/.exec('abc'); return own(m, 0, 'b') && own(m, 'index', 1) && own(m, 'input', 'abc'); });" \
    "  probe('map', function () { return own([7].map(function (v) { return v + 1; }), 0, 8); });" \
    "  probe('from', function () { return own(Array.from('ab'), 0, 'a'); });" \
    "  probe('entries', function () { var e = Object.entries({ k: 'v' }); return own(e, 0, e[0]) && own(e[0], 1, 'v'); });" \
    "  probe('spread', function () { return own([...'xy'], 1, 'y'); });" \
    "  probe('dom', function () {" \
    "    var d = document.createElement('div'); d.id = 'pz'; document.body.appendChild(d);" \
    "    return own(document.querySelectorAll('#pz'), 0, d); });" \
    "  probe('rect', function () { var r = document.body.getBoundingClientRect().toJSON(); return Object.prototype.hasOwnProperty.call(r, 'width') && typeof r.width === 'number'; });" \
    "  probe('encode', function () {" \
    "    var r = new TextEncoder().encodeInto('hi', new Uint8Array(4)); return own(r, 'read', 2) && own(r, 'written', 2); });" \
    "  probe('headers', function () { var h = new Headers([['a', '1']]); return own([...h][0], 0, 'a'); });" \
    "  probe('push', function () { history.pushState({ __proto__: null, type: 's' }, '', '?pz=1'); return own(history.state, 'type', 's'); });" \
    "  probe('req', function () {" \
    "    var c = new AbortController(), q = new Request('/x', { __proto__: null, signal: c.signal }); c.abort(); return q.signal.aborted; });" \
    "  fetch('/api/poisonro-sync?probes=' + encodeURIComponent(line()));" \
    "  var async = 0;" \
    "  function settle(name, ok) {" \
    "    res.set(name, ok ? '1' : '0');" \
    "    if (++async === 6) fetch('/api/poisonro-async?probes=' + encodeURIComponent(line()));" \
    "  }" \
    "  setTimeout(function (a, b) { settle('timer', a === 'p' && b === 'q'); }, 0, 'p', 'q');" \
    "  Promise.all([1, 2]).then(function (v) { settle('all', own(v, 0, 1) && own(v, 1, 2)); });" \
    "  new Response('{\"type\":\"r\"}').json().then(function (j) { settle('body', own(j, 'type', 'r')); }," \
    "                                            function () { settle('body', false); });" \
    "  window.addEventListener('hashchange', function (e) { settle('hash', e.newURL.indexOf('#pz') > 0); });" \
    "  navigator.storage.estimate().then(function (e) {" \
    "    var h = Object.prototype.hasOwnProperty;" \
    "    settle('est', h.call(e, 'quota') && h.call(e, 'usage') && typeof e.quota === 'number'); }," \
    "    function () { settle('est', false); });" \
    "  var o = indexedDB.open('pz', 2);" \
    "  o.onsuccess = function () { indexedDB.databases().then(function (d) {" \
    "    var i = d.filter(function (x) { return x.name === 'pz'; })[0];" \
    "    settle('dbs', !!i && own(i, 'name', 'pz') && own(i, 'version', 2)); }, function () { settle('dbs', false); }); };" \
    "  o.onerror = function () { settle('dbs', false); };" \
    "  location.hash = 'pz';" \
    "})();"

static const char HTML_POISONRO[] =
    "<!doctype html><html><body>"
    "<script>" TF_POISONRO_SCRIPT "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
