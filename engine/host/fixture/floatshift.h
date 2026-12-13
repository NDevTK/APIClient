/* The float shift document (`floatshift`): CSS 2.2 §9.5's "If a shortened line box is too small to contain any
   content, then the line box is shifted downward (and its width recomputed) until either some content fits or
   there are no more floats present." A line whose first piece does not fit beside one float, beside two stacked
   ones, with a second piece that fits once shifted, closed by a forced break, and beside a percentage float in a
   flex item. Each row is a border box in the viewport, WxH@X_Y; Chrome for Testing 155.0.8059.84 (FONTCONFIG_FILE
   the paint6 profile) gives every value expected. One of test_forced.c's exploring documents (its TF_DOCS
   table). It ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_FLOATSHIFT_H
#define ENGINE_HOST_FIXTURE_FLOATSHIFT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_FLOATSHIFT[] =
    "<!doctype html><html><head><meta charset=\"utf-8\"><title>floatshift</title><style>"
    "body { margin: 0; } .c { width: 100px; } .l { float: left; } p { margin: 0; font-size: 0; }"
    "b { display: inline-block; height: 10px; vertical-align: top; } .x { display: flex; }"
    "</style></head><body>"
    "<div class=\"c\"><div class=\"l\" style=\"width:80px;height:30px\"></div>"
    "<p><b id=\"a\" style=\"width:40px\"></b></p></div>"
    "<div class=\"c\"><div class=\"l\" style=\"width:80px;height:30px\"></div>"
    "<div class=\"l\" style=\"width:60px;height:20px\"></div><p><b id=\"b\" style=\"width:50px\"></b></p></div>"
    "<div class=\"c\"><div class=\"l\" style=\"width:80px;height:30px\"></div>"
    "<p style=\"font-size:10px;line-height:10px\"><b id=\"c1\" style=\"width:40px\"></b> "
    "<b id=\"c2\" style=\"width:40px\"></b></p></div>"
    "<div class=\"c\"><div class=\"l\" style=\"width:80px;height:30px\"></div>"
    "<p><b id=\"e1\" style=\"width:40px\"></b><br><b id=\"e2\" style=\"width:10px\"></b></p></div>"
    "<div class=\"x\" id=\"D\"><section><div><div class=\"l\" style=\"width:50%\">x</div>"
    "<p style=\"font-size:16px\"><span id=\"d\">text</span></p></div></section></div>"
    "<script>"
    "function R(i){var r=document.getElementById(i).getBoundingClientRect();"
    "return r.width+'x'+r.height+'@'+r.left+'_'+r.top;}"
    "var q=[];['a','b','c1','c2','e1','e2','d','D'].forEach(function(k){q.push(k+'='+R(k));});"
    "fetch('/api/floatshift?'+q.join('&'));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
