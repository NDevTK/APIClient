/* The grid minimum contribution document (`gridminimum`): css-grid-1 §11.5's minimum contribution of an item in
   a `minmax(auto, 50px)` column beside a `1fr` one, in a 300px grid, so the column's base size is that
   contribution. Each item holds two 60px inline blocks (min-content 60px, max-content 120px) and declares
   `width` `max-content`, `min-content`, `fit-content` or `auto`; `fit-content` also with `min-width: 0`, and
   `max-content` also as a scroll container. One of test_forced.c's exploring documents (its TF_DOCS table).
   Each row reports a box's border box and its offset in the viewport, WxH@X_Y; Chrome for Testing
   155.0.8059.84 gives every value expected, none of which reads a font metric. It ends with TF_CANVAS_INK,
   which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_GRIDMINIMUM_H
#define ENGINE_HOST_FIXTURE_GRIDMINIMUM_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_GRIDMINIMUM[] =
    "<!doctype html><html><head><meta charset=\"utf-8\"><title>gridminimum</title><style>"
    "body { margin: 0; }"
    ".case { height: 50px; }"
    ".g { display: grid; width: 300px; grid-template-columns: minmax(auto, 50px) 1fr; }"
    ".g > div { height: 10px; }"
    ".b { display: inline-block; width: 60px; height: 10px; vertical-align: top; }"
    ".x { line-height: 10px; }"
    "</style></head><body>"
    "<div class=\"case\"><div class=\"g\"><div id=\"a\" class=\"x\" style=\"width: max-content\"><span class=\"b\"></span><span class=\"b\"></span></div><div id=\"a2\"></div></div></div>"
    "<div class=\"case\"><div class=\"g\"><div id=\"b\" class=\"x\" style=\"width: min-content\"><span class=\"b\"></span><span class=\"b\"></span></div><div id=\"b2\"></div></div></div>"
    "<div class=\"case\"><div class=\"g\"><div id=\"c\" class=\"x\" style=\"width: fit-content\"><span class=\"b\"></span><span class=\"b\"></span></div><div id=\"c2\"></div></div></div>"
    "<div class=\"case\"><div class=\"g\"><div id=\"d\" class=\"x\"><span class=\"b\"></span><span class=\"b\"></span></div><div id=\"d2\"></div></div></div>"
    "<div class=\"case\"><div class=\"g\"><div id=\"e\" class=\"x\" style=\"width: fit-content; min-width: 0\"><span class=\"b\"></span><span class=\"b\"></span></div><div id=\"e2\"></div></div></div>"
    "<div class=\"case\"><div class=\"g\"><div id=\"f\" class=\"x\" style=\"width: max-content; overflow: hidden\"><span class=\"b\"></span><span class=\"b\"></span></div><div id=\"f2\"></div></div></div>"
    "<script>"
    "function R(i){var r=document.getElementById(i).getBoundingClientRect();"
    "return r.width+'x'+r.height+'@'+r.left+'_'+r.top;}"
    "var q='';['a','a2','b','b2','c','c2','d','d2','e','e2','f','f2'].forEach(function(k){q+='&'+k+'='+R(k);});"
    "fetch('/api/gridminimum?'+q.slice(1));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
