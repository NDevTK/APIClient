/* The fork-inside-a-key-collection document: one for-in over a reply record, the record's first enumeration, with
   no branch in the loop body. The collection forks on the record's unknown prototype chain and on each link's
   unknown member count, so the worlds differ before the first key is yielded; ECMAScript §14.7.5.9
   EnumerateObjectProperties returns a property name at most once, so every world's list names each key once.
   Chrome for Testing 155.0.8059.84, headless, over the same parsed object: a-b-c. One of test_forced.c's
   exploring documents (its TF_DOCS table); it ends with TF_CANVAS_INK, which test_forced.c defines before
   including it. */
#ifndef ENGINE_HOST_FIXTURE_FORKENUMQ_H
#define ENGINE_HOST_FIXTURE_FORKENUMQ_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_FORKENUMQ[] =
    "<!doctype html><html><body>"
    "<script>"
    "(async function () {"
    "  var rec = await (await fetch('/api/forkenumq')).json(), ks = [];"
    "  fetch('/api/forkenumq-ctl?k=a-a');"
    "  for (var k in rec) ks.push(k);"
    "  fetch('/api/forkenumq-k?k=' + ks.join('-'));"
    "})();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
