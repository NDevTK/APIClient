/* THE COMBINATOR ATTACH-CALL FORK DOCUMENT: Promise.all over three promises, the middle one carrying its own
   `then` that branches on the fragment. ECMA-262 §27.5.4.1.2 PerformPromiseAll ( iteratorRecord, ctor,
   resultCapability, promiseResolve ) step 4.k is `Perform ? Invoke(nextPromise, "then", « onFulfilled,
   resultCapability.[[Reject]] »)`, so the branch forks while that
   call holds the element's closures, and each arm's aggregate must still settle with all three elements.
   Both arms' witness fetches carry the tag their arm appended to the middle element.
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
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
