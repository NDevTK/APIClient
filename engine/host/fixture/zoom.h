/* css-viewport-1 §4 "The zoom property": its grammar and computed values, and under a zoom of an element and of its ancestors its
 * client rectangles, its offset, client and scroll sizes and positions, its resolved lengths of every kind, font sizes, inherited
 * lengths, form controls, replaced elements, an inline svg, transforms, shadows, flex and grid boxes, a Range, an animation of
 * zoom, currentCSSZoom and a ResizeObserver's sizes (§4.1 "DOM and CSSOM interaction"). Chrome 159.0.8154.112's values.
 * One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines
 * before including it. */
#ifndef ENGINE_HOST_FIXTURE_ZOOM_H
#define ENGINE_HOST_FIXTURE_ZOOM_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_ZOOM[] =
    "<!doctype html><html><head><style>body{margin:0;font:16px/1.25 \"DejaVu Sans\"}.z2{zoom:2}.zh{zoom:.5}.b{width:50px;he"
    "ight:20px;padding:1px 2px;border:1px solid;margin:3px;box-sizing:content-box}</style></head><body><div id=h></div><scr"
    "ipt>var n=0,q=function(k,v){fetch('/api/zom/'+k+'?v='+encodeURIComponent(v))},R=function(e){var r=e.getBoundingClientR"
    "ect();return [r.x,r.y,r.width,r.height].map(function(v){return Math.round(v*10)/10}).join()},O=function(e){return [e.o"
    "ffsetLeft,e.offsetTop,e.offsetWidth,e.offsetHeight,e.clientLeft,e.clientTop,e.clientWidth,e.clientHeight,e.scrollWidth"
    ",e.scrollHeight].join()},T=function(s){h.innerHTML=s;return h.querySelector('#t')||h.firstChild};['1','2','150%','0','"
    "0%','-1','normal','.5','calc(1 + 1)','calc(50% + 50%)','auto','reset','inherit','2px','var(--n,3)','1e1'].forEach(func"
    "tion(v,i){var e=T('<div>');e.style.zoom=v;q('g'+i,CSS.supports('zoom',v)+'|'+e.style.zoom+'|'+getComputedStyle(e).zoom"
    ")});var S=function(e,p){var c=getComputedStyle(e);return p.split(' ').map(function(x){return c.getPropertyValue(x)}).j"
    "oin('|')};var e=T('<div class=\"z2 b\" id=t>ab</div>');q('b0',R(e)+' '+O(e));q('b1',S(e,'width height padding border m"
    "argin font-size line-height zoom'));e=T('<div class=z2><div class=b id=t>ab</div></div>');q('b2',R(e)+' '+O(e));q('b3'"
    ",S(e,'width height padding font-size line-height zoom border-top-width'));e=T('<div class=z2><div class=\"b z2\" id=t>"
    "ab</div></div>');q('b4',R(e)+' '+O(e));q('b5',S(e,'width font-size zoom'));e=T('<div class=z2><div class=\"b zh\" id=t"
    ">ab</div></div>');q('b6',R(e)+' '+O(e));q('b7',S(e,'width font-size border-left-width'));e=T('<div class=z2 style=\"wi"
    "dth:50%\"><div id=t style=\"width:50%;height:1em;margin:1rem 5%;padding:1vw\">ab</div></div>');q('u0',R(e)+' '+O(e));q"
    "('u1',S(e,'width height margin padding'));e=T('<div class=z2 style=\"font-size:20px\"><p id=t style=\"font-size:1.5em;"
    "margin:1em;width:3ch\">a</p></div>');q('u2',R(e)+' '+S(e,'font-size margin')+' '+Math.round(parseFloat(S(e,'width'))*1"
    "00)/100);e=T('<div style=\"font-size:20px;letter-spacing:1px;text-indent:3px;line-height:30px;text-shadow:1px 1px red;"
    "border-spacing:2px\"><p id=t class=z2 style=\"margin:0;border:0\">ab</p></div>');q('i0',R(e)+' '+S(e,'font-size letter"
    "-spacing text-indent line-height text-shadow border-spacing'));e=T('<div class=z2 style=\"font-size:20px;letter-spacin"
    "g:1px;line-height:30px\"><p id=t style=\"margin:0\">ab</p></div>');q('i1',R(e)+' '+S(e,'font-size letter-spacing line-"
    "height'));e=T('<div style=\"width:40px;padding:4px\"><p id=t class=z2 style=\"margin:0;width:inherit;padding:inherit;f"
    "ont-size:inherit\">ab</p></div>');q('i2',R(e)+' '+S(e,'width padding font-size'));e=T('<div class=z2 style=\"font-size"
    ":medium\"><p id=t style=\"margin:0;font-size:larger\">ab</p></div>');q('i3',R(e)+' '+S(e,'font-size'));e=T('<img id=t "
    "width=30 height=12 style=\"display:block;zoom:2\">');q('r1',R(e)+' '+S(e,'width height'));e=T('<canvas id=t width=30 h"
    "eight=12 style=\"display:block;zoom:2\"></canvas>');q('r2',R(e)+' '+S(e,'width height')+' '+e.width);e=T('<svg id=t wi"
    "dth=30 height=12 style=\"display:block;zoom:2\"><rect id=r width=5 height=6 x=1 y=2 /></svg>');q('r3',R(e)+' '+S(r,'wi"
    "dth'));e=T('<iframe id=t width=30 height=12 style=\"display:block;zoom:2;border:2px solid\"></iframe>');q('r4',R(e));e"
    "=T('<input type=checkbox id=t class=z2>');q('f0',R(e)+' '+S(e,'width margin'));e=T('<button id=t class=z2>ab</button>'"
    ");q('f1',S(e,'font-size padding border-top-width height'));e=T('<input id=t class=z2 size=4>');q('f2',S(e,'font-size p"
    "adding border-top-width height'));q('f3',['checkbox','radio','range','color','date','time','file'].map(function(k){e=T"
    "('<input class=z2 type='+k+'>');var r=e.getBoundingClientRect();return 'radio range color'.indexOf(k)<0?Math.round(r.h"
    "eight):r.width+'x'+r.height}).join()+' '+[T('<select class=z2><option>ab</select>')].map(function(e){return Math.round"
    "(e.getBoundingClientRect().width)+'x'+e.offsetHeight}));e=T('<div style=\"position:relative;zoom:2;width:100px;height:"
    "40px\"><div id=t style=\"position:absolute;left:10px;top:5px;right:20%;transform:translate(3px,4px);transform-origin:0"
    " 0;border-radius:5px 10%;box-shadow:1px 2px 3px red\">a</div></div>');q('p0',R(e)+' '+O(e)+' '+S(e,'left right width t"
    "ransform transform-origin border-top-left-radius box-shadow'));e=T('<div id=t style=\"zoom:2;width:50px;height:20px;ov"
    "erflow:hidden\"><div id=x style=\"width:80px;height:60px\"></div></div>');e.scrollTop=10;e.scrollLeft=7;q('s0',O(e)+' "
    "'+e.scrollTop+','+e.scrollLeft+' '+R(x)+' '+x.offsetTop);e=T('<div style=\"zoom:2;display:flex;gap:5px;width:100px\"><"
    "i style=\"width:10px\"></i><i id=t style=\"flex:1\">a</i></div>');q('l0',R(e)+' '+S(e,'width'));e=T('<div id=t style="
    "\"zoom:2;display:grid;grid-template-columns:20px 1fr;width:100px;column-gap:4px\"><i></i><i id=x>a</i></div>');q('l1',"
    "R(x)+' '+S(e,'grid-template-columns column-gap'));e=T('<div id=t style=\"zoom:2;width:calc(10px + 50%);min-width:30px;"
    "max-width:900px;filter:blur(2px);clip-path:inset(1px 2px);background-size:10px 5px;background-position:3px 4px\">a</di"
    "v>');q('l2',R(e)+' '+S(e,'width min-width filter clip-path background-size background-position'));e=T('<div id=t style"
    "=\"zoom:2\">a<span id=x>bc</span></div>');var g=document.createRange();g.selectNodeContents(x);q('t0',R(g)+' '+R(x)+' "
    "'+[x.offsetLeft,x.offsetWidth]);e=T('<div id=t style=\"width:100px;transition:none\"></div>');e.animate({zoom:[1,3]},{"
    "duration:100}).currentTime=50;q('a0',S(e,'zoom width')+' '+R(e));h.innerHTML='<div style=\"zoom:2\"><b id=a style=\"di"
    "splay:none;zoom:3\"></b><i id=b style=\"display:contents;zoom:3\">x</i><u id=c style=\"zoom:3\"></u><svg id=s width=50"
    " height=40 style=\"display:block\"><g><rect id=x width=10 height=10 style=\"stroke-width:2px;font-size:20px;zoom:3\"/>"
    "</g></svg><div id=m style=\"width:50px;height:50px;padding:5px;border:1px solid\"></div></div>';var I=function(k){retu"
    "rn document.getElementById(k)};q('c0',['a','b','c','s','x','m'].map(function(k){return I(k).currentCSSZoom}).join()+' "
    "'+document.documentElement.currentCSSZoom+' '+document.createElement('p').currentCSSZoom+' '+R(I('s'))+' '+S(I('x'),'s"
    "troke-width font-size width')+' '+S(I('s'),'width height'));new ResizeObserver(function(l){var e=l[0];q('o0',[e.conten"
    "tRect.x,e.contentRect.width,e.borderBoxSize[0].inlineSize,e.devicePixelContentBoxSize[0].inlineSize,e.contentBoxSize[0"
    "].inlineSize].join())}).observe(I('m'));</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
