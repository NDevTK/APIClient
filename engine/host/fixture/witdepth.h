/* The deep witness document: one path that pins a new unknown at each of 200 levels and sends a request at each,
   so the sighting at level k carries a witness of k + 1 pins, all on one record. A record that kept each witness
   as a copy would hold the square of the levels; the @BOOKKEEP line's `consWitnessed` units, against the levels,
   read what the witnesses added.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_WITDEPTH_H
#define ENGINE_HOST_FIXTURE_WITDEPTH_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_WITDEPTH[] =
    "<!doctype html><html><body>"
    "<script>"
    "for (var wdI = 0; wdI < 200; wdI++) {"
    "  if (state['wd' + wdI] !== 'go') break;"
    "  fetch('/api/wdepth?i=' + wdI);"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
