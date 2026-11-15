/* The combinator attach fork document: three Promise.all calls over three promises, the middle one's `then`
   branching on the fragment. ECMA-262 §27.5.4.1.2 PerformPromiseAll ( iteratorRecord, ctor, resultCapability,
   promiseResolve ) step 4.k is `Perform ? Invoke(nextPromise, "then", « onFulfilled,
   resultCapability.[[Reject]] »)`, a read of `then` and then a call. In the first the branch is in the call,
   which holds the element's closures; in the second and third it is in a `then` getter, so the fork lands in the
   read, and in the third one arm's read throws, which rejects that arm's aggregate. Each arm's aggregate settles
   with all three elements or with its own rejection, and the witness fetches carry the tag the arm appended.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_PAATTACH_H
#define ENGINE_HOST_FIXTURE_PAATTACH_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_PAATTACH[] =
    "<!doctype html><html><body>"
    "<script>"
    "var patMid = Promise.resolve('q1');"
    "patMid.then = function patThen(onFulfilled, onRejected) {"
    "  var tag = location.hash === '#pat' ? 'A' : 'P';"
    "  return Promise.prototype.then.call(this, function (v) { return onFulfilled(v + tag); }, onRejected);"
    "};"
    "Promise.all([Promise.resolve('q0'), patMid, Promise.resolve('q2')]).then(function (a) {"
    "  fetch('/api/pat?v=' + a.join('-'));"
    "});"
    "function pagThenOf(name, tagged) {"
    "  var p = Promise.resolve(name + '1');"
    "  Object.defineProperty(p, 'then', { get: function pagThenGet() {"
    "    var tag = tagged();"
    "    return function (onFulfilled, onRejected) {"
    "      return Promise.prototype.then.call(this, function (v) { return onFulfilled(v + tag); }, onRejected);"
    "    };"
    "  } });"
    "  return p;"
    "}"
    "Promise.all([Promise.resolve('g0'), pagThenOf('g', function () { return location.hash === '#pag' ? 'A' : 'P'; }),"
    "             Promise.resolve('g2')]).then(function (a) { fetch('/api/pag?v=' + a.join('-')); });"
    "Promise.all([Promise.resolve('e0'), pagThenOf('e', function () {"
    "               if (location.hash === '#pae') throw new Error('pae');"
    "               return 'P';"
    "             }), Promise.resolve('e2')]).then(function (a) { fetch('/api/pae?v=' + a.join('-')); },"
    "                                              function (e) { fetch('/api/pae?v=' + e.message); });"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
