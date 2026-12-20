/* The intrinsic-name document: a driven listener's unknown argument tested against objects made at realm setup,
   with no creation ordinal — `instanceof TypeError` reads %TypeError.prototype%, `new URL(…)`'s result is
   composed from the %URL% interface object, `=== Proxy.revocable` reads %Proxy.revocable% and `=== location` the
   Window's Location — so each decision needs the object's name for its key. The listener is never called by the
   page; its orphan drive hands it an unknown. One of test_forced.c's exploring documents (its TF_DOCS table). It
   ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_INTRNAME_H
#define ENGINE_HOST_FIXTURE_INTRNAME_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_INTRNAME[] =
    "<!doctype html><html><body>"
    "<script>"
    "document.addEventListener('intrname', function (e) {"
    "  fetch('/api/intrname?te=' + (e.detail instanceof TypeError ? 1 : 0));"
    "  var u = new URL(e.detail, location.href);"
    "  fetch('/api/intrname-url?same=' + (u.origin === location.origin ? 1 : 0));"
    "  fetch('/api/intrname-proxy?rev=' + (e.detail === Proxy.revocable ? 1 : 0));"
    "  fetch('/api/intrname-loc?loc=' + (e.detail === location ? 1 : 0));"
    "});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
