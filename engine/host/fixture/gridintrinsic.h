/* The width of a grid sized to its min-content, its max-content and as it fits, over ten column lists and an item with
   each kind of minimum: css-grid-2 §12.5's minimum contributions, which Chrome 159.0.8154.112 also uses for an intrinsic
   container size. Its values: the grid's width, the column list and the item's width.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_GRIDINTRINSIC_H
#define ENGINE_HOST_FIXTURE_GRIDINTRINSIC_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_GRIDINTRINSIC[] =
    "<!doctype html><html><head><style>body{margin:0;font-size:10px}.g{display:grid;position:absolute}.i{min-width:1px}.w{w"
    "idth:100px;height:10px}.p{display:inline-block;width:60px;height:10px}</style></head><body>"
    "<script>"
    "var n=0,q=function(v){fetch('/api/gmn/'+n+++'?v='+encodeURIComponent(v))};['auto','1fr','minmax(auto,50px)','minmax(au"
    "to,1fr) auto','4fr 1fr','auto auto','minmax(0,1fr)','min-content','minmax(auto,max-content)','fit-content(50px)'].forE"
    "ach(function(c){['min-content','max-content','auto'].forEach(function(w){['min-width:1px','','overflow:auto','min-widt"
    "h:1px;width:30px','min-width:80px','max-width:40px'].forEach(function(m,mi){if(mi>2&&w!='min-content')return;var g=doc"
    "ument.createElement('div');g.className='g';g.style.gridTemplateColumns=c;g.style.width=w;g.innerHTML='<div style=\"'+m"
    "+'\"><div class=w></div><i class=p></i><i class=p></i></div>';document.body.appendChild(g);q(c+'/'+w+'/'+m+' = '+g.off"
    "setWidth+' '+getComputedStyle(g).gridTemplateColumns+' '+g.firstChild.offsetWidth);g.remove()})})});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
