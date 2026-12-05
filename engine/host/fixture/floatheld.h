/* The held float document (`floatheld`): CSS 2.2 §9.5's boxes that must not overlap a float their parent holds
   while the parent's top margin escapes, so that the float sits at the parent's top content edge, which the
   escaping margins decide. Each case is a 400px block whose first children are a 100x50 float and an
   `overflow: hidden` box with a 10px top margin, inside a `flow-root` wrapper. A box that fits beside the float
   collapses its margin into the escaping run, moving the parent, the float and itself down by it; one that does
   not fit goes below the float and leaves its margin out, as does one with `clear: left`, while the parent's own
   margin still escapes. An `auto` width fits. One of test_forced.c's exploring documents (its TF_DOCS table).
   Each row reports a box's border box and its offset in the viewport, WxH@X_Y; Chrome for Testing 155.0.8059.84
   gives every value expected, none of which reads a font metric. It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_FLOATHELD_H
#define ENGINE_HOST_FIXTURE_FLOATHELD_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_FLOATHELD[] =
    "<!doctype html><html><head><meta charset=\"utf-8\"><title>floatheld</title><style>"
    "body { margin: 0; }"
    ".wrap { height: 100px; display: flow-root; }"
    ".case { width: 400px; }"
    ".fl { float: left; width: 100px; height: 50px; }"
    ".bfc { overflow: hidden; height: 20px; margin-top: 10px; }"
    "</style></head><body>"
    "<div class=\"wrap\"><div class=\"case\" id=\"c1\"><div class=\"fl\" id=\"f1\"></div>"
    "<div id=\"a\" class=\"bfc\" style=\"width: 200px\"></div></div></div>"
    "<div class=\"wrap\"><div class=\"case\" id=\"c2\"><div class=\"fl\" id=\"f2\"></div>"
    "<div id=\"b\" class=\"bfc\" style=\"width: 350px\"></div></div></div>"
    "<div class=\"wrap\"><div class=\"case\" id=\"c3\" style=\"margin-top: 5px\"><div class=\"fl\" id=\"f3\"></div>"
    "<div id=\"c\" class=\"bfc\" style=\"width: 350px\"></div></div></div>"
    "<div class=\"wrap\"><div class=\"case\" id=\"c4\"><div class=\"fl\" id=\"f4\"></div>"
    "<div id=\"d\" class=\"bfc\" style=\"width: 200px; clear: left\"></div></div></div>"
    "<div class=\"wrap\"><div class=\"case\" id=\"c5\"><div class=\"fl\" id=\"f5\"></div>"
    "<div id=\"e\" class=\"bfc\"></div></div></div>"
    "<script>"
    "function R(i){var r=document.getElementById(i).getBoundingClientRect();"
    "return r.width+'x'+r.height+'@'+r.left+'_'+r.top;}"
    "fetch('/api/floatheld?c1='+R('c1')+'&f1='+R('f1')+'&a='+R('a')+'&c2='+R('c2')+'&f2='+R('f2')+'&b='+R('b')+"
    "'&c3='+R('c3')+'&f3='+R('f3')+'&c='+R('c')+'&c4='+R('c4')+'&f4='+R('f4')+'&d='+R('d')+'&f5='+R('f5')+"
    "'&e='+R('e'));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
