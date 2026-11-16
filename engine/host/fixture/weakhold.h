/* THE WEAK-HOLD DOCUMENT: a WeakRef and a FinalizationRegistry cell over targets nothing else names, asked after
   tasks that allocate enough to owe collections. A WeakRef and a cell hold their targets (quickjs.c's
   JSWeakRefData), so the collector a heap's flows share decides nothing a page reads: deref() answers the
   target and the cleanup callback never runs, in every flow. One of test_forced.c's exploring documents (its
   TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_WEAKHOLD_H
#define ENGINE_HOST_FIXTURE_WEAKHOLD_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_WEAKHOLD[] =
    "<!doctype html><html><body>"
    "<script>"
    "var whReg = new FinalizationRegistry(function (h) { fetch('/api/whclean?h=' + h); });"
    "var whRef = (function () { var t = { k: 1 }; whReg.register({ c: 1 }, 'cell'); return new WeakRef(t); })();"
    "var whTicks = 0;"
    "function whTick() {"
    "  for (var i = 0; i < 20000; i++) { var a = {}, b = { a: a }; a.b = b; }"
    "  if (++whTicks < 20) { setTimeout(whTick, 0); return; }"
    "  var t = whRef.deref();"
    "  fetch('/api/whref?v=' + (t === undefined ? 'gone' : 'held' + t.k));"
    "}"
    "setTimeout(whTick, 0);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
