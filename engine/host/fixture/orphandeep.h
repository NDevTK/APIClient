/* THE ORPHAN-DEEP DOCUMENT: a boot loop of 256 iterations forks on the URL's fragment, an attacker source, at each
   iteration, so the arm that keeps looping takes a new world per iteration and ends 256 fork edges below its root,
   and each iteration builds a closure of one uncalled body under the world it stands at. Every flow that runs out of
   work asks the orphan take, whose walk asks of each closure whether the running world descends from the world that
   built it (solver/world.c's world_descends_from); the census rows `_worldAncestryAsks`, `_worldAncestrySteps` and
   `_worldDepthMax` state what those questions cost against the depth they were asked at.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_ORPHANDEEP_H
#define ENGINE_HOST_FIXTURE_ORPHANDEEP_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_ORPHANDEEP[] =
    "<!doctype html><html><body>"
    "<script>"
    "var odDeep = [];"
    "for (let i = 0; i < 256; i++) {"
    "  if (location.hash === '#od' + i) { fetch('/api/od/hit?i=' + i); break; }"
    "  odDeep.push(function () { fetch('/api/od/drive?i=' + i); });"
    "}"
    "fetch('/api/od/end?n=' + odDeep.length);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
