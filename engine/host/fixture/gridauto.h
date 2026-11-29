/* The implicit track sizing document (`gridauto`): css-grid-1 §7.6 "Implicit Track Sizing: the grid-auto-rows and
   grid-auto-columns properties" sizing the tracks a track list does not, its `<track-size>+` repeated forwards
   from the first track after the last explicitly-sized one, with a fixed size, a list of two, a `calc()` over a
   percentage, a flexible `minmax(0px, 1fr)` in either axis (whose fixed minimum gives an item no §6.6 automatic
   minimum), and the explicit columns `grid-template-areas` adds. One of test_forced.c's exploring documents
   (its TF_DOCS table). Each row reports an item's border box and its offset in the grid, WxH@X_Y; Chrome for
   Testing 155.0.8059.84 gives every value expected. It ends with TF_CANVAS_INK, which test_forced.c defines
   before including it. */
#ifndef ENGINE_HOST_FIXTURE_GRIDAUTO_H
#define ENGINE_HOST_FIXTURE_GRIDAUTO_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_GRIDAUTO[] =
    "<!doctype html><html>"
    "<head><style>.g{display:grid}.g>div{height:10px}.t>div{height:auto}</style></head>"
    "<body style=\"margin:0\">"
    "<div class=g style=\"grid-template-columns:20px;grid-auto-columns:40px;width:300px\">"
    "<div style=\"grid-column:1\"></div><div style=\"grid-column:2\"></div><div id=a1 style=\"grid-column:3\"></div>"
    "</div>"
    "<div class=g style=\"grid-auto-columns:10px 20px;width:300px\">"
    "<div style=\"grid-column:1\"></div><div style=\"grid-column:2\"></div><div id=a2 style=\"grid-column:3\"></div>"
    "<div id=a3 style=\"grid-column:4\"></div></div>"
    "<div class=g style=\"grid-template-columns:20px;grid-auto-columns:30px 40px;width:300px\">"
    "<div id=a4 style=\"grid-column:4\"></div></div>"
    "<div class=g style=\"grid-auto-columns:calc((100% - 12px * (4 - 1)) / 4);column-gap:12px;width:436px\">"
    "<div style=\"grid-column:1\"></div><div id=a5 style=\"grid-column:2\"></div></div>"
    "<div class=\"g t\" style=\"grid-template-columns:50px;grid-auto-rows:minmax(0px,1fr);height:100px\">"
    "<div></div><div id=a6></div></div>"
    "<div class=g style=\"grid-auto-columns:minmax(0px,1fr);width:200px\">"
    "<div style=\"grid-column:1\"><div style=\"width:300px;height:1px\"></div></div>"
    "<div id=a7 style=\"grid-column:2\"></div></div>"
    "<div class=g style=\"grid-template-areas:'x y z';grid-template-columns:20px;grid-auto-columns:30px 40px;"
    "width:300px\"><div id=a8 style=\"grid-column:3\"></div></div>"
    "<script>"
    "function Z(i){var e=document.getElementById(i),r=e.getBoundingClientRect(),"
    "p=e.parentElement.getBoundingClientRect();return r.width+'x'+r.height+'@'+(r.left-p.left)+'_'+(r.top-p.top);}"
    "var q='',i;for(i=1;i<=8;i++)q+=(i>1?'&':'')+'a'+i+'='+Z('a'+i);"
    "fetch('/api/gridauto?'+q);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
