/* The other-realm name document: an unknown compared with another realm's builtin, as canva's driven handler
   compares its argument with a challenge frame's `Function.prototype.apply`. The comparison's identity needs a
   name for the frame realm's builtin, which its own realm's definition gives only within that realm, so the
   realm the page's script made is named by its creation. The listener is never called by the page; its orphan
   drive hands it an unknown. One of test_forced.c's exploring documents (its TF_DOCS table). It ends with
   TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_REALMNAME_H
#define ENGINE_HOST_FIXTURE_REALMNAME_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_REALMNAME[] =
    "<!doctype html><html><body>"
    "<script>"
    "var rnFrame = document.createElement('iframe');"
    "document.body.appendChild(rnFrame);"
    "var rnApply = rnFrame.contentWindow.Function.prototype.apply;"
    "document.addEventListener('realmname', function (e) {"
    "  fetch('/api/realmname?apply=' + (e.detail === rnApply ? 1 : 0));"
    "});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
