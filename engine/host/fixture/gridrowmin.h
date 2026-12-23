/* The rows an item's minimum contribution sizes (`gridrowmin`): css-grid-1 §11.5 "Resolve Intrinsic Track Sizes" and §6.6
 * "Automatic Minimum Size of Grid Items" on the block axis, over items of a content height the grid has no room for: a scroll
 * container and one with a `min-height`, whose `1fr` row then fills the grid and no more; one with neither; fixed maxima, edges,
 * definite and percentage heights, percentage and calc() minima, spans, and grids of automatic height under
 * a `max-height` or over a `min-height`, against which §11.7 redoes its step. A row is the grid's height; the item's top, height and
 * client width; its first child's height; the grid's scrollHeight; the used rows; and the grid's width, which percentage
 * minimum widths leave to the container; Chrome 159.0.8154.112's. One of test_forced.c's exploring documents (its TF_DOCS
 * table). It ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_GRIDROWMIN_H
#define ENGINE_HOST_FIXTURE_GRIDROWMIN_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_GRIDROWMIN[] =
    "<!doctype html><html><head><style>body{margin:0;font:10px/10px \"DejaVu Sans Mono\"}.g{display:grid;grid:auto 1fr/1fr;"
    "width:200px;height:120px}p{margin:0;height:200px}b{height:10px}i{display:block;height:50%}</style></head><body>"
    "<script>"
    "var g=function(c,t){return '<div class=g style=\"'+(t||'')+'\">'+c+'</div>'},d=function(t,c){return '<div class=d styl"
    "e=\"'+t+'\">'+(c||'<p></p>')+'</div>'},b='<b></b>',T=[g(b+d('min-height:0')),g(b+d('min-height:0;overflow:auto')),g(b+"
    "d('overflow:auto')),g(b+d('overflow:hidden')),g(b+d('')),g(b+d('min-height:30px')),g(b+d('min-height:150px;overflow:hi"
    "dden')),g(b+d('overflow:auto','<i></i><p></p>')),g(b+d('min-height:0','<i></i><p></p>')),g(b+d('overflow:hidden'),'gri"
    "d:10px minmax(auto,40px)/1fr'),g(b+d(''),'grid:10px minmax(auto,40px)/1fr'),g(b+d('padding:3px;margin:4px;border:1px s"
    "olid'),'grid:10px minmax(auto,40px)/1fr'),g(b+d('overflow:hidden;padding:3px;margin:4px;border:1px solid')),g(b+d('ove"
    "rflow:auto;height:60px')),g(b+d('overflow:auto;height:50%')),g(b+d('overflow:auto'),'height:auto'),g(b+d('overflow:aut"
    "o'),'height:auto;max-height:90px'),g(b+d('overflow:auto;grid-row:1/3')+b,'grid:auto auto auto/1fr 1fr'),g(d('grid-row:"
    "1/3')+b+b,'grid:auto 1fr/1fr 1fr'),g(b+d('overflow:auto'),'grid:auto auto/1fr'),g(b+d('overflow:auto;align-self:start'"
    ")),g(b+d('min-height:0;display:flex;flex-direction:column','<div style=\"overflow:auto;flex:1\"><p></p></div>')),g(b+d"
    "('min-height:0;max-height:50px')),g(b+d('min-height:25%')),g(b+d('min-height:0'),'grid:min-content minmax(0,1fr)/1fr')"
    ",g(b+d('overflow:auto'),'grid:auto minmax(min-content,1fr)/1fr'),g(b+d(''),'height:auto;max-height:90px;grid:auto auto"
    "/1fr'),g(b+d(''),'height:auto;max-height:90px;grid:auto 1fr/1fr'),g(b+d('overflow:auto'),'height:auto;max-height:90px;"
    "padding:5px;box-sizing:border-box;row-gap:4px'),'<div style=\"height:200px\">'+g(b+d('overflow:auto'),'height:auto;max"
    "-height:50%')+'</div>','<div>'+g(b+d('overflow:auto'),'height:auto;max-height:50%')+'</div>',g('<b class=d><u></u></b>"
    "'+b,'height:auto;max-height:90px;grid:minmax(10px,80px) minmax(5px,200px)/1fr'),g('<b class=d><u></u></b>'+b,'height:a"
    "uto;min-height:40px;max-height:300px;grid:1fr 3fr/1fr'),g(b+d('overflow:auto'),'height:auto;min-height:60px;max-height"
    ":40px'),g(b+d('min-height:calc(25% + 20px)')),g(b+d('min-height:calc(25% + 20px)'),'height:auto'),g(b+d('min-height:ca"
    "lc(100% + 220px)'),'height:auto'),g(b+d('min-height:calc(100% + 130px);overflow:hidden')),g(b+d('box-sizing:border-box"
    ";min-height:30px;padding:3px;border:1px solid;overflow:hidden'),'height:auto;grid:auto 1fr/1fr'),g(d('min-width:25%','"
    "<p style=\"width:300px\"></p>')),g(d('min-width:25%','<p style=\"width:300px\"></p>'),'width:min-content'),g(d('min-wi"
    "dth:calc(25% + 30px)','<p style=\"width:300px\"></p>'),'width:min-content')];var D=document.createElement('div');docum"
    "ent.body.appendChild(D);T.forEach(function(t,i){D.innerHTML=t;var e=D.querySelector('.d'),r=e.getBoundingClientRect(),"
    "q=D.getBoundingClientRect(),G=D.querySelector('.g');fetch('/api/grm/r'+i+'?v='+[G.offsetHeight,r.top-q.top,e.offsetHei"
    "ght,e.clientWidth,e.firstElementChild.offsetHeight,G.scrollHeight,getComputedStyle(G).gridTemplateRows.replace(/ /g,'_"
    "'),G.offsetWidth])});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
