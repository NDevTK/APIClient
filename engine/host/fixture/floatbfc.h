/* The float band document (`floatbfc`): CSS 2.2 §9.5's boxes that must not overlap a preceding float, here
   `overflow: hidden` blocks beside a 100x50 float in a 400px block. A 200px box with both horizontal margins
   `auto`, with only `margin-left: auto`, a 250px box with both `auto`, a box in a `direction: rtl` block beside
   a right float, and a 350px box that does not fit beside the float and goes below it. With `clear: left` a box
   goes below the float and is centred in the full width, or fits beside a longer right float it does not clear;
   with `clear: right` and no right float it stays beside the left one. One of test_forced.c's exploring
   documents (its TF_DOCS table). Each row reports a box's border box and its offset in the viewport, WxH@X_Y;
   Chrome for Testing 155.0.8059.84 gives every value expected, none of which reads a font metric. It ends with
   TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_FLOATBFC_H
#define ENGINE_HOST_FIXTURE_FLOATBFC_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_FLOATBFC[] =
    "<!doctype html><html><head><meta charset=\"utf-8\"><title>floatbfc</title><style>"
    "body { margin: 0; }"
    ".case { width: 400px; height: 100px; }"
    ".fl { float: left; width: 100px; height: 50px; }"
    ".fr { float: right; width: 100px; height: 50px; }"
    ".bfc { overflow: hidden; height: 20px; }"
    "</style></head><body>"
    "<div class=\"case\"><div class=\"fl\"></div><div id=\"a\" class=\"bfc\" style=\"width: 200px; margin: 0 auto\"></div></div>"
    "<div class=\"case\"><div class=\"fl\"></div><div id=\"b\" class=\"bfc\" style=\"width: 200px; margin-left: auto\"></div></div>"
    "<div class=\"case\"><div class=\"fl\"></div><div id=\"c\" class=\"bfc\" style=\"width: 250px; margin: 0 auto\"></div></div>"
    "<div class=\"case\" style=\"direction: rtl\"><div class=\"fr\"></div><div id=\"f\" class=\"bfc\" style=\"width: 100px\"></div></div>"
    "<div class=\"case\"><div class=\"fl\"></div><div id=\"g\" class=\"bfc\" style=\"width: 350px\"></div></div>"
    "<div class=\"case\"><div class=\"fl\"></div>"
    "<div id=\"h\" class=\"bfc\" style=\"width: 200px; margin: 0 auto; clear: left\"></div></div>"
    "<div class=\"case\"><div class=\"fl\"></div><div class=\"fr\" style=\"height: 80px\"></div>"
    "<div id=\"k\" class=\"bfc\" style=\"width: 250px; clear: left\"></div></div>"
    "<div class=\"case\"><div class=\"fl\"></div><div id=\"j\" class=\"bfc\" style=\"clear: right\"></div></div>"
    "<script>"
    "function R(i){var r=document.getElementById(i).getBoundingClientRect();"
    "return r.width+'x'+r.height+'@'+r.left+'_'+r.top;}"
    "fetch('/api/floatbfc?a='+R('a')+'&b='+R('b')+'&c='+R('c')+'&f='+R('f')+'&g='+R('g')+'&h='+R('h')+'&k='+R('k')+'&j='+R('j'));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
