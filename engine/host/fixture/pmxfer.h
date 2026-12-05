/* The postMessage-transfer document: a reply's member posted as the transfer list on three roads, each a Web IDL
   sequence<object> over unknown input — MessagePort's StructuredSerializeOptions member, MessagePort's
   sequence<object> overload, and Window's WindowPostMessageOptions member. Each road has three outcomes: a
   value that is not an object, or a list holding one, fails Web IDL's conversion with a TypeError; a list of
   objects that are not transferable fails StructuredSerializeWithTransfer with a DataCloneError; the empty
   list posts. Chrome for Testing 155.0.8059.84, headless, at https://x.test/, on every road: DataCloneError
   with the reply {"t":[{}]}, ok with {"t":[]}, TypeError with {"t":5}.
   One of test_forced.c's exploring documents (its TF_DOCS table); it ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_PMXFER_H
#define ENGINE_HOST_FIXTURE_PMXFER_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_PMXFER[] =
    "<!doctype html><html><body>"
    "<script>"
    "(async function () {"
    "  var u = await (await fetch('/api/pmxrec')).json();"
    "  var c = new MessageChannel();"
    "  function road(name, f) {"
    "    var r;"
    "    try { f(); r = 'ok'; } catch (e) { r = e.name; }"
    "    fetch('/api/pmx?r=' + name + r);"
    "  }"
    "  road('opt', function () { c.port1.postMessage('m', { transfer: u.t }); });"
    "  road('seq', function () { c.port1.postMessage('m', u.t); });"
    "  road('win', function () { window.postMessage('m', { targetOrigin: '*', transfer: u.t }); });"
    "})();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
