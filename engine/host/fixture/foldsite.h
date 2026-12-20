/* The creation-site fold document: `[ev.composedPath(), []]` makes two Arrays at one site, since the array
   literal emits no source position of its own and stands at the call's: DOM §2.2's composedPath() makes its
   result in its own C frame, and the page's literal is made after it. quickjs.c's js_creation_site folds the
   called builtin's definition name into the first, so the page's literal is named by the page's own creations at
   that site alone. `[one.map(f), []]` does the same through §23.1.3.21 Array.prototype.map, a step machine that
   runs on the page's frame and pushes none, whose result is folded by the machine the frame names while its step
   runs. Each loop turn compares a reply member with the page's literal, which names it in the decision's key.
   One of test_forced.c's exploring documents (its TF_DOCS table); it ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_FOLDSITE_H
#define ENGINE_HOST_FIXTURE_FOLDSITE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_FOLDSITE[] =
    "<!doctype html><html><body>"
    "<script>"
    "(async function () {"
    "  var u = await (await fetch('/api/foldsiterec')).json();"
    "  var ev = new Event('x');"
    "  for (var i = 0; i < 2; i++) {"
    "    var p = [ev.composedPath(), []];"
    "    if (u.k === p[1]) fetch('/api/fssame' + i);"
    "  }"
    "  var one = [1];"
    "  for (var j = 0; j < 2; j++) {"
    "    var q = [one.map(function (y) { return y; }), []];"
    "    if (u.m === q[1]) fetch('/api/fsmap' + j);"
    "  }"
    "  fetch('/api/fsdone');"
    "})();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
