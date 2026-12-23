/* css-flexbox-1 §7.1 "The flex Shorthand": the declared and the computed shorthand of 28 values, always its three
 * components, and the heights of the items of a column of automatic and of definite height and the widths of a row's for
 * eight of them: a basis the shorthand omits is `0%`, whose item is as tall as its content in a column of automatic height.
 * Chrome 159.0.8154.112's values.
 * One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines
 * before including it. */
#ifndef ENGINE_HOST_FIXTURE_FLEXSHORTHAND_H
#define ENGINE_HOST_FIXTURE_FLEXSHORTHAND_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_FLEXSHORTHAND[] =
    "<!doctype html><html><head><style>.c{display:flex;flex-direction:column;width:100px;font:10px/12px sans-serif}.r{displ"
    "ay:flex;width:100px}.c>div,.r>div{overflow:hidden}</style></head><body style=\"margin:0\"><div id=d></div><div id=h></"
    "div>"
    "<script>"
    "['1','2 1 0px','2 1 0%','1 1 auto','0 1 auto','none','auto','1 0','1 1','0 0 10px','calc(1 + 1)','calc(1 + 1) 1 0px','"
    "1 1 0px','10px','initial','1 1 calc(10px + 1%)','0 1 0%','1 1 0','1 1 0.0','2 3','0 auto','content','calc(-1)','0','1 "
    "2 3','1 1 5','max-content 2','var(--n,3)'].forEach(function(v,i){d.style.cssText='';d.style.flex=v;fetch('/api/fls/s'+"
    "i+'?v='+encodeURIComponent(d.style.cssText+'|'+d.style.flexBasis+'|'+getComputedStyle(d).flex))});['1','1 1 0','1 1 0p"
    "x','1 1 0%','0 1 0%','1 0 5px','auto','none'].forEach(function(v,i){h.innerHTML='<div class=c><div style=\"flex:'+v+'"
    "\">x<br>y</div><div style=\"flex:'+v+'\">z</div></div><div class=c style=\"height:60px\"><div style=\"flex:'+v+'\">x<b"
    "r>y</div><div style=\"flex:'+v+'\">z</div></div><div class=r><div style=\"flex:'+v+'\"><i style=\"display:block;width:"
    "30px;height:5px\"></i></div><div style=\"flex:'+v+'\"><i style=\"display:block;width:10px\"></i></div></div>';fetch('/"
    "api/fls/l'+i+'?v='+[].map.call(h.querySelectorAll('div>div>div'),function(e,k){return Math.round(k<4?e.offsetHeight:e."
    "offsetWidth)}).join())});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
