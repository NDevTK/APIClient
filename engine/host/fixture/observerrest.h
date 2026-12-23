/* The observer rest document (`observerrest`): HTML §8.1.7.3 update the rendering steps 16 and 19 over a layout longer
   than one activation's allowance (solver/rest_unit.h's REST_UNIT_LAYOUT_WORK). A ResizeObserver observes eight
   100px wide blocks of 128 words each, whose block sizes are their lines', and an IntersectionObserver the forty 20px
   boxes of a 190px high scroll container below them, whose position is the blocks' heights. Each observer's first
   delivery is one call: 8 entries whose contentRect widths sum to 800, and 40 of which 10 intersect the root (the
   tenth spans 180 to 200, and the eleventh starts below it). The values are Resize Observer §3.4.5's and Intersection
   Observer §3.2.7's, not read off a browser. One of test_forced.c's exploring documents (its TF_DOCS table). */
#ifndef ENGINE_HOST_FIXTURE_OBSERVERREST_H
#define ENGINE_HOST_FIXTURE_OBSERVERREST_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

#define OR_4(x) x x x x
#define OR_BLOCK "<p style=\"margin:0;width:100px\">" OR_4(OR_4("aa bb cc dd ")) OR_4(OR_4("aa bb cc dd ")) "</p>"
#define OR_BOX "<i style=\"display:block;height:20px\"></i>"
static const char HTML_OBSERVERREST[] =
    "<!doctype html><html><body style=\"margin:0\">" OR_4(OR_BLOCK OR_BLOCK)
    "<div id=r style=\"height:190px;overflow:hidden\">" OR_4(OR_BOX OR_BOX OR_BOX OR_BOX OR_BOX OR_BOX OR_BOX OR_BOX OR_BOX OR_BOX)
    "</div><script>"
    "var ro = new ResizeObserver(function (es) {"
    "  var w = 0;"
    "  ro.disconnect();"
    "  es.forEach(function (e) { w += e.contentRect.width; });"
    "  fetch('/api/orresize?n=' + es.length + '&w=' + w);"
    "});"
    "document.querySelectorAll('p').forEach(function (p) { ro.observe(p); });"
    "var io = new IntersectionObserver(function (es) {"
    "  io.disconnect();"
    "  fetch('/api/orintersect?n=' + es.length + '&in=' + es.filter(function (e) { return e.isIntersecting; }).length);"
    "}, { root: document.getElementById('r') });"
    "document.querySelectorAll('#r i').forEach(function (i) { io.observe(i); });"
    "</script>" TF_CANVAS_INK "</body></html>";
#undef OR_BOX
#undef OR_BLOCK
#undef OR_4

#endif
