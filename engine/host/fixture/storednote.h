/* The stored note document: a load carrying `?note=` saves it, and a timer task of the same load sends it in an address,
   so the chain needs no second open (fixture/storedreq.h).
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_STOREDNOTE_H
#define ENGINE_HOST_FIXTURE_STOREDNOTE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_STOREDNOTE[] =
    "<!doctype html><html>"
    "<body>"
    "<script>"
    "var srNoteAsk = new URLSearchParams(location.search).get('note');"
    "if (srNoteAsk !== null) localStorage.setItem('srNote', srNoteAsk);"
    "setTimeout(function () {"
    "  var srNote = localStorage.getItem('srNote');"
    "  if (srNote !== null) fetch('/api/sr-note?n=' + encodeURIComponent(srNote));"
    "}, 0);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
