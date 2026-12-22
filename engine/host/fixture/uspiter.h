/* The query iteration document: a URLSearchParams parsed from `location.search`, walked by for-of. Its pairs are a
   function of the unknown query, so the walk forks per index: a world with no pair there, and one whose pair derives
   from the query.
   Witness fetches carry constants, except the iteration counts, which are concrete in each world.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_USPITER_H
#define ENGINE_HOST_FIXTURE_USPITER_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_USPITER[] =
    "<!doctype html><html>"
    "<body>"
    "<script>"
    "var uspP = new URLSearchParams(location.search);"
    "var uspSeen = 0;"
    "for (var uspE of uspP) {"
    "  uspSeen++;"
    "  if (uspE[0] === 'next') fetch('/api/uspi-key');"
    "  if (uspSeen > 1) break;"
    "}"
    "fetch('/api/uspi-done?n=' + uspSeen);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
