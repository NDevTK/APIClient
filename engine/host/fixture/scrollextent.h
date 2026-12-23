/* css-overflow-3 §3.3 "Calculating the Scrollable Overflow Area" in Chrome 159.0.8154.112: scrollWidth, scrollHeight and the padding
 * box of padded scroll containers, and of boxes with visible and clipped overflow, over blocks, floats, positioned and
 * relatively moved boxes, lines, flex and grid items, tables, margins and transforms (r); and scrollTop where the end and a
 * position fall between pixels (w); and a box's client rectangle and what is hit where transforms stand between it and what
 * scrolls it (t).
 * One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines
 * before including it. */
#ifndef ENGINE_HOST_FIXTURE_SCROLLEXTENT_H
#define ENGINE_HOST_FIXTURE_SCROLLEXTENT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_SCROLLEXTENT[] =
    "<!doctype html><html><head><style>body{margin:0;font:10px/10px \"DejaVu Sans Mono\"}.s{width:100px;height:100px;overfl"
    "ow:hidden;position:relative;padding:5px 7px 11px 13px;border:1px solid}.b{width:130px;height:150px}</style></head><bod"
    "y>"
    "<script>"
    "var b=function(s,h){return '<div class=b style=\"'+(s||'')+'\">'+(h||'')+'</div>'},s=function(h,t){return '<div class="
    "s style=\"'+(t||'')+'\">'+h+'</div>'},T=[s(b()),s(b('width:90px;height:90px')),s(b('width:105px;height:108px')),s(b('m"
    "argin:3px 5px 9px')),s(b('margin:0 -20px -30px 0')),s(b('position:absolute')),s(b('position:absolute;left:0;top:0')+b("
    "'width:50px;height:120px')),s(b('float:left')),s(b('position:relative;left:10px;top:20px')),s(b('position:relative;lef"
    "t:-10px;top:-20px')),s('<span style=\"white-space:pre\">aaaaaaaaaaaaaaaaaaaaaaaaaaaa<br>b<br>b<br>b<br>b<br>b<br>b<br>"
    "b<br>b<br>b<br>b<br>b<br>b</span>'),s('<div>'+b()+'</div>'),s('<div style=\"height:20px\">'+b()+'</div>'),s(b('','')+'"
    "<div style=\"height:0;margin-bottom:20px\"></div>'),s(b(),'display:flex'),s(b('flex:none;margin:4px'),'display:flex;fl"
    "ex-direction:column'),s(b(),'display:grid'),s(b('margin:4px'),'display:grid;grid:200px/30px'),s(b(),'display:grid;grid"
    ":40px/30px'),s(b(),'direction:rtl'),s(b('transform:scale(2);transform-origin:0 0')),s(b('width:60px;height:60px;transf"
    "orm:rotate(45deg) scale(2)')),s(b('transform:translate(20px,-90px)')),s(b('transform:translate(-150px,-190px)')),s('<d"
    "iv style=\"transform:scale(.5);transform-origin:0 0\">'+b('width:300px;height:400px')+'</div>'),s('<div style=\"transf"
    "orm:rotate(90deg);transform-origin:0 0;width:20px;height:20px\">'+b()+'</div>'),s('<table><tr><td>'+b()+'</table>'),s("
    "b('display:inline-block;margin:6px')),s('<div style=\"overflow:hidden;width:120px;height:130px\">'+b('width:500px')+'<"
    "/div>'),s(b('height:0')),s('<div style=\"height:120px\"></div>'),s('x'+b()+'x<div style=\"position:absolute;left:0;top"
    ":172px;width:1px;height:1px\"></div>'),s('<img style=\"width:140px;height:150px;vertical-align:top\">'),s(b(),'padding"
    ":10%'),s(b('height:90px;margin-top:20px')),s(b('height:90px;margin-top:20px')+b('height:5px;margin:15px 0'),'overflow:"
    "visible'),s(b(),'overflow:clip'),s(b(),'overflow:visible'),s('<div style=\"transform:rotate(45deg);width:80px;height:8"
    "0px;margin:20px 30px\"></div>'),s('<div style=\"transform:perspective(100px) rotateY(40deg);width:120px;height:130px\""
    "></div>'),s('<div><p style=\"margin:0 9px 20px;height:150px\"></p></div>'),s('<div style=\"padding:1px 0\"><p style=\""
    "margin:0 -40px 20px 0;height:150px\"></p></div>'),s(b('position:absolute;margin:0 20px 30px 0')),s('<div>'+b('margin:0"
    " 20px 30px 0')+'</div>','overflow:visible'),s(b('margin-right:20px;flex:none')+b('width:10px;flex:none;margin-right:5p"
    "x'),'display:flex'),s(b('width:30px;height:30px')+b('width:30px;height:30px'),'display:grid;grid:80px 80px/90px 70px;g"
    "ap:10px'),s(b('width:300px;height:30px'),'display:grid;grid:80px 80px/90px 70px;place-items:end'),s(b('float:right;mar"
    "gin:4px')+b('float:left;width:20px;height:170px;margin-bottom:8px')),s('<div style=\"display:contents\">'+b('margin-ri"
    "ght:9px')+'</div>'),s('<span style=\"position:relative;left:80px;top:140px\">abcdefgh</span>'),s('<div style=\"margin-"
    "right:-60px;height:10px\"></div>'),s('<span style=\"padding-right:80px;margin-right:9px;white-space:nowrap\">abc</span"
    ">'),s(b('margin-bottom:-160px')),s(b('width:200%;height:150%')),s('<p style=\"margin:120px 0\"></p>'),s('<div style=\""
    "overflow:auto;width:130px;height:50px;margin:50px 6px 60px\"><div style=\"width:900px;height:900px\"></div></div>'),s("
    "'<div style=\"transform:translate(9px,9px)\"><div style=\"transform:scale(2);width:60px;height:60px;transform-origin:0"
    " 0\"></div></div>'),s('<div style=\"position:relative;left:50px;top:50px\">'+b()+'</div>'),s(b('width:150%;box-sizing:"
    "border-box;border:1px solid')+'<br>'),s('<div style=\"width:40px;line-height:20px\">abcdefghijklmnopqrstuvw</div>'),s("
    "'<textarea style=\"width:130px;height:140px;margin:3px;display:block\"></textarea>'),s(b('margin:0 20px 30px 0;flex:no"
    "ne'),'display:flex;overflow:visible'),s('<div style=\"display:flex\">'+b('margin:0 20px 30px 0;flex:none')+'</div>'),s"
    "('<div style=\"display:grid\">'+b('margin:0 20px 30px 0')+'</div>','overflow:visible'),s('<div style=\"display:inline-"
    "flex;height:20px\">'+b('margin:0 20px 30px 0')+'</div>'),s(b('float:left;margin:0 20px 30px 0'),'overflow:visible'),s("
    "'<div style=\"transform:scale(2);transform-origin:0 0;width:30px;height:20px;white-space:nowrap\">abcdefghijkl<br>b<br"
    ">c<br>d<br>e<br>f</div>'),s('<div style=\"transform:rotate(30deg);width:60px;height:60px\"><div style=\"overflow:hidde"
    "n;width:90px;height:90px\">'+b()+'</div>a</div>'),s('<table style=\"margin:5px\"><caption style=\"margin:9px\">xx</cap"
    "tion><tr><td>'+b()+'</table>'),s(b('position:absolute;transform:translate(50%,50%)'))];var D=document.createElement('d"
    "iv');document.body.appendChild(D);T.forEach(function(h,i){D.innerHTML=h;var e=D.firstChild;fetch('/api/sce/r'+i+'?v='+"
    "e.scrollWidth+','+e.scrollHeight+','+e.clientWidth+','+e.clientHeight)});D.innerHTML=s(b('width:300px;height:300.3px')"
    ",'padding:0;border:0');var a=D.firstChild,o='';[[300,100.4],[300.3,100],[300.6,100],[300.5,100.5],[300,99.7],[300.4,10"
    "0.4],[301,100.6]].forEach(function(p){a.firstChild.style.height=p[0]+'px';a.style.height=p[1]+'px';a.scrollTop=9999;o+"
    "=a.scrollTop+' '});[10.2,10.5,10.7,.4,1.5].forEach(function(v){a.scrollTop=v;o+=a.scrollTop+' '});fetch('/api/sce/w?v="
    "'+encodeURIComponent(o));o='';['scale(2)','rotate(90deg)','scale(1.5) rotate(-30deg)','perspective(200px) rotateX(20de"
    "g)','translate(9px,4px)'].forEach(function(t){D.innerHTML=s('<div style=\"transform:'+t+';transform-origin:10px 0;widt"
    "h:90px;height:200px\"><div class=s id=i style=\"width:60px;height:70px\"><p id=p style=\"margin:20px;width:30px;height"
    ":20px\"></p>'+b()+'</div></div>'+b('height:900px;width:900px'));D.firstChild.scrollTop=30;D.firstChild.scrollLeft=12;i"
    ".scrollTop=8;i.scrollLeft=5;var r=p.getBoundingClientRect();o+=[r.left,r.top,r.width,r.height].map(function(v){return "
    "v.toFixed(1)})+','+[[40,20],[30,60],[80,10]].map(function(q){var e=document.elementFromPoint(q[0],q[1]);return e.id||e"
    ".className||e.nodeName})+' '});fetch('/api/sce/t?v='+encodeURIComponent(o));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
