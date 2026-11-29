/* The clearance line box document (`clearlines`): a box with CSS 2.2 §9.5.2 clearance whose content is line
   boxes, so the floats it clears are above its lines and leave them the content box's whole width. Cleared below
   a float in a block formatting context root, below a float after a sibling, as the first child of a block whose
   margins still escape, and with a cleared box's margin escaping into a paragraph. One of test_forced.c's
   exploring documents (its TF_DOCS table). Each block row reports a border box and its offset in the viewport,
   WxH@X_Y, and each span row the left edge of its first box fragment; Chrome for Testing 155.0.8059.84 gives
   every value expected. It ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_CLEARLINES_H
#define ENGINE_HOST_FIXTURE_CLEARLINES_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_CLEARLINES[] =
    "<!doctype html><html><body style=\"margin:0;line-height:10px;font-size:10px\">"
    "<style>.c{width:200px;margin-bottom:50px;display:flow-root}.L{float:left}</style>"
    "<div id=c1 class=c>"
    "<div class=L style=\"width:50px;height:30px\"></div><p id=q1 style=\"clear:left;margin:0\"><span id=s1>x</span></p></div>"
    "<div id=c2 class=c>"
    "<div style=\"height:10px\"></div><div class=L style=\"width:50px;height:30px\"></div><p id=q2 style=\"clear:both;margin:6px 0 0\"><span id=s2>x</span></p></div>"
    "<div id=c3 class=c>"
    "<div style=\"margin-top:4px\"><div class=L style=\"width:50px;height:30px\"></div><p id=q3 style=\"clear:left;margin:9px 0 0\"><span id=s3>x</span></p></div></div>"
    "<div id=c4 class=c>"
    "<div class=L style=\"width:50px;height:30px\"></div><div id=q4 style=\"clear:left;margin-top:3px\"><p id=r4 style=\"margin-top:8px\"><span id=s4>x</span></p></div></div>"
    "<script>"
    "function R(i){var r=document.getElementById(i).getBoundingClientRect();"
    "return r.width+'x'+r.height+'@'+r.left+'_'+r.top;}"
    "function X(i){return document.getElementById(i).getClientRects()[0].left;}"
    "fetch('/api/clearlines?q1='+R('q1')+'&s1='+X('s1')+'&q2='+R('q2')+'&s2='+X('s2')+'&q3='+R('q3')+"
    "'&s3='+X('s3')+'&q4='+R('q4')+'&r4='+R('r4')+'&s4='+X('s4'));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
