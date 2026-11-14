/* THE CONTAINER-SHEET-REST DOCUMENT: a `<style>` holding one CSS Conditional 5 §5.4 `@container` rule beside
   fixture/linkrest.h's linked sheet of about 180 KiB, and an element inside an `inline-size` query container
   whose `offsetWidth` is the first read of any style, made once the link's `load` has fired. The member's box
   tests ask the element's author match under a resting drive, and that ask first selects the element's query
   containers, which reads each ancestor's computed `container-type`; the first such read matches the ancestor
   against both sheets, whose parse is more than a work quantum, so the parse must rest for no turn to hold the
   thread for a quantum. The answer is the width the `@container` rule gives.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_CQSHEETREST_H
#define ENGINE_HOST_FIXTURE_CQSHEETREST_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_CQSHEETREST[] =
    "<!doctype html><html><head>"
    "<style>@container (width > 100px) { #cqsIn { width: 77px } }</style>"
    "<link id=cqsLink rel=stylesheet href='/sheet/linkrest.css'>"
    "</head><body>"
    "<div id=cqsBox style=\"container-type:inline-size;width:300px\"><div id=cqsIn>x</div></div>"
    "<script>"
    "var cqsL = document.getElementById('cqsLink');"
    "function cqsLoaded() {"
    "  for (var i = 0; i < document.styleSheets.length; i++)"
    "    if (document.styleSheets[i].ownerNode === cqsL) return true;"
    "  return false;"
    "}"
    "function cqsReport() { fetch('/api/cq-sheet?w=' + document.getElementById('cqsIn').offsetWidth); }"
    "if (cqsLoaded()) cqsReport(); else cqsL.addEventListener('load', cqsReport);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
