/* The shared-array storage document: five arrays created before a fork over an absent reply member, so both arms
   share them. The observed arm (the member absent) empties one, deletes an element of one, writes one past its end,
   shortens one and makes an element of one an accessor; the forced arm changes none. Each arm then appends to every
   array in each of four timer tasks, so a world appends after the scheduler has switched between the two, and
   reports what each array holds: its own writes and nothing of the other's. The appends also hold the path's work
   to its own history: an array the other arm turned into properties, or one put back so, is appended to by other
   steps, and a world rebuilt from its recipe then stands at another clock than the one it recorded. TF_DOCS runs it
   twice, over its own addresses each: `arrstore`, and `arrstoresale` at the smallest RAM share, whose worlds are
   sold and rebuilt. It ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_ARRSTORE_H
#define ENGINE_HOST_FIXTURE_ARRSTORE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

/* The document over the reply at /api/<api>, whose arrays it reports at /api/<api>-k. */
#define ARRSTORE_HTML(api) \
    "<!doctype html><html><body>" \
    "<script>" \
    "(async function () {" \
    "  var rec = await (await fetch('/api/" api "')).json();" \
    "  var s = {a: [1], b: [1, 2, 3], c: [1], d: [1, 2, 3], e: [1, 2]}, k = ['a', 'b', 'c', 'd', 'e'];" \
    "  if (!rec.flag) { s.a.pop(); delete s.b[0]; s.c[5] = 6; s.d.length = 0;" \
    "    Object.defineProperty(s.e, 0, {get: function () { return 9; }}); }" \
    "  for (var i = 0; i < 4; i++) {" \
    "    await new Promise(function (f) { setTimeout(f, 0); });" \
    "    for (var j = 0; j < 5; j++) s[k[j]].push(i);" \
    "  }" \
    "  fetch('/api/" api "-k?' + k.map(function (n) { return n + '=' + s[n].join('.'); }).join('&'));" \
    "})();" \
    "</script>" \
    TF_CANVAS_INK \
    "</body></html>"

static const char HTML_ARRSTORE[] = ARRSTORE_HTML("arrstore");
static const char HTML_ARRSTORESALE[] = ARRSTORE_HTML("arrstoresale");

#endif
