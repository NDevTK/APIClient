/* The atomic-replaced document: CSS 2.2 §9.2.2's atomic inline-level replaced boxes inside nested shrink-to-fit
   boxes, measured by css-sizing-3 §5.2's contributions (core/layout/intrinsic_size.c's run walk): twelve
   inline-blocks nested in a float, each holding a canvas, and a float holding an img and an inline-block. Each
   replaced box's content width is asked of the layout job before the run reads it, so a resting drive stops
   there. The expected widths are Chrome for Testing 155.0.8059.84's for this page's own bytes. One of
   test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_ATOMICREPLACED_H
#define ENGINE_HOST_FIXTURE_ATOMICREPLACED_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_ATOMICREPLACED[] =
    "<!doctype html><html><head><style>body{margin:0}.b{display:inline-block}canvas{vertical-align:top}</style></he"
    "ad><body><div id=f style=\"float:left\"><span class=b><canvas width=21 height=10></canvas><span class=b><canvas "
    "width=20 height=10></canvas><span class=b><canvas width=19 height=10></canvas><span class=b><canvas width=18 h"
    "eight=10></canvas><span class=b><canvas width=17 height=10></canvas><span class=b><canvas width=16 height=10><"
    "/canvas><span class=b><canvas width=15 height=10></canvas><span class=b><canvas width=14 height=10></canvas><s"
    "pan class=b><canvas width=13 height=10></canvas><span class=b><canvas width=12 height=10></canvas><span class="
    "b><canvas width=11 height=10></canvas><span class=b><canvas width=10 height=10></canvas></span></span></span><"
    "/span></span></span></span></span></span></span></span></span></div><div id=g style=\"float:left\"><img id=i wid"
    "th=30 height=15 style=\"vertical-align:top\"><span class=b><canvas width=25 height=5></canvas></span></div><scri"
    "pt>var o = [document.getElementById(\"f\").getBoundingClientRect().width, document.getElementById(\"g\").getBoundi"
    "ngClientRect().width].join(\";\"); fetch(\"/api/atomicreplaced?v=\" + (o === \"186;55\" ? \"ATOMICREPLACEDOK\" : \"ATOM"
    "ICREPLACEDBAD:\" + o));</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
