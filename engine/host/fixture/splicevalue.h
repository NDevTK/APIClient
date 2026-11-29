/* The splice-value document. One of test_forced.c's exploring documents (its TF_DOCS table). One unknown
   replacement (a prefix of Date.now()'s decimal digits, `1` from 2001 until 2286) replaces the first code unit of
   two text controls holding different values. HTML §4.10.20 setRangeText(replacement, start, end) splices the
   replacement into the relevant value, so the two results are `1bc` and `1yz`: two values. Both are asked one
   question, `=== '1bc'`, so the observed run reports `Ab`. It ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_SPLICEVALUE_H
#define ENGINE_HOST_FIXTURE_SPLICEVALUE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_SPLICEVALUE[] =
    "<!doctype html><html><body>"
    "<script>"
    "(function () {"
    "  var t = String(Date.now()).slice(0, 1);"
    "  var a = document.createElement('input'), b = document.createElement('input');"
    "  a.value = 'abc'; a.setRangeText(t, 0, 1);"
    "  b.value = 'xyz'; b.setRangeText(t, 0, 1);"
    "  fetch('/api/splcq?v=' + (a.value === '1bc' ? 'A' : 'a') + (b.value === '1bc' ? 'B' : 'b'));"
    "})();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
