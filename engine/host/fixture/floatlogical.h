/* The flow-relative float document (`floatlogical`): css-logical-1 §2.2 "Flow-Relative Values for the float and
 * clear Properties"' `inline-start` and `inline-end`, mapped through the writing mode of the float's containing
 * block: `ltr` and `rtl` blocks (by the dir attribute and by `direction`), a float whose own `direction` differs
 * from its block's, a float beside a physical one, a float inside an inline box, and `clear: inline-start` and
 * `inline-end`. Each row is a box's border box in the viewport, WxH@X_Y, and `cs` reads the computed `float` and
 * `clear` back. Chrome for Testing 155.0.8059.84 (FONTCONFIG_FILE=paint6-chrome/fonts.conf) gives every value
 * expected; no row reads a font. One of test_forced.c's exploring documents (its TF_DOCS table); it ends with
 * TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_FLOATLOGICAL_H
#define ENGINE_HOST_FIXTURE_FLOATLOGICAL_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_FLOATLOGICAL[] =
    "<!doctype html><html><head><meta charset=\"utf-8\"><title>floatlogical</title>"
    "<style>"
    "body { margin: 0; }"
    ".c { width: 200px; height: 60px; }"
    "i { display: block; width: 20px; height: 10px; }"
    "</style>"
    "</head><body>"
    "<div class=\"c\"><i id=\"a\" style=\"float:inline-start\"></i><i id=\"a2\" style=\"float:inline-start\"></i></"
    "div>"
    "<div class=\"c\" dir=\"rtl\"><i id=\"b\" style=\"float:inline-start\"></i><i id=\"b2\" style=\"float:inline-st"
    "art\"></i></div>"
    "<div class=\"c\"><i id=\"c\" style=\"float:inline-end\"></i></div>"
    "<div class=\"c\" style=\"direction:rtl\"><i id=\"d\" style=\"float:inline-end\"></i></div>"
    "<div class=\"c\"><i id=\"e\" style=\"float:inline-start;direction:rtl\"></i></div>"
    "<div class=\"c\" dir=\"rtl\"><i style=\"float:left\"></i><i id=\"f\" style=\"float:inline-end\"></i></div>"
    "<div class=\"c\" dir=\"rtl\"><i style=\"float:right;height:20px\"></i><i id=\"g\" style=\"clear:inline-start\""
    "></i></div>"
    "<div class=\"c\"><i style=\"float:left;height:20px\"></i><i id=\"h\" style=\"clear:inline-end\"></i></div>"
    "<div class=\"c\"><i style=\"float:right;height:20px\"></i><i id=\"j\" style=\"clear:inline-end\"></i></div>"
    "<div class=\"c\" dir=\"rtl\"><span><i id=\"k\" style=\"float:inline-start;display:inline-block\"></i></span></"
    "div>"
    "<script>"
    "function R(i){var r=document.getElementById(i).getBoundingClientRect();return r.width+'x'+r.height+'@'+r.left+"
    "'_'+r.top;}"
    "var q=[];['a','a2','b','b2','c','d','e','f','g','h','j','k'].forEach(function(k){q.push(k+'='+R(k));});"
    "q.push('cs='+getComputedStyle(document.getElementById('a')).cssFloat+'_'+getComputedStyle(document.getElementB"
    "yId('g')).clear);"
    "fetch('/api/floatlogical?'+q.join('&'));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
