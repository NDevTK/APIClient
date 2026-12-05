/* The grid percentage gap document (`gridgap`): CSS Gaps 1 §2.3 "Percentages In gap Properties"' rule for Grid
   Layout, that a percentage gap resolves against zero for the container's intrinsic sizes and against its
   content box when its contents are laid out. An `inline-grid` and a floated grid size their width with a zero
   `column-gap` and then lay out their columns 10% of that width apart; a grid with an `auto` height sizes it
   with a zero `row-gap` and lays out its rows 10% of that height apart; a definite height and width give the
   gap their 10%. One of test_forced.c's exploring documents (its TF_DOCS table). Each row reports a box's border
   box and its offset in the viewport, WxH@X_Y; Chrome for Testing 155.0.8059.84 gives every value expected,
   none of which reads a font metric. It ends with TF_CANVAS_INK, which test_forced.c defines before including
   it. */
#ifndef ENGINE_HOST_FIXTURE_GRIDGAP_H
#define ENGINE_HOST_FIXTURE_GRIDGAP_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_GRIDGAP[] =
    "<!doctype html><html><head><meta charset=\"utf-8\"><title>gridgap</title><style>"
    "body { margin: 0; }"
    ".case { height: 100px; }"
    ".g > div { height: 10px; }"
    "#g1 { display: inline-grid; grid-template-columns: 50px 50px; column-gap: 10%; vertical-align: top; }"
    "#g2 { display: grid; width: 300px; grid-template-rows: 10px 10px; row-gap: 10%; }"
    "#g3 { display: grid; width: 300px; height: 80px; grid-template-rows: 10px 10px; row-gap: 10%;"
    " align-content: start; }"
    "#g4 { display: grid; width: 300px; grid-template-columns: auto auto; column-gap: 10%;"
    " justify-content: start; }"
    "#g4 > div { width: 50px; }"
    "#g5 { float: left; display: grid; grid-template-columns: auto auto; column-gap: 10%; }"
    "#g5 > div { width: 50px; }"
    "</style></head><body>"
    "<div class=\"case\"><div id=\"g1\" class=\"g\"><div></div><div id=\"a2\"></div></div></div>"
    "<div class=\"case\"><div id=\"g2\" class=\"g\"><div></div><div id=\"b2\"></div></div></div>"
    "<div class=\"case\"><div id=\"g3\" class=\"g\"><div></div><div id=\"c2\"></div></div></div>"
    "<div class=\"case\"><div id=\"g4\" class=\"g\"><div></div><div id=\"d2\"></div></div></div>"
    "<div class=\"case\"><div id=\"g5\" class=\"g\"><div></div><div id=\"e2\"></div></div></div>"
    "<script>"
    "function R(i){var r=document.getElementById(i).getBoundingClientRect();"
    "return r.width+'x'+r.height+'@'+r.left+'_'+r.top;}"
    "fetch('/api/gridgap?g1='+R('g1')+'&a2='+R('a2')+'&g2='+R('g2')+'&b2='+R('b2')+'&g3='+R('g3')+'&c2='+R('c2')+"
    "'&g4='+R('g4')+'&d2='+R('d2')+'&g5='+R('g5')+'&e2='+R('e2'));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
