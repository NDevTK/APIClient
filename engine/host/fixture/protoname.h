/* THE PROTOTYPE-NAME DOCUMENT: `instanceof` over an unknown against a page function, as tldraw's and outlook's
   `x instanceof C` over a driven handler's argument. ECMAScript §7.3.21 OrdinaryHasInstance step 4 reads the
   function's `prototype`, which its lazy slot realizes with no creation ordinal, so the chain question needs a
   name for it to have a key. The listener is never called by the page; its orphan drive hands it an unknown.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_PROTONAME_H
#define ENGINE_HOST_FIXTURE_PROTONAME_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_PROTONAME[] =
    "<!doctype html><html><body>"
    "<script>"
    "function Foo() {}"
    "document.addEventListener('protoname', function (e) {"
    "  fetch('/api/protoname?foo=' + (e.detail instanceof Foo ? 1 : 0));"
    "});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
