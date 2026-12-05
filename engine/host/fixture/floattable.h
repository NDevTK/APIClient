/* The table float band document (`floattable`): CSS 2.2 §9.5's tables, which must not overlap a preceding float,
   and css-tables-3 §3.9.1 "Computing the table width"'s `auto` width over the space available to them. Each case
   is a 400px block; most hold a 100x50 float first. An `auto` table whose cell wraps five 100px inline-blocks
   shrinks to the band beside the float, or to the block less its margins, padding and border with no float;
   one whose min-content width exceeds the band goes below the float, and so does a `width: 100%` one; a 200px
   table with `margin-left: auto` touches the band's right edge, and `auto` margins centre a narrow table in the
   band. A 300px table and a 300px block over the same five break as the band does. One of test_forced.c's
   exploring documents (its TF_DOCS table). Each row reports a box's border box and its offset in the viewport,
   WxH@X_Y; Chrome for Testing 155.0.8059.84 gives every value expected. The only font metric read is that a
   space is wider than zero and narrower than 50px. It ends with TF_CANVAS_INK, which test_forced.c defines
   before including it. */
#ifndef ENGINE_HOST_FIXTURE_FLOATTABLE_H
#define ENGINE_HOST_FIXTURE_FLOATTABLE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_FLOATTABLE[] =
    "<!doctype html><html><head><meta charset=\"utf-8\"><title>floattable</title><style>"
    "body { margin: 0; }"
    ".case { width: 400px; height: 100px; display: flow-root; }"
    ".fl { float: left; width: 100px; height: 50px; }"
    "span { display: inline-block; width: 100px; height: 10px; vertical-align: top; }"
    "table { border-spacing: 0; }"
    "td { padding: 0; line-height: 10px; }"
    "</style></head><body>"
    "<div class=\"case\"><div class=\"fl\"></div><table id=\"t1\"><tr><td><span></span> <span></span> <span>"
    "</span> <span></span> <span></span></td></tr></table></div>"
    "<div class=\"case\"><div class=\"fl\"></div><table id=\"t2\"><tr><td><span style=\"width: 350px\"></span>"
    "</td></tr></table></div>"
    "<div class=\"case\"><div class=\"fl\"></div><table id=\"t3\" style=\"width: 100%\"><tr><td><span></span></td>"
    "</tr></table></div>"
    "<div class=\"case\"><div class=\"fl\"></div><table id=\"t4\" style=\"width: 200px; margin-left: auto\"><tr>"
    "<td><span></span></td></tr></table></div>"
    "<div class=\"case\"><table id=\"a\"><tr><td><span></span> <span></span> <span></span> <span></span> <span>"
    "</span></td></tr></table></div>"
    "<div class=\"case\"><table id=\"m\" style=\"margin: 0 30px 0 50px\"><tr><td><span></span> <span>"
    "</span> <span></span> <span></span> <span></span></td></tr></table></div>"
    "<div class=\"case\"><table id=\"p\" style=\"padding: 0 10px; border: 5px solid\"><tr><td><span></span> <span>"
    "</span> <span></span> <span></span> <span></span></td></tr></table></div>"
    "<div class=\"case\"><div class=\"fl\"></div><table id=\"f\" style=\"margin-left: 20px\"><tr><td><span>"
    "</span> <span></span> <span></span> <span></span> <span></span></td></tr></table></div>"
    "<div class=\"case\"><div class=\"fl\"></div><table id=\"g\" style=\"margin: 0 auto\"><tr><td><span></span>"
    "</td></tr></table></div>"
    "<div class=\"case\"><table id=\"w\" style=\"width: 300px\"><tr><td><span></span> <span></span> <span>"
    "</span> <span></span> <span></span></td></tr></table></div>"
    "<div class=\"case\"><div id=\"k\" style=\"width: 300px; line-height: 10px\"><span></span> <span>"
    "</span> <span></span> <span></span> <span></span></div></div>"
    "<script>"
    "function R(i){var r=document.getElementById(i).getBoundingClientRect();"
    "return r.width+'x'+r.height+'@'+r.left+'_'+r.top;}"
    "fetch('/api/floattable?t1='+R('t1')+'&t2='+R('t2')+'&t3='+R('t3')+'&t4='+R('t4')+'&a='+R('a')+'&m='+R('m')+"
    "'&p='+R('p')+'&f='+R('f')+'&g='+R('g')+'&w='+R('w')+'&k='+R('k'));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
