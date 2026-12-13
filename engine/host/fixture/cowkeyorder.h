/* The shared-object key-order document: three objects created before a fork over an absent reply member, so both
   arms share them, and the observed arm (the member absent) changes their key lists: `delete o.a`, two keys added
   to q, and `r.c = 1; delete r.a; r.a = 2`. Each arm then reads every object's keys after each of six timer tasks,
   so a world reads after the scheduler has switched between the two. ECMAScript §10.1.11.1
   OrdinaryOwnPropertyKeys lists string keys in ascending chronological order of property creation, so the forced
   arm, which wrote nothing, reads o=a-b, q=x, r=a-b, and the observed arm reads o=b, q=x-y-z, r=b-c-a. Chrome for
   Testing 155.0.8059.84, headless, each arm run as its own call: the same six values. TF_DOCS runs it twice, over
   its own addresses each, since a row's key belongs to one document: `cowkeyorder`, and `cowkeyordersale` at the
   smallest RAM share, whose worlds are sold and rebuilt from written heads; that sale round trip stands in for a
   cold park, which test_forced serves only for HTML_COLD. One of test_forced.c's exploring documents; it ends with
   TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_COWKEYORDER_H
#define ENGINE_HOST_FIXTURE_COWKEYORDER_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

/* The document over the reply at /api/<api>, whose reads it reports at /api/<api>-k. */
#define COWKEYORDER_HTML(api) \
    "<!doctype html><html><body>" \
    "<script>" \
    "(async function () {" \
    "  var rec = await (await fetch('/api/" api "')).json(), o = {a: 1, b: 2}, q = {x: 1}, r = {a: 1, b: 2};" \
    "  if (!rec.flag) { delete o.a; q.y = 2; q.z = 3; r.c = 1; delete r.a; r.a = 2; }" \
    "  for (var i = 0; i < 6; i++) {" \
    "    await new Promise(function (f) { setTimeout(f, 0); });" \
    "    fetch('/api/" api "-k?o=' + Object.keys(o).join('-') + '&q=' + Object.keys(q).join('-') +" \
    "          '&r=' + Object.keys(r).join('-') + '&i=' + i);" \
    "  }" \
    "})();" \
    "</script>" \
    TF_CANVAS_INK \
    "</body></html>"

static const char HTML_COWKEYORDER[] = COWKEYORDER_HTML("cowkeyorder");
static const char HTML_COWKEYORDERSALE[] = COWKEYORDER_HTML("cowkeyordersale");

#endif
