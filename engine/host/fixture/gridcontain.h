/* The grid inline-size containment document (`gridcontain`): css-contain-2 §3.2 "Inline-Size Containment" sizes a
   box's inline-axis intrinsic sizes "as if the element had no content", by §3.1's sizing as if empty, so a
   shrink-to-fit grid container under `contain: inline-size` or `container-type: inline-size` is as wide as its
   explicit tracks and gutters with no items in them (css-grid-1 §11 over an empty grid), and its items are then
   laid out in place in those tracks. Cases: fixed tracks with a gap, `auto` and `1fr` tracks no item sizes,
   `minmax()` with a fixed minimum, the columns `grid-template-areas` adds, and a control without containment;
   §3.1 "Size Containment" sizes a grid's auto height by its explicit rows and gutters the same way. One
   of test_forced.c's exploring documents (its TF_DOCS table). Each row reports a box's border box and its offset
   in the viewport, WxH@X_Y; Chrome for Testing 155.0.8059.84 gives every value expected. No font metric is read.
   It ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_GRIDCONTAIN_H
#define ENGINE_HOST_FIXTURE_GRIDCONTAIN_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_GRIDCONTAIN[] =
    "<!doctype html><html><head><meta charset=\"utf-8\"><title>gridcontain</title><style>"
    "body { margin: 0; }"
    ".case { height: 50px; }"
    ".g { display: inline-grid; contain: inline-size; vertical-align: top; }"
    ".i { width: 200px; height: 10px; }"
    "</style></head><body>"
    "<div class=\"case\"><div id=\"a\" class=\"g\" style=\"grid-template-columns: 50px 30px; column-gap: 10px\">"
    "<div class=\"i\"></div></div></div>"
    "<div class=\"case\"><div id=\"b\" style=\"float: left; display: grid; container-type: inline-size; "
    "grid-template-columns: 40px auto 1fr\"><div class=\"i\"></div></div></div>"
    "<div class=\"case\"><div id=\"c\" class=\"g\" style=\"grid-template-columns: minmax(60px, 1fr) 20px 20px; "
    "gap: 5px\"><div class=\"i\"></div><div class=\"i\"></div></div></div>"
    "<div class=\"case\"><div id=\"d\" class=\"g\" style=\"grid-template-areas: 'x y'; column-gap: 7px\">"
    "<div class=\"i\"></div></div></div>"
    "<div class=\"case\"><div id=\"e\" class=\"g\" style=\"contain: none; grid-template-columns: 50px auto\">"
    "<div class=\"i\"></div><div class=\"i\"></div></div></div>"
    "<div class=\"case\"><div id=\"f\" style=\"display: grid; contain: size; width: 100px; "
    "grid-template-rows: 20px 30px; row-gap: 5px\"><div style=\"height: 100px\"></div></div></div>"
    "<div class=\"case\"><div id=\"g\" class=\"g\" style=\"contain: size; grid-template-columns: 30px; "
    "grid-template-rows: 15px\"><div class=\"i\" style=\"height: 40px\"></div></div></div>"
    "<script>"
    "function R(i){var r=document.getElementById(i).getBoundingClientRect();"
    "return r.width+'x'+r.height+'@'+r.left+'_'+r.top;}"
    "fetch('/api/gridcontain?a='+R('a')+'&b='+R('b')+'&c='+R('c')+'&d='+R('d')+'&e='+R('e')+'&f='+R('f')+"
    "'&g='+R('g'));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
