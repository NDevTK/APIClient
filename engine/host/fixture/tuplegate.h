/* THE TUPLE-GATE DOCUMENT: a fragment sink reached only where the query carries a tuple `m` whose value begins
   with `on`, so its PoC composes that query beside the fragment, the tuple's presence and its value's facet
   both, serialized as URL §5.2's application/x-www-form-urlencoded serializer writes it. A second fragment sink
   is gated on a tuple `n` whose value would have to begin with both `a` and `b`, which no value does: its search
   is found and never fires, the invented negative control.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_TUPLEGATE_H
#define ENGINE_HOST_FIXTURE_TUPLEGATE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_TUPLEGATE[] =
    "<!doctype html><html><body>"
    "<div id='tgOut'></div><div id='tgNo'></div>"
    "<script>"
    "var tgParams = new URLSearchParams(location.search);"
    "var tgM = tgParams.get('m');"
    "if (tgM !== null && tgM.indexOf('on') === 0) {"
    "  document.getElementById('tgOut').innerHTML = decodeURIComponent(location.hash.slice(1));"
    "}"
    "var tgN = tgParams.get('n');"
    "if (tgN !== null && tgN.indexOf('a') === 0 && tgN.indexOf('b') === 0) {"
    "  document.getElementById('tgNo').innerHTML = decodeURIComponent(location.hash.slice(2));"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
