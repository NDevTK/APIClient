/* The document of a grid whose automatic height its container gives it (css-grid-1 §11 "Grid Layout Algorithm" in a
   definite height): the grid's height, then each item's top in it and height, to a quarter pixel, as Chrome for Testing
   159.0.8154.112 answers them.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_GRIDFILL_H
#define ENGINE_HOST_FIXTURE_GRIDFILL_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_GRIDFILL[] =
    "<!doctype html><html><body><style>*{font:15px/20px Liberation Sans}body{margin:0}b{display:block;width:3"
    "0px;height:24px}i{display:block;width:30px;height:10px}</style><div id=d></div><script>"
    "function gf(h){var d=document.getElementById('d'),e,o,c,a=[],i;d.innerHTML=h;e=d.querySelector('.g');o=e"
    ".getBoundingClientRect();a.push(Math.round(o.height*4)/4);c=e.children;for(i=0;i<c.length;i++){o=c[i].ge"
    "tBoundingClientRect();a.push([c[i].getBoundingClientRect().top-e.getBoundingClientRect().top,o.height].m"
    "ap(function(v){return Math.round(v*4)/4}).join())}return a.join(' ')}"
    "function ck(k,t){var b=[],i;for(i=0;i<t.length;i+=2)if(t[i]!==t[i+1])b.push(i/2+'@'+t[i]+'=>'+t[i+1]);fe"
    "tch('/api/gridfill/'+k+'?v='+(b.length?'BAD:'+b.join(';'):'OK'+t.length/2))}"
    "ck('abs',[gf('<div style=\"position:relative;height:120px;width:200px\"><div class=g style=\"display:grid;p"
    "osition:absolute;inset:10px;grid-template-rows:minmax(0,1fr) auto;\"><b></b><i></i></div></div>'),'100 0,"
    "24 90,10',gf('<div style=\"position:relative;height:120px;width:200px\"><div class=g style=\"display:grid;p"
    "osition:absolute;inset:10px;grid-template-columns:minmax(0,1fr);grid-template-rows:minmax(0,1fr) auto;ro"
    "w-gap:6px;\"><b></b><i></i></div></div>'),'100 0,24 90,10',gf('<div style=\"position:relative;height:120px"
    ";width:200px\"><div class=g style=\"display:grid;position:absolute;inset:10px;\"><b></b><i></i></div></div>"
    "'),'100 0,24 57,10',gf('<div style=\"position:relative;height:120px;width:200px\"><div class=g style=\"disp"
    "lay:grid;position:absolute;inset:10px;grid-template-rows:50% 25%;\"><b></b><i></i></div></div>'),'100 0,2"
    "4 50,10',gf('<div style=\"position:relative;height:120px;width:200px\"><div class=g style=\"display:grid;po"
    "sition:absolute;inset:10px;align-content:center;\"><b></b><i></i></div></div>'),'100 33,24 57,10',gf('<di"
    "v style=\"position:relative;height:120px;width:200px\"><div class=g style=\"display:grid;position:absolute;"
    "inset:10px;grid-template-rows:repeat(auto-fill,20px);\"><b></b><i></i></div></div>'),'100 0,24 20,10',gf("
    "'<div style=\"position:relative;height:120px;width:200px\"><div class=g style=\"display:grid;position:absol"
    "ute;top:10px;grid-template-rows:minmax(0,1fr) auto;\"><b></b><i></i></div></div>'),'34 0,24 24,10',gf('<d"
    "iv style=\"position:relative;height:120px;width:200px\"><div class=g style=\"display:grid;position:absolute"
    ";inset:10px;height:40px;grid-template-rows:minmax(0,1fr) auto;\"><b></b><i></i></div></div>'),'40 0,24 30"
    ",10']);"
    "ck('column',[gf('<div style=\"display:flex;flex-direction:column;width:200px;height:120px\"><div class=g s"
    "tyle=\"display:grid;flex:1;grid-template-rows:minmax(0,1fr) auto;\"><b></b><i></i></div></div>'),'120 0,24"
    " 110,10',gf('<div style=\"display:flex;flex-direction:column;width:200px;height:120px\"><div class=g style"
    "=\"display:grid;flex:1;min-height:0;\"><b></b><i></i></div></div>'),'120 0,24 67,10',gf('<div style=\"displ"
    "ay:flex;flex-direction:column;width:200px;height:120px\"><div class=g style=\"display:grid;grid-template-r"
    "ows:minmax(0,1fr) auto;\"><b></b><i></i></div></div>'),'34 0,24 24,10',gf('<div style=\"display:flex;flex-"
    "direction:column;width:200px;height:120px\"><div class=g style=\"display:grid;flex:0 0 60px;grid-template-"
    "rows:minmax(0,1fr) auto;\"><b></b><i></i></div></div>'),'60 0,24 50,10',gf('<div style=\"display:flex;flex"
    "-direction:column;width:200px;min-height:90px\"><div class=g style=\"display:grid;flex:1;grid-template-row"
    "s:minmax(0,1fr) auto;\"><b></b><i></i></div></div>'),'90 0,24 80,10']);"
    "ck('row',[gf('<div style=\"display:flex;width:200px;height:120px\"><div class=g style=\"display:grid;grid-t"
    "emplate-rows:minmax(0,1fr) auto;\"><b></b><i></i></div></div>'),'120 0,24 110,10',gf('<div style=\"display"
    ":flex;width:200px;height:120px\"><div class=g style=\"display:grid;\"><b></b><i></i></div></div>'),'120 0,2"
    "4 67,10',gf('<div style=\"display:flex;width:200px;height:120px\"><div class=g style=\"display:grid;align-s"
    "elf:start;grid-template-rows:minmax(0,1fr) auto;\"><b></b><i></i></div></div>'),'34 0,24 24,10',gf('<div "
    "style=\"display:flex;width:200px\"><div class=g style=\"display:grid;grid-template-rows:minmax(0,1fr) auto;"
    "\"><b></b><i></i></div><p style=\"margin:0;height:70px\"></p></div>'),'70 0,24 60,10']);"
    "ck('area',[gf('<div style=\"display:grid;width:200px;height:120px\"><div class=g style=\"display:grid;grid-"
    "template-rows:minmax(0,1fr) auto;\"><b></b><i></i></div></div>'),'120 0,24 110,10',gf('<div style=\"displa"
    "y:grid;width:200px;height:120px;align-items:center\"><div class=g style=\"display:grid;grid-template-rows:"
    "minmax(0,1fr) auto;\"><b></b><i></i></div></div>'),'34 0,24 24,10',gf('<div style=\"display:grid;width:200"
    "px;grid-template-rows:90px\"><div class=g style=\"display:grid;grid-template-rows:minmax(0,1fr) auto;\"><b>"
    "</b><i></i></div></div>'),'90 0,24 80,10']);"
    "ck('item',[gf('<div style=\"position:relative;height:120px;width:200px\"><div class=g style=\"display:grid;"
    "position:absolute;inset:10px;grid-template-rows:minmax(0,1fr) auto;\"><b style=\"height:auto\"><u style=\"di"
    "splay:block;height:100%\"></u></b><i></i></div></div>'),'100 0,90 90,10',gf('<div style=\"position:relativ"
    "e;height:120px;width:200px\"><div class=g style=\"display:grid;position:absolute;inset:10px;grid-template-"
    "rows:minmax(0,1fr) auto;\"><b style=\"height:50%\"></b><i></i></div></div>'),'100 0,45 90,10']);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
