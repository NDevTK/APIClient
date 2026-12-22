/* A navigation of a frame to an unknown address, by a Location member (`locunk`) and by window.open given the frame's
   name (`openunk`). `loa` is sent to an address computed from navigator.language, so it navigates to the example and
   its Document's own Location derives from the language. `lob` is given a derivation of location.hash holding no
   example: it keeps its about:blank, the navigation is recorded, and the program runs on. In a world where that is the
   empty string, `lob` loads this page again, and the frame inside that one is refused it
   (navigable.c's nav_load_self_referential). Two documents, because the forks of two navigations multiply.
   Two of test_forced.c's exploring documents (its TF_DOCS table); each ends with TF_CANVAS_INK, which
   test_forced.c defines before including them, and the frames load IFRUNK_CHILD (fixture/ifrunk.h). */
#ifndef ENGINE_HOST_FIXTURE_LOCUNK_H
#define ENGINE_HOST_FIXTURE_LOCUNK_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

#define LOCUNK_PAGE(ADDRESS, NONE)                                                                           \
    "<!doctype html><html><body><iframe name=loa></iframe><iframe name=lob></iframe>"                       \
    "<script>addEventListener('load', function () {"                                                       \
    "  var to = '/ifrunk/' + navigator.language + '.html', un = location.hash.slice(1), e = frames.lob;"     \
    "  " NONE ";"                                                                                          \
    "  fetch('/api/locu-after?same=' + (e === frames.lob) + '&at=' + frames.lob.location.protocol);"         \
    "  " ADDRESS ";"                                                                                       \
    "});</script>"                                                                                         \
    TF_CANVAS_INK                                                                                          \
    "</body></html>"

static const char HTML_LOCUNK[] = LOCUNK_PAGE("frames.loa.location.href = to + '?a'", "e.location.assign(un)");
static const char HTML_OPENUNK[] = LOCUNK_PAGE("window.open(to + '?b', 'loa')", "e = window.open(un, 'lob')");

#endif
