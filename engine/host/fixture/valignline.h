/* The line-relative vertical-align document (`valignline`): css-inline-3 §4.2.3 "Post-Alignment Shift: the
   baseline-shift longhand"'s `top` and `bottom` for inline boxes and atomic inlines, as Chrome applies them: the
   box's aligned subtree on its line against its nearest line-relative ancestor or the line box, a `top` and a
   `bottom` box in either order, a box spanning three lines, and a line-relative box moved by a shifted box that
   encloses it. One of test_forced.c's exploring documents (its TF_DOCS table). Each `d` row is a line's height
   and each other row a box's border box height and its offset from a reference box's top, H_Y. Chrome for
   Testing 155.0.8059.84 gives every value expected. It ends with TF_CANVAS_INK, which test_forced.c defines
   before including it. */
#ifndef ENGINE_HOST_FIXTURE_VALIGNLINE_H
#define ENGINE_HOST_FIXTURE_VALIGNLINE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_VALIGNLINE[] =
    "<!doctype html><html>"
    "<body style=\"margin:0;font:16px/20px serif\">"
    "<div id=d1>x<span id=a1 style=\"vertical-align:top;font-size:32px;line-height:40px;\">y</span></div>"
    "<div id=d2>x<span id=a2 style=\"vertical-align:bottom;font-size:32px;line-height:40px;\">y</span></div>"
    "<div id=d3>x<span id=a3 style=\"display:inline-block;width:5px;vertical-align:bottom;height:30px\"></span><span id=b3 style=\"display:inline-block;width:5px;vertical-align:top;height:60px\"></span></div>"
    "<div id=d4>x<span id=a4 style=\"display:inline-block;width:5px;vertical-align:top;height:60px\"></span><span id=b4 style=\"display:inline-block;width:5px;vertical-align:bottom;height:30px\"></span></div>"
    "<div id=d5>x<span id=a5 style=\"vertical-align:top\">y<span style=\"display:inline-block;width:5px;height:50px\"></span></span></div>"
    "<div id=d6>x<span id=a6 style=\"vertical-align:bottom\">y<span id=b6 style=\"vertical-align:top;font-size:32px;line-height:60px\">z</span></span></div>"
    "<div id=d7>x<span id=a7 style=\"vertical-align:top\">y<span id=b7 style=\"display:inline-block;width:5px;vertical-align:bottom;height:50px\"></span></span></div>"
    "<div id=d8>x<span id=a8 style=\"vertical-align:top;line-height:30px\">y</span><span id=b8 style=\"vertical-align:bottom;line-height:50px\">z</span></div>"
    "<div id=d9>x<span style=\"vertical-align:middle\">y<span style=\"vertical-align:top;line-height:50px\">z</span></span></div>"
    "<div id=d10 style=\"width:40px\">x<span id=a10 style=\"vertical-align:top\">y<span style=\"display:inline-block;width:5px;width:40px;height:50px\"></span> z</span></div>"
    "<div id=d11>x<span id=a11 style=\"vertical-align:5px\">y<span id=b11 style=\"display:inline-block;width:5px;vertical-align:top;height:40px\"></span></span></div>"
    "<script>"
    "function E(i){return document.getElementById(i).getBoundingClientRect();}function H(i){return E(i).height;}function T(i,r){var a=E(i);return a.height+'_'+(a.top-E(r).top);}var q='d1='+H('d1')+'&'+'a1='+T('a1','d1')+'&'+'d2='+H('d2')+'&'+'a2='+T('a2','d2')+'&'+'d3='+H('d3')+'&'+'a3='+T('a3','d3')+'&'+'b3='+T('b3','d3')+'&'+'d4='+H('d4')+'&'+'a4='+T('a4','d4')+'&'+'b4='+T('b4','d4')+'&'+'d5='+H('d5')+'&'+'a5='+T('a5','d5')+'&'+'d6='+H('d6')+'&'+'a6='+T('a6','d6')+'&'+'b6='+T('b6','d6')+'&'+'d7='+H('d7')+'&'+'a7='+T('a7','d7')+'&'+'b7='+T('b7','d7')+'&'+'d8='+H('d8')+'&'+'a8='+T('a8','d8')+'&'+'b8='+T('b8','d8')+'&'+'d9='+H('d9')+'&'+'d10='+H('d10')+'&'+'a10='+T('a10','d10')+'&'+'d11='+H('d11')+'&'+'a11='+T('a11','d11')+'&'+'b11='+T('b11','d11');"
    "fetch('/api/valignline?'+q);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
