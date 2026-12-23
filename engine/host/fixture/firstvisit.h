/* State an earlier visit would have left, on a first one: a sessionStorage and a localStorage item no page stored are read,
   parsed as JSON and walked, and a request names what each held. The page's own run reads null at both and goes one way
   (solver/flow.h's `path_beside`), and a world that takes an item as present is an explored one. One of test_forced.c's
   exploring documents (its TF_DOCS table); it ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_FIRSTVISIT_H
#define ENGINE_HOST_FIXTURE_FIRSTVISIT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_FIRSTVISIT[] =
    "<!doctype html><html><body><script>"
    "function fvRead(area, key) {"
    "  var v, n = 0;"
    "  try { v = JSON.parse(area.getItem(key)); } catch (e) { return 'broken'; }"
    "  for (var k in v) n++;"
    "  return v === null ? 'none' : n ? 'held' : 'empty';"
    "}"
    "fetch('/api/fvs-' + fvRead(sessionStorage, 'fvs'));"
    "fetch('/api/fvl-' + fvRead(localStorage, 'fvl'));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
