/* The hit-order document (`hitorder`): CSSOM View §5's elementFromPoint over two nested blocks in the root
   stacking context, whose hit test (core/layout/hit_test.c, the one a person's click runs) orders each pair of
   block boxes by CSS 2.1 §9.9.1's tree-order tie-break. The head's elements generate no box, so the hit test's
   walk never asks their styles; the tie-break orders the boxes without reading them. Chrome for Testing
   155.0.8059.84 answers `hi` at (10, 10) and `ho` at (150, 80), and 159.0.8154.112 the host at a closed shadow
   tree's element. One of test_forced.c's exploring documents (its
   TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_HITORDER_H
#define ENGINE_HOST_FIXTURE_HITORDER_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_HITORDER[] =
    "<!doctype html><html><head><meta charset='utf-8'><title>hit order</title><style>"
    "body{margin:0}#ho{width:200px;height:100px}#hi{width:100px;height:50px}#hh{width:50px;height:50px}"
    "</style></head><body>"
    "<div id='ho'><div id='hi'></div></div><div id='hh'></div>"
    "<script>"
    "addEventListener('load', function () {"
    "  var a = document.elementFromPoint(10, 10), b = document.elementFromPoint(150, 80);"
    "  hh.attachShadow({ mode: 'closed' }).innerHTML = '<div id=hs style=\"height:50px\"></div>';"
    "  fetch('/api/hitorder?host=' + document.elementFromPoint(10, 110).id + '&inner=' + (a ? a.id || a.localName : 'null') +"
    "        '&outer=' + (b ? b.id || b.localName : 'null'));"
    "});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
