/* Three parts of an event's dispatch that a page's handlers depend on: DOM §2.9's invoke step 11, which gives a
   trusted `animationend` that found no listener on an element a second pass there as `webkitAnimationEnd`; HTML
   §8.1.8.1's steps 3.7.1 to 3.7.4, which make an inline handler that does not parse null and report its SyntaxError
   at the Window, once; and an Indexed Database request's `error` event, which bubbles to its transaction and its
   connection, as the `abort` event it causes does. Every value is Chrome 159.0.8154.112's for this page.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_EVENTSECOND_H
#define ENGINE_HOST_FIXTURE_EVENTSECOND_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_EVENTSECOND[] =
    "<!doctype html><html><head><style>@keyframes esk { from { opacity: 0 } }"
    ".es { animation: esk 1ms; }</style></head><body>"
    "<script>"
    "var esErr = [];"
    "window.onerror = function (m, f, l, c, e) { esErr.push(e.constructor.name); };"
    "</script>"
    "<div id='esOld' class='es'>a</div><div id='esNew' class='es'>b</div>"
    "<b id='esBad' onclick='}'>c</b><b id='esGet' onclick='x y'>d</b>"
    "<script>"
    "function esId(id) { return document.getElementById(id); }"
    "esId('esOld').onwebkitanimationend = function (e) { fetch('/api/es/legacy?t=' + e.type); };"
    "var esBoth = [];"
    "esId('esNew').addEventListener('webkitAnimationEnd', function (e) { esBoth.push('w'); });"
    "esId('esNew').addEventListener('animationend', function (e) {"
    "  esBoth.push('s'); setTimeout(function () { fetch('/api/es/both?l=' + esBoth.join('.')); }, 0);"
    "});"
    "esId('esBad').click(); esId('esBad').click(); esErr.push(esId('esGet').onclick);"
    "fetch('/api/es/inline?l=' + esErr.join('.'));"
    "var esLog = [], esOpen = indexedDB.open('es', 1);"
    "function esSay(n) { return function (e) { esLog.push(n + e.eventPhase + e.target.constructor.name.slice(3, 5)); }; }"
    "esOpen.onupgradeneeded = function () { esOpen.result.createObjectStore('s'); };"
    "esOpen.onsuccess = function () {"
    "  var db = esOpen.result, tx = db.transaction('s', 'readwrite'), s = tx.objectStore('s');"
    "  db.addEventListener('error', esSay('c'), true);"
    "  db.onerror = esSay('d'); tx.onerror = esSay('t'); tx.onabort = esSay('t');"
    "  db.onabort = function (e) { esSay('d')(e); fetch('/api/es/idb?l=' + esLog.join('.')); };"
    "  s.add(1, 1); s.add(2, 1).onerror = esSay('r');"
    "};"
    /* The connection's handler that one world replaces before the request fails. */
    "var ewArm = 'kept', ewOpen = indexedDB.open('ew', 1);"
    "ewOpen.onupgradeneeded = function () { ewOpen.result.createObjectStore('s'); };"
    "ewOpen.onsuccess = function () {"
    "  var db = ewOpen.result, s;"
    "  db.onerror = function (e) { fetch('/api/es/world?h=' + ewArm + '_first' + e.target.constructor.name.slice(3, 5)); };"
    "  if (location.hash.length > 3) {"
    "    ewArm = 'set'; db.onerror = function (e) { fetch('/api/es/world?h=' + ewArm + '_second' + e.eventPhase); };"
    "  }"
    "  s = db.transaction('s', 'readwrite').objectStore('s'); s.add(1, 1); s.add(2, 1);"
    "};"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
