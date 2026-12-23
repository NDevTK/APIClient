/* The heights of a `column` flex container and of its two items, for eleven flex values of the items under four heights of the
 * container (css-flexbox-1 §9.2 "Line Length Determination", steps 3 and 4). One of automatic height is as tall as its items'
 * hypothetical main sizes, and an item's percentage basis in it is `content` (§7.2.3). Chrome 159.0.8154.112's values.
 * One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines
 * before including it. */
#ifndef ENGINE_HOST_FIXTURE_FLEXCOLUMN_H
#define ENGINE_HOST_FIXTURE_FLEXCOLUMN_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_FLEXCOLUMN[] =
    "<!doctype html><html><body style=\"margin:0;font:10px/12px monospace\"><div id=h></div>"
    "<script>"
    "var I=['flex:1','flex:1 1 0px','flex:1 0 5px','flex:1 1 auto','flex:1 1 0px;overflow:hidden','flex:0 1 30px;overflow:h"
    "idden','flex:1;height:50px','flex:1 1 0px;min-height:20px;overflow:hidden','flex:1 1 40px;max-height:15px','flex:0 0 3"
    "0%;overflow:hidden','flex:1 1 calc(10px + 5%)'];var C=['','min-height:60px','max-height:30px','height:60px'];C.forEach"
    "(function(c,j){I.forEach(function(v,i){h.innerHTML='<div style=\"display:flex;flex-direction:column;width:100px;'+c+'"
    "\"><div style=\"'+v+'\">x<br>y</div><div style=\"'+v+'\">z</div></div>';var f=h.firstChild;fetch('/api/fxc/'+j+'-'+i+'"
    "?v='+[f.offsetHeight].concat([].map.call(f.children,function(e){return e.offsetHeight})).join())})});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
