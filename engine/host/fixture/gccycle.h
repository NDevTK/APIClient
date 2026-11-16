/* The cycle-garbage document: a page that holds 300000 live objects, drops a 300000-node doubly linked ring that
   nothing names, and keeps running. It allocates 20000 small cycles per task for 100 tasks and fetches; the rows
   read `_heap.gcFreed` for the ring's collection, since a WeakRef holds its target and cannot witness it. The live
   set sizes the scan and the ring sizes the freeing, each far above one collector step. The live set is 300
   arrays of 1000, so no one object's edges reach a step's budget and a step's work is the phase's and not one
   array's. One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_GCCYCLE_H
#define ENGINE_HOST_FIXTURE_GCCYCLE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_GCCYCLE[] =
    "<!doctype html><html><body>"
    "<script>"
    "var gyKeep = [], gyKept = 0;"
    "for (var c = 0; c < 300; c++) {"
    "  var gyRow = [];"
    "  for (var i = 0; i < 1000; i++) { gyRow.push({ i: i }); gyKept++; }"
    "  gyKeep.push(gyRow);"
    "}"
    "(function () {"
    "  var head = { n: 0 }, p = head;"
    "  for (var i = 1; i < 300000; i++) { var q = { n: i, prev: p }; p.next = q; p = q; }"
    "  p.next = head; head.prev = p;"
    "})();"
    "var gyTicks = 0;"
    "function gyTick() {"
    "  for (var i = 0; i < 20000; i++) { var a = {}, b = { a: a }; a.b = b; }"
    "  if (++gyTicks === 100) fetch('/api/gccycle?kept=' + gyKept);"
    "  else setTimeout(gyTick, 0);"
    "}"
    "setTimeout(gyTick, 0);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
