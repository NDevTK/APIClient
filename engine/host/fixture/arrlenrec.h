/* The Array-length-over-a-record document: a reply member whose example is an Array is written through its
   `length` (ECMAScript §10.4.2.4 ArraySetLength) and past it (§10.4.2.1 [[DefineOwnProperty]] step 2). The
   member's `length` is the example's, writable and neither enumerable nor configurable; a shrink deletes the
   index members at or past the new length, the example's and the one the page wrote onto the record; a write
   past the end raises it; an Object value is coerced twice; and a written length reads back the page's value.
   Chrome for Testing 155.0.8059.84, headless, the same script over a parsed object: 1.true.true.true.false.false
   .4.2.2.true. One of test_forced.c's exploring documents (its TF_DOCS table); it ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_ARRLENREC_H
#define ENGINE_HOST_FIXTURE_ARRLENREC_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_ARRLENREC[] =
    "<!doctype html><html><body>"
    "<script>"
    "(async function () {"
    "  var rec = await (await fetch('/api/arrlenrec')).json();"
    "  var l = rec.list, g = Object.getOwnPropertyDescriptor, n = 0;"
    "  l[2] = 'm';"
    "  l.length = 1;"
    "  var d = g(l, 'length');"
    "  var s = [l.length, g(l, '1') === undefined, g(l, '2') === undefined, d.writable, d.enumerable,"
    "           d.configurable];"
    "  l[3] = 'g';"
    "  s.push(l.length);"
    "  l.length = { valueOf: function () { n++; return 2; } };"
    "  s.push(l.length, n, g(l, '3') === undefined);"
    "  fetch('/api/arrlen-set?s=' + s.join('.'));"
    "})();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
