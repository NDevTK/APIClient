/* The float escape document (`floatescape`): a float that precedes line boxes in its containing block while
   CSS 2.2 §8.3.1's margins still escape through that block's top edge, so its top content edge, where §9.5.1 puts
   the float, is the top border edge of the box holding the first existing line box. The escape runs through the
   body, through two nested blocks, past a box that collapses through to an anonymous block box's lines, and stops
   at a top border. One of test_forced.c's exploring documents (its TF_DOCS table). Each row reports a box's border
   box and its offset in the viewport, WxH@X_Y; `line-height` is a length, so no row reads a font's metrics, and
   Chrome for Testing 155.0.8059.84 gives every value expected. It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_FLOATESCAPE_H
#define ENGINE_HOST_FIXTURE_FLOATESCAPE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_FLOATESCAPE[] =
    "<!doctype html><html><body style=\"margin:8px;line-height:10px\">"
    "<div id=a1 style=\"height:60px\"><div id=f1 style=\"float:left;width:50px;height:10px\"></div>"
    "<p id=p1 style=\"margin-top:20px\">xx</p></div>"
    "<div id=a2 style=\"height:60px;padding-top:1px\"><div id=w2>"
    "<div id=f2 style=\"float:left;width:50px;height:10px\"></div><div id=d2>"
    "<h2 id=h2 style=\"margin:30px 0 0\">yy</h2></div></div></div>"
    "<div id=a3 style=\"height:60px;padding-top:1px\"><div id=w3 style=\"margin-top:5px\">"
    "<div id=f3 style=\"display:grid;float:right;width:40px;height:10px\"></div>"
    "<h2 id=h3 style=\"margin:12px 0 0\">zz</h2></div></div>"
    "<div id=a6 style=\"height:60px;padding-top:1px\"><div id=w6 style=\"margin-top:6px\">"
    "<div id=f6 style=\"float:left;width:40px;height:10px\"></div><div id=e6 style=\"margin-top:9px\">"
    "</div>tt<p id=p6 style=\"margin:4px 0\">pp</p></div></div>"
    "<div id=a7 style=\"height:60px;padding-top:1px\"><div id=w7 style=\"margin-top:6px\">"
    "<div id=f7 style=\"float:left;width:40px;height:10px\"></div>"
    "<div id=b7 style=\"border-top:2px solid;margin-top:11px\"><p id=p7 style=\"margin-top:3px\">qq</p></div></div>"
    "</div>"
    "<script>"
    "function R(i){var r=document.getElementById(i).getBoundingClientRect();"
    "return r.width+'x'+r.height+'@'+r.left+'_'+r.top;}"
    "fetch('/api/floatescape?'+"
    "['f1','p1','f2','w2','h2','f3','h3','f6','w6','p6','f7','w7','p7'].map(function(i){return i+'='+"
    "R(i);}).join('&'));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
