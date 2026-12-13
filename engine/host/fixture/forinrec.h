/* The for-in-over-a-record document: ECMAScript §14.7.5.9 EnumerateObjectProperties over a reply record, as the
   receiver and as a prototype. The first loop deletes a member before it is processed, which the enumeration
   ignores; the second enumerates an object whose prototype is the record. Chrome for Testing 155.0.8059.84,
   headless, over the same parsed object: k=a-c, p=z-a-c. One of test_forced.c's exploring documents (its TF_DOCS
   table); it ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_FORINREC_H
#define ENGINE_HOST_FIXTURE_FORINREC_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_FORINREC[] =
    "<!doctype html><html><body>"
    "<script>"
    "(async function () {"
    "  var rec = await (await fetch('/api/forinrec')).json();"
    "  var ks = [], ps = [];"
    "  for (var k in rec) { if (k === 'a') delete rec.b; ks.push(k); }"
    "  var o = Object.create(rec); o.z = 1;"
    "  for (var p in o) ps.push(p);"
    "  fetch('/api/forinrec-set?k=' + ks.join('-') + '&p=' + ps.join('-'));"
    "})();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
