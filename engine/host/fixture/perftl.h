/* The performance timeline document: Performance Timeline, Navigation Timing and Resource Timing over this
   document's own load and fetches, each value a fact and no moment. Each string is Chrome 159.0.8154.112's, but the
   fork's second. One of test_forced.c's exploring documents (its TF_DOCS table); it ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_PERFTL_H
#define ENGINE_HOST_FIXTURE_PERFTL_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_PERFTL[] =
    "<!doctype html><html><body>"
    "<script>"
    "function ptS(u, a) { fetch(u + '?v=' + a.map(String).join('_')); }"
    "function ptT(f) { try { f(); return 'ok'; } catch (e) { return e.name; } }"
    "var ptN = performance.getEntriesByType('navigation');"
    "ptS('/api/pt-nav', [ptN.length, ptN[0].entryType, ptN[0].type, ptN[0].initiatorType, ptN[0].name === location.href,"
    "  ptN[0].startTime, ptN[0].duration, ptN[0].redirectCount, ptN[0].domComplete,"
    "  ptN[0] instanceof PerformanceResourceTiming, performance.getEntries()[0] === ptN[0],"
    "  performance.getEntriesByName(location.href)[0] === ptN[0], performance.getEntriesByType('bogus').length,"
    "  Object.prototype.toString.call(ptN[0]).slice(8, -1)]);"
    "ptS('/api/pt-legacy', [performance.timing === performance.timing, performance.timing.loadEventEnd,"
    "  performance.timing.redirectStart, typeof performance.timing.navigationStart, performance.navigation.type,"
    "  performance.navigation.TYPE_RESERVED, Object.keys(performance.toJSON()).join('.'),"
    "  Object.keys(performance.timing.toJSON()).length, ptN[0].toJSON().type]);"
    /* §5.3: an observer with an empty buffer does not end the delivery, and `buffered` beside entryTypes is
       ignored. */
    "new PerformanceObserver(function () { fetch('/api/pt-never'); }).observe({type: 'measure'});"
    "new PerformanceObserver(function (l) { ptS('/api/pt-obs', l.getEntries().map(function (e) { return e.name; })); })"
    "  .observe({entryTypes: ['mark'], buffered: true});"
    "new PerformanceObserver(function (l, o, d) { ptS('/api/pt-buffered', [l.getEntries().length, l.getEntries()[0] === ptN[0],"
    "  d.droppedEntriesCount]); }).observe({type: 'navigation', buffered: true});"
    "performance.mark('m1');"
    "ptS('/api/pt-throws', [ptT(function () { new PerformanceObserver(function () {}).observe({entryTypes: ['mark'], type: 'mark'}); }),"
    "  ptT(function () { new PerformanceObserver(function () {}).observe({}); }), ptT(function () { performance.getEntriesByType(); })]);"
    "</script>"
    /* The timeline is a path's own: each arm marks, and lists its marks and its fetch. */
    "<script>"
    "fetch('/api/perftl#f').then(function (r) { return r.json(); }).then(function (rec) {"
    "  performance.mark('at');"
    "  if (rec.flag === 'on') performance.mark('yes'); else performance.mark('no');"
    "  setTimeout(function () {"
    "    ptS('/api/pt-fork', performance.getEntriesByType('mark').map(function (e) { return e.name; }));"
    "    var e = performance.getEntriesByType('resource').filter(function (e) { return e.name.includes('/api/perftl'); });"
    "    ptS('/api/pt-res', [e.length, e[0].initiatorType, e[0].responseStatus, e[0].contentType, e[0].decodedBodySize,"
    "      e[0].transferSize - e[0].encodedBodySize, encodeURIComponent(e[0].name.slice(-7)), e[0].serverTiming.length,"
    "      Object.isFrozen(e[0].serverTiming)]);"
    "    performance.clearResourceTimings();"
    "    ptS('/api/pt-clear', [performance.getEntriesByType('resource').length, performance.getEntriesByType('mark').length > 2]);"
    "  }, 50);"
    "});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
