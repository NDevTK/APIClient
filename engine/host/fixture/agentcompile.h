/* The agent-compile document (its TF_DOCS row runs it under a RAM share that sells every member it can): a page loads
   long scripts beside a worker that has work of its own at each compile, and each script reads the fragment, an
   attacker source. The first world to reach a script compiles it over several rests; a member rebuilt after its sale
   finds the compile held and rests nowhere in it, and its worker still runs at the points its recording ran it
   (solver/flow.c's flow_agent_mid_unit).
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_AGENTCOMPILE_H
#define ENGINE_HOST_FIXTURE_AGENTCOMPILE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_AGENTCOMPILE[] =
    "<!doctype html><html><body>"
    "<script>"
    "var acKept = [], acSeen = 0, acRow = 0;"
    "var acWorker = new Worker(URL.createObjectURL(new Blob(["
    "  'var n = 0, s = 0; (function tick() { for (var i = 0; i < 3000; i++) s += i;'"
    "  + ' postMessage(++n); if (n < 60) setTimeout(tick, 0); })();'"
    "], { type: 'text/javascript' })));"
    "acWorker.onmessage = function (e) { acSeen = e.data; };"
    "function acNext() {"
    "  if (acRow === 4) { fetch('/api/ac-rows?n=' + acRow); return; }"
    "  var el = document.createElement('script'), k = acRow++;"
    "  el.src = URL.createObjectURL(new Blob(["
    "    'function acLong' + k + '() { var a = 0;' + new Array(30000).join('a += ' + k + ';') + 'return a; }'"
    "    + 'for (var i = 0; i < 3000; i++) acKept.push({ row: ' + k + ', i: i });'"
    "    + 'if (location.hash === \"#ac' + k + '\") fetch(\"/api/ac-arm?k=' + k + '\");'"
    "  ], { type: 'text/javascript' }));"
    "  el.onload = function () { setTimeout(acNext, 0); };"
    "  document.body.appendChild(el);"
    "}"
    "acNext();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
