/* The sightings document: a head script takes six decisions on injected state the page lacks, so 64 worlds parse the
   rest of the page, and each asks for its sixteen stylesheets. No world's assumptions contain another's: where two part,
   each states its own arm.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_SIGHTINGS_H
#define ENGINE_HOST_FIXTURE_SIGHTINGS_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

#define SG_LINK(n) "<link rel=stylesheet href='/sheet/sg" #n ".css'>"
static const char HTML_SIGHTINGS[] =
    "<!doctype html><html><head><script>"
    "var sg = window.sgFlags || {}, sgOn = 0;"
    "if (sg.a) sgOn++; if (sg.b) sgOn++; if (sg.c) sgOn++;"
    "if (sg.d) sgOn++; if (sg.e) sgOn++; if (sg.f) sgOn++;"
    "</script>"
    SG_LINK(0) SG_LINK(1) SG_LINK(2) SG_LINK(3) SG_LINK(4) SG_LINK(5) SG_LINK(6) SG_LINK(7)
    SG_LINK(8) SG_LINK(9) SG_LINK(10) SG_LINK(11) SG_LINK(12) SG_LINK(13) SG_LINK(14) SG_LINK(15)
    "</head><body>"
    TF_CANVAS_INK
    "</body></html>";

#endif
