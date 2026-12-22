/* A navigation of a frame to an unknown address by a Location member and by window.open. `loa` is navigated by
   its Location's `href`, and `lob` by window.open given its name, to an address computed from navigator.language,
   so each navigates to the example and its Document's own Location derives from the language. `loc` and `loe` are
   given a derivation of location.hash holding no example, by `assign()` and by window.open: each keeps its
   about:blank, the navigation is recorded, and the program runs on.
   One of test_forced.c's exploring documents (its TF_DOCS table); it ends with TF_CANVAS_INK, which
   test_forced.c defines before including it, and its frames load IFRUNK_CHILD (fixture/ifrunk.h). */
#ifndef ENGINE_HOST_FIXTURE_LOCUNK_H
#define ENGINE_HOST_FIXTURE_LOCUNK_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_LOCUNK[] =
    "<!doctype html><html><body>"
    "<iframe name=loa></iframe><iframe name=lob></iframe><iframe name=loc></iframe><iframe name=loe></iframe>"
    "<script>addEventListener('load', function () {"
    "  var to = '/ifrunk/' + navigator.language + '.html', un = location.hash.slice(1), e;"
    "  frames.loc.location.assign(un);"
    "  e = window.open(un, 'loe');"
    "  fetch('/api/locu-after?same=' + (e === frames.loe) + '&c=' + frames.loc.location.protocol +"
    "        '&e=' + frames.loe.location.protocol);"
    "  frames.loa.location.href = to + '?a';"
    "  window.open(to + '?b', 'lob');"
    "});</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
