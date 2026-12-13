/* The fork-inside-an-enumeration document: a loop over a reply record whose body forks on a fresh unknown at every
   key (an absent member of the record), so each iteration mints a sibling. ECMAScript §14.7.5.9
   EnumerateObjectProperties returns a property name at most once, so every world lists each key once. Three
   accumulators separate where a repeat would come from: an Array the for-in body pushes into (p), a String local
   the for-in body appends to (s), and an Array a for-of over a literal pushes into (o). Chrome for Testing
   155.0.8059.84, headless, over the same parsed object: p=a-b-c, s=a-b-c, o=a-b-c. One of test_forced.c's
   exploring documents (its TF_DOCS table); it ends with TF_CANVAS_INK, which test_forced.c defines before
   including it. */
#ifndef ENGINE_HOST_FIXTURE_FORKENUM_H
#define ENGINE_HOST_FIXTURE_FORKENUM_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_FORKENUM[] =
    "<!doctype html><html><body>"
    "<script>"
    "(async function () {"
    "  var rec = await (await fetch('/api/forkenum')).json(), n = 0;"
    "  fetch('/api/forkenum-ctl?k=a-a');"
    "  var ks = [];"
    "  for (var k in rec) { if (rec['f' + k]) n++; ks.push(k); }"
    "  fetch('/api/forkenum-p?k=' + ks.join('-'));"
    "  var s = '';"
    "  for (var k2 in rec) { if (rec['g' + k2]) n++; s += (s ? '-' : '') + k2; }"
    "  fetch('/api/forkenum-s?k=' + s);"
    "  var os = [];"
    "  for (var k3 of ['a', 'b', 'c']) { if (rec['h' + k3]) n++; os.push(k3); }"
    "  fetch('/api/forkenum-o?k=' + os.join('-'));"
    "})();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
