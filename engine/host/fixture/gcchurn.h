/* THE CYCLE-CHURN DOCUMENT: a page that allocates garbage cycles at every task. It holds a live set of 400000
   objects, so every collection's trial visits far more than one step's work, then allocates 20000 two-object
   cycles per task for 100 tasks and fetches. The row reads `_heap.gcFreed`: a collection finished and freed
   churn while the page kept allocating, which a scheduler that let the page run between a trial's steps, so
   restarting every trial, would never reach. A WeakRef cannot witness it, since a WeakRef holds its target
   (quickjs.c's JSWeakRefData). One of test_forced.c's exploring documents (its TF_DOCS table). It ends with
   TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_GCCHURN_H
#define ENGINE_HOST_FIXTURE_GCCHURN_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_GCCHURN[] =
    "<!doctype html><html><body>"
    "<script>"
    "var gcKeep = [];"
    "for (var i = 0; i < 400000; i++) gcKeep.push({ i: i });"
    "var gcTicks = 0;"
    "function gcChurn() {"
    "  for (var i = 0; i < 20000; i++) { var a = {}, b = { a: a }; a.b = b; }"
    "  if (++gcTicks === 100) fetch('/api/gcchurn?kept=' + gcKeep.length);"
    "  else setTimeout(gcChurn, 0);"
    "}"
    "setTimeout(gcChurn, 0);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
