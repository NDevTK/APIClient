/* `::-webkit-scrollbar` (`webkitscrollbar`), which no specification states: the room Blink's CustomScrollbarTheme and
 * LayoutCustomScrollbarPart give bars of a page's own size, by the box's offset, client and scroll sizes, its used width and height
 * and its children's rectangles, in order the flow, percentages, limits, the properties that make no difference, the standard
 * ones that take the bars back, and the state pseudo-classes (r); the window's (w); the pseudo-elements' computed styles (g);
 * their support (s); and which images of a scroll container's parts are fetched (button, thumb, corner). Chrome 159.0.8154.112's
 * answers. One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines
 * before including it. */
#ifndef ENGINE_HOST_FIXTURE_WEBKITSCROLLBAR_H
#define ENGINE_HOST_FIXTURE_WEBKITSCROLLBAR_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_WEBKITSCROLLBAR[] =
    "<!doctype html><html><head><style>body{margin:0;font:10px/10px \"DejaVu Sans Mono\"}.s{width:100px;height:80px;overflo"
    "w:auto;position:relative}.h{height:200px}.w{width:150px;height:10px}.r{position:absolute;right:0;bottom:0;width:7px;he"
    "ight:9px}p{margin:0}</style><style id=Y></style></head><body>"
    "<script>"
    "var h='<p class=h></p>',w='<p class=w></p>',r='<b class=r></b>',s=function(c,t){return '<div class=s style=\"'+(t||'')"
    "+'\">'+c+'</div>'},X='.s::-webkit-scrollbar',T=[[X+'{width:8px;height:6px}'],[X+'{}'],[X+'{color:red}'],[X+'{backgroun"
    "d:red}'],[X+'{display:none}'],[X+'{width:0;height:0}'],[X+'{width:8px}'],[X+'{height:6px}'],[X+'{width:2em;height:50%}"
    "'],[X+'{width:auto}'],[X+'{width:10%}'],[X+'{width:7.6px;height:5.5px}'],[X+'{width:8px;min-width:12px;max-height:3px;"
    "height:9px}'],[X+'{width:8px;border:2px solid;padding:3px;margin:2px}'],[X+'-thumb{background:red}'],[X+'{width:8px;vi"
    "sibility:hidden}'],[X+'{width:min-content}'],[X+'{width:calc(4px + 1%)}'],[X+'{width:8px;height:6px}','scrollbar-width"
    ":thin'],[X+'{width:8px;height:6px}','scrollbar-width:auto'],[X+'{width:8px;height:6px}','scrollbar-color:red blue'],[X"
    "+'{display:none}','scrollbar-width:thin'],[X+'{width:8px;height:6px}','scrollbar-gutter:stable both-edges'],[X+'{width"
    ":8px;height:6px}','direction:rtl'],[X+'{width:8px;height:6px}','overflow:hidden'],[X+'{width:8px;height:6px}','overflo"
    "w:scroll'],[X+':vertical{width:8px}'],[X+':horizontal{height:4px;width:30px}'],['::-webkit-scrollbar{width:4px}'],['*:"
    ":-webkit-scrollbar{width:4px;height:4px}'],[X+':hover{width:8px}'],[X+'{width:-1px}'],[X+'{width:120px}'],[X+'{width:8"
    "px;box-sizing:border-box}'],[X+'{width:8px;display:inline}'],[X+'{width:8px!important;width:3px}'],['.s::-webkit-scrol"
    "lbar:window-inactive{width:3px}'],['.s::-webkit-scrollbar-button{width:20px;height:22px}'],[X+'{width:8px}.s{--a:3px}'"
    "+X+'{width:var(--a)}'],['.s:hover::-webkit-scrollbar{width:3px}'],['.s::-webkit-scrollbar{width:3px}','width:auto;disp"
    "lay:inline-block;height:50px']];var D=document.createElement('div');D.style.cssText='width:300px;height:300px;position"
    ":relative';document.body.appendChild(D);var Q=function(e){var c=getComputedStyle(e);return [e.offsetWidth,e.offsetHeig"
    "ht,e.clientWidth,e.clientHeight,e.clientLeft,e.scrollWidth,e.scrollHeight,c.width,c.height]+''},P=function(e){var b=e."
    "getBoundingClientRect(),d=D.getBoundingClientRect();return [b.left-d.left,b.top-d.top,b.width,b.height].map(function(v"
    "){return +v.toFixed(1)})+''};T.forEach(function(t,i){Y.textContent=t[0];D.innerHTML=s(h+w+r,t[1]);fetch('/api/wk/r'+i+"
    "'?v='+encodeURIComponent([].map.call(D.querySelectorAll('.s'),function(e){return Q(e)+' '+[].map.call(e.children,P).jo"
    "in(' ')}).join('|')))});D.innerHTML='<p id=f style=\"position:fixed;right:0;bottom:0;width:9px;height:9px\"></p><p id="
    "c style=\"height:5px\"></p>';D.style.cssText='position:static;height:3000px;width:2000px';var R=document.documentEleme"
    "nt,W=function(){return [innerWidth,R.clientWidth,R.clientHeight,R.offsetWidth,R.scrollWidth,document.body.clientWidth,"
    "visualViewport.width]+' '+P(f)+' '+P(c)},o='',V=function(y,a,b){Y.textContent=y;R.style.cssText=a||'';document.body.st"
    "yle.cssText=b||'';o+=(o?'|':'')+W()};var P=function(e){var b=e.getBoundingClientRect();return [b.left,b.top,b.width,b."
    "height].map(function(v){return +v.toFixed(1)})+''};V('::-webkit-scrollbar{width:8px;height:6px}');V('html::-webkit-scr"
    "ollbar{width:8px;height:6px}');V('body::-webkit-scrollbar{width:8px;height:6px}');V('body::-webkit-scrollbar{width:8px"
    ";height:6px}html::-webkit-scrollbar{width:3px;height:3px}');V('html::-webkit-scrollbar{display:none}');V('body::-webki"
    "t-scrollbar{display:none}');V('body::-webkit-scrollbar{width:5px}','','overflow:auto');V('body::-webkit-scrollbar{widt"
    "h:5px}','overflow:auto');V('html::-webkit-scrollbar{width:5px}','scrollbar-width:thin');V('body::-webkit-scrollbar{wid"
    "th:5px}','scrollbar-width:thin');V('body::-webkit-scrollbar{width:5px}','','scrollbar-width:thin');V('html::-webkit-sc"
    "rollbar{width:5px}','overflow-y:scroll');V('html::-webkit-scrollbar{width:0}');fetch('/api/wk/w?v='+encodeURIComponent"
    "(o));Y.textContent='.s::-webkit-scrollbar{width:8px;color:red}.s::-webkit-scrollbar-thumb{background:red}';D.innerHTML"
    "=s(h+w);var e=D.firstChild;o=['::-webkit-scrollbar','::-webkit-scrollbar-thumb','::-webkit-scrollbar-track'].map(funct"
    "ion(p){var c=getComputedStyle(e,p);return [c.width,c.color,c.backgroundColor,c.display]+''}).join('|');fetch('/api/wk/"
    "g?v='+encodeURIComponent(o));fetch('/api/wk/s?v='+encodeURIComponent(['::-webkit-scrollbar','::-webkit-scrollbar-thumb"
    ":hover','::-webkit-scrollbar-button:start:decrement','::-webkit-scrollbar-track-piece','::-webkit-scrollbar-corner',':"
    ":-webkit-resizer','::-webkit-scrollbar:horizontal','::-webkit-scrollbar-thumb:nope','::-webkit-scrollbar-nope'].map(fu"
    "nction(p){return CSS.supports('selector('+p+')')})));Y.textContent='.s::-webkit-scrollbar{width:9px;height:9px}.s::-web"
    "kit-scrollbar-button{height:9px;width:9px;background:url(/api/wk/button?v=1)}.s::-webkit-scrollbar-thumb:vertical{back"
    "ground-image:url(/api/wk/thumb?v=1)}.s::-webkit-scrollbar-corner{background:url(/api/wk/corner?v=1)}p::-webkit-scrollb"
    "ar{background:url(/api/wk/none?v=1)}.s::-webkit-scrollbar-thumb:hover{background-image:url(/api/wk/hover?v=1)}';D.inne"
    "rHTML=s(h+w);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
