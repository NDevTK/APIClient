/* The gutters `scrollbar-gutter` keeps (`scrollbargutter`): css-overflow-3 §5.2 "Reserving space for the scrollbar: the
 * scrollbar-gutter property" on scroll containers of every overflow, direction, bar width and sizing (r, the box's client
 * and scrolling areas, its resolved sizes and the boxes in it), on the root for the window in sixteen states (w, the in-flow,
 * absolutely positioned, fixed and viewport-sized boxes, the edges it scrolls to and what its gutters are over), and what it
 * parses and computes to (p). Chrome 159.0.8154.112's answers. One of test_forced.c's exploring documents (its TF_DOCS table). It
 * ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_SCROLLBARGUTTER_H
#define ENGINE_HOST_FIXTURE_SCROLLBARGUTTER_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_SCROLLBARGUTTER[] =
    "<!doctype html><html><head><style>body{margin:0;font:10px/10px \"DejaVu Sans Mono\"}.s{width:100px;height:80px;overf"
    "low:auto;position:relative}.h{height:200px}.w{width:150px;height:10px}.r{position:absolute;right:0;bottom:0;width:7p"
    "x;height:9px}.l{position:absolute;left:0;top:0;width:3px;height:2px}p{margin:0}.a{width:9px;height:9px;position:abso"
    "lute}</style></head><body><script>var h='<p class=h></p>',w='<p class=w></p>',r='<b class=r></b><b class=l></b>',S='"
    "scrollbar-gutter:stable;',B='scrollbar-gutter:stable both-edges;',s=function(c,t){return '<div class=s style=\"'+(t|"
    "|'')+'\">'+c+'</div>'},T=[s('x'+r,S),s(h+r,S),s('x'+r,B),s(h+r,B),s(h+w+r,B),s(w+r,B+'overflow:auto hidden'),s('x',S"
    "+'overflow:hidden'),s(h+r,B+'overflow:hidden'),s('x',B+'overflow:clip'),s('x',S+'overflow:visible'),s('x'+r,S+'direc"
    "tion:rtl'),s(h+w+r,B+'direction:rtl'),s('x',S+'scrollbar-width:thin'),s('x',B+'scrollbar-width:none'),s('<p style=\""
    "width:60px;height:20px\"></p>',S+'width:max-content'),s('<p style=\"width:60px;height:20px\"></p>',B+'display:inline"
    "-block;width:auto'),s('<p style=\"width:60px;height:200px\"></p>',B+'float:left;width:auto'),s(w,B+'box-sizing:borde"
    "r-box;padding:2px 5px;border:3px solid;height:auto'),'<div style=\"width:200px;display:flex\">'+s(h,B+'flex:1')+s('b"
    "',S+'width:auto;height:auto')+'</div>',s('<p style=\"flex:1\"></p><p style=\"flex:1;height:9px\"></p>',B+'display:fl"
    "ex'),s('<p style=\"height:9px\"></p><p style=\"height:200px\"></p>',S+'display:grid;grid:auto/1fr 1fr'),s('x',B+'wid"
    "th:20px;height:9px'),s('x',S+'width:9px'),s('<p style=\"position:sticky;top:3px;height:4px\"></p>'+h,B),'<textarea c"
    "lass=s style=\"'+B+'width:80px;height:30px;padding:0;border:0\">a</textarea>',s(s('x',B+'width:auto;height:20px'),B)"
    ",s('<p style=\"width:100%;padding:0 5px;height:10px\"></p>',B),s('x','scrollbar-gutter:both-edges'),s('x','scrollbar"
    "-gutter:both-edges stable'),s('x',S+'scrollbar-gutter:stable stable'),s('x',S+'scrollbar-gutter:force')];var D=docum"
    "ent.createElement('div');D.style.cssText='width:300px;height:300px;position:relative';document.body.appendChild(D);v"
    "ar Q=function(e){var c=getComputedStyle(e);return [e.offsetWidth,e.offsetHeight,e.clientWidth,e.clientHeight,e.clien"
    "tLeft,e.scrollWidth,e.scrollHeight,c.width,c.height,c.scrollbarGutter]+''},P=function(e){var b=e.getBoundingClientRe"
    "ct(),d=D.getBoundingClientRect();return [b.left-d.left,b.top-d.top,b.width,b.height].map(function(v){return +v.toFix"
    "ed(1)})+''};T.forEach(function(t,i){if(i==11||i==21||i==22)return;D.innerHTML=t;fetch('/api/sg/r'+i+'?v='+encodeURIC"
    "omponent([].map.call(D.querySelectorAll('.s'),function(e){return Q(e)+' '+[].map.call(e.children,P).join(' ')}).join"
    "('|')))});D.remove();document.body.insertAdjacentHTML('beforeend','<p id=c style=\"height:5px\"></p><p id=a class=a "
    "style=\"right:0;top:0\"></p><p id=q class=a style=\"left:0;bottom:0\"></p><p id=k class=a></p><p id=f class=a style="
    "\"position:fixed;right:0;top:0\"></p><p id=g class=a style=\"position:fixed;left:0;top:0\"></p><p id=j class=a style"
    "=\"position:fixed;width:50%\"></p><p id=v style=\"width:50vw;height:3px\"></p><p id=z style=\"width:2000px;height:2p"
    "x\"></p>');var R=document.documentElement,M=function(e){var b=e.getBoundingClientRect();return [b.left,b.top,b.width"
    ",b.height].map(function(v){return +v.toFixed(1)})+''};[['',''],[S,''],[B,''],[B,'height:3000px'],[B+'direction:rtl',"
    "''],[B+'direction:rtl','height:3000px'],[S+'direction:rtl',''],[B+'position:relative;width:500px',''],[B+'overflow:h"
    "idden',''],[B+'overflow:clip',''],['',B],['',B+'overflow:auto'],[B+'scrollbar-width:thin',''],[B+'scrollbar-width:no"
    "ne',''],[S+'overflow-y:scroll',''],[S,'overflow:scroll']].forEach(function(v,i){R.style.cssText=v[0];document.body.s"
    "tyle.cssText=v[1];var o=[c,a,q,k,f,g,j,window.v,R,document.body].map(M).join(' ');scrollTo(9999,0);o+=' '+scrollX+' "
    "'+M(c);scrollTo(-9999,0);o+=' '+scrollX+' '+R.scrollWidth+' '+R.clientWidth+' '+R.offsetWidth+' '+visualViewport.wid"
    "th+' '+(document.elementFromPoint(3,3)||{}).nodeName+' '+(document.elementFromPoint(1270,300)||{}).nodeName;scrollTo"
    "(0,0);fetch('/api/sg/w'+i+'?v='+encodeURIComponent(o))});document.body.insertBefore(D,document.body.firstChild);R.st"
    "yle.cssText=document.body.style.cssText='';D.innerHTML=s('x',B);var e=D.firstChild,y=e.style;o=[getComputedStyle(e)."
    "scrollbarGutter,CSS.supports('scrollbar-gutter','stable both-edges')];['auto','stable','both-edges stable','stable  "
    "both-edges','both-edges','none','auto stable','inherit'].forEach(function(v){y.scrollbarGutter='';y.scrollbarGutter="
    "v;o.push(y.scrollbarGutter+'='+getComputedStyle(e).scrollbarGutter)});fetch('/api/sg/p?v='+encodeURIComponent(o));</"
    "script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
