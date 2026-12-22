/* The page's own run beside its explored worlds (solver/flow.c's flow_share_dispatch): a bootstrap tests the path
   against twenty routes, waits for a style sheet, runs three external scripts of about a quantum's work each, and
   calls the endpoint its route names. Every world does the same work, so an order over equals makes the page's own
   call after most of the others'; with half of the work its own, it comes before a third world's. One of
   test_forced.c's exploring documents (its TF_DOCS table); it ends with TF_CANVAS_INK, which test_forced.c defines
   before including it. */
#ifndef ENGINE_HOST_FIXTURE_OWNRUN_H
#define ENGINE_HOST_FIXTURE_OWNRUN_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_OWNRUN[] =
    "<!doctype html><html><head>"
    "<script>var orn = 0, ork = 'own';"
    "for (var ori = 0; ori < 20; ori++) if (location.pathname === '/or/' + ori) { ork = ori; break; }</script>"
    "<link rel=stylesheet href=\"/sheet/or.css\">"
    "<script src=\"/chunk/or1.js\"></script><script src=\"/chunk/or2.js\"></script>"
    "<script src=\"/chunk/or3.js\"></script>"
    "</head><body>"
    "<script>fetch('/api/orend-' + ork + '?n=' + orn);</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
