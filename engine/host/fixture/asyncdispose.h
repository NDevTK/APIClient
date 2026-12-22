/* The asynchronous disposal document: ECMAScript §27.5.4.7.1 PromiseResolve over a dispose method's non-promise thenable,
   whose `then` is a data property, an accessor, and one read under an earlier error.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_ASYNCDISPOSE_H
#define ENGINE_HOST_FIXTURE_ASYNCDISPOSE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_ASYNCDISPOSE[] =
    "<!doctype html><html>"
    "<body>"
    "<script>"
    " try {"
    "  fetch('/api/tdreach?d=ok');"
    "  var _tdA = new AsyncDisposableStack();"
    "  _tdA.use({ [Symbol.asyncDispose]: function () { return { then: function (r) { r(1); } }; } });"
    "  _tdA.disposeAsync().then(function () { return 'ok'; }, function () { return 'no'; })"
    "   .then(function (d) { fetch('/api/tdplain?d=' + d); });"
    "  var _tdT = {};"
    "  Object.defineProperty(_tdT, 'then', { get: function () { return function (r) { r(2); }; } });"
    "  var _tdB = new AsyncDisposableStack();"
    "  _tdB.use({ [Symbol.asyncDispose]: function () { return _tdT; } });"
    "  _tdB.disposeAsync().then(function () { return 'ok'; }, function () { return 'no'; })"
    "   .then(function (d) { fetch('/api/tdacc?d=' + d); });"
    "  var _tdC = new AsyncDisposableStack();"
    "  _tdC.use({ [Symbol.asyncDispose]: function () { return { then: function (r) { r(3); } }; } });"
    "  _tdC.use({ [Symbol.asyncDispose]: function () { throw new Error('tdboom'); } });"
    "  _tdC.disposeAsync().then(function () { return 'no'; }, function () { return 'rej'; })"
    "   .then(function (d) { fetch('/api/tdprev?d=' + d); });"
    " } catch (_tde) { fetch('/api/tdreach?d=no'); }"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
