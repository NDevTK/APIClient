/* Where SVG elements are shown (`svgclientrects`): CSSOM View §6's getClientRects() step 2 over SVG 2 §8.10 "Bounding boxes",
 * for shapes, groups, text, images, use elements, nested svgs and what is not rendered, under transforms, a viewBox, a zoom, the
 * box of the outermost svg and transforms around it. Chrome 159.0.8154.112's values, to a tenth of a pixel.
 * One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines
 * before including it. */
#ifndef ENGINE_HOST_FIXTURE_SVGCLIENTRECTS_H
#define ENGINE_HOST_FIXTURE_SVGCLIENTRECTS_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_SVGCLIENTRECTS[] =
    "<!doctype html><html><head><style>body{margin:0;font:16px/1 \"DejaVu Sans\"}svg{display:block}</style></head><body><di"
    "v id=h></div>"
    "<script>"
    "var N=0,R=function(e){var r=e.getBoundingClientRect(),n=e.getClientRects().length;return [r.x,r.y,r.width,r.height].ma"
    "p(function(v){return Math.round(v*10)/10}).join()+(n==1?'':' #'+n)},T=function(k,s,w,o){h.innerHTML='<div style=\"'+(o"
    "||'')+'\">'+(s.slice(0,4)=='<svg'?s:'<svg id=s '+(w||'width=200 height=100')+'>'+s+'</svg>')+'</div>';fetch('/api/svgb"
    "/'+k+'?v='+encodeURIComponent([].map.call(h.querySelectorAll('.t'),R).join(' ')))};T('rect','<rect class=t x=10 y=20 w"
    "idth=30 height=40 />');T('stroke','<rect class=t x=10 y=20 width=30 height=40 stroke=red stroke-width=8 />');T('circle"
    "','<circle class=t cx=50 cy=40 r=20 /><ellipse class=t cx=50 cy=40 rx=20 ry=10 />');T('line','<line class=t x1=10 y1=2"
    "0 x2=60 y2=25 stroke=red stroke-width=6 /><polyline class=t points=\"1,2 30,40 5,50\" /><polygon class=t points=\"1,2 "
    "30,40 5,50\"/>');T('path','<path class=t d=\"M10 10C20 -30 60 90 80 20\"/><path class=t d=\"M10 10h5m30 40h9\"/><path "
    "class=t d=\"\"/><path class=t d=\"M7 8\"/>');T('zero','<rect class=t x=10 y=20 width=0 height=40 /><rect class=t x=10 "
    "y=20 /><circle class=t cx=5 cy=6 r=0 /><ellipse class=t cx=5 cy=6 rx=4 />');T('turn','<rect class=t x=10 y=20 width=30"
    " height=40 transform=\"rotate(45 25 40)\"/><rect class=t x=10 y=20 width=30 height=40 transform=\"scale(2,.5) skewX(20"
    ")\"/>');T('css','<rect class=t x=10 y=20 width=30 height=40 style=\"transform:translate(50%,10px) rotate(90deg);transf"
    "orm-origin:center;transform-box:fill-box\"/>');T('group','<g class=t transform=\"translate(5 6)\"><rect class=t width="
    "10 height=10 /><g transform=\"rotate(45)\"><rect class=t x=20 width=10 height=10 /></g></g>');T('groupskip','<g class="
    "t><rect x=50 y=50 width=0 height=0 /><rect x=30 y=30 width=9 height=9 style=\"display:none\"/><rect x=10 y=10 width=9 "
    "height=9 visibility=hidden /><defs><rect x=90 y=9 width=9 height=9 /></defs></g>');T('groupempty','<g class=t></g><g c"
    "lass=t transform=\"translate(9 8)\"></g><a class=t><circle class=t r=3 cx=9 cy=9 /></a>');T('viewbox','<rect class=t x"
    "=10 y=20 width=30 height=40 /><rect class=t x=\"10%\" y=\"10%\" width=\"50%\" height=\"50%\"/>','width=200 height=100 "
    "viewBox=\"0 0 50 50\"');T('slice','<rect class=t x=10 y=20 width=30 height=40 />','width=200 height=100 viewBox=\"5 5 "
    "50 50\" preserveAspectRatio=\"xMaxYMin slice\"');T('none','<rect class=t x=10 y=20 width=30 height=40 />','width=200 h"
    "eight=100 viewBox=\"5 5 50 50\" preserveAspectRatio=\"none\"');T('nested','<g><svg class=t x=10 y=5 width=100 height=5"
    "0 viewBox=\"0 0 10 10\"><rect class=t x=1 y=2 width=30 height=4 /></svg><svg class=t x=3 y=4 width=20 height=10><rect "
    "class=t x=\"10%\" width=\"150%\" height=4 /></svg><svg class=t x=3 y=4 width=20 height=10 viewBox=\"2 0 10 10\" style="
    "\"transform:scale(2)\"></svg><svg class=t><rect x=9 width=3 height=3 /></svg></g>');T('use','<defs><rect id=a class=t "
    "width=10 height=8 x=1 /><symbol id=b viewBox=\"0 0 10 10\"><rect class=t width=5 height=5 /></symbol></defs><use class"
    "=t href=\"#a\" x=20 y=30 /><use class=t href=\"#b\" x=20 y=30 width=40 height=40 /><use class=t href=\"#none\"/>');T('"
    "usegroup','<defs><g id=a><rect width=10 height=8 x=1 /></g></defs><g class=t><use class=t href=\"#a\" x=20 y=30 transf"
    "orm=\"scale(2)\"/></g>');T('hidden','<defs class=t><rect class=t width=10 height=8 /></defs><clipPath class=t id=c><re"
    "ct class=t width=9 height=9 /></clipPath><linearGradient class=t id=l><stop class=t /></linearGradient><mask class=t><"
    "rect class=t width=9 height=9 /></mask><marker class=t></marker><title class=t>x</title><symbol class=t><rect class=t "
    "width=9 height=9 /></symbol>');T('clip','<clipPath id=c><rect width=9 height=9 /></clipPath><g class=t clip-path=\"url"
    "(#c)\"><rect class=t width=90 height=50 /></g>');T('text','<text class=t x=10 y=50 font-size=20>ab<tspan class=t x=70 "
    "dy=5>cd</tspan></text><text class=t x=100 y=30 text-anchor=middle font-size=10>abc</text><text class=t x=9 y=9></text>"
    "');T('textg','<g class=t transform=\"translate(10 0) scale(2)\"><text x=10 y=30 font-size=20>ab</text><rect x=5 y=20 w"
    "idth=2 height=2 /></g>');T('image','<image class=t x=10 y=20 width=30 height=40 /><g class=t><image x=10 y=20 width=30"
    " height=40 /></g>');T('foreign','<g class=t><foreignObject class=t x=10 y=20 width=30 height=40></foreignObject></g>')"
    ";T('switch','<switch class=t><rect class=t requiredExtensions=\"x\" width=10 height=10 /><rect class=t width=20 height"
    "=20 /><rect class=t width=30 height=30 /></switch>');T('unknown','<foo class=t><rect class=t width=9 height=9 /></foo>"
    "');T('padded','<rect class=t x=10 y=20 width=30 height=40 />','width=200 height=100 style=\"padding:5px 7px;border:3px"
    " solid;margin:2px\"');T('outer','<rect class=t x=10 y=20 width=30 height=40 />','','transform:rotate(90deg);transform-"
    "origin:0 0;margin-left:100px');T('outerturn','<rect class=t x=10 y=20 width=30 height=40 transform=\"rotate(45)\"/>','"
    "','transform:rotate(-45deg);transform-origin:0 0;margin-left:100px');T('scrolled','<rect class=t x=10 y=20 width=30 he"
    "ight=40 />','','width:50px;height:50px;overflow:scroll');T('zoomed','<rect class=t x=10 y=20 width=30 height=40 /><g c"
    "lass=t><circle r=5 /></g>','','zoom:2');T('zoomview','<rect class=t x=10 y=20 width=30 height=40 />','width=200 height"
    "=100 viewBox=\"0 0 50 50\"','zoom:2');T('none1','<rect class=t x=10 y=20 width=30 height=40 /><g class=t></g>','width="
    "0 height=0');T('hiddenroot','<rect class=t x=10 y=20 width=30 height=40 />','width=20 height=20 style=\"display:none\""
    "');T('off','<rect class=t x=10 y=20 width=30 height=40 display=none />');T('html','<svg id=s width=60 height=60 class="
    "t></svg>');fetch('/api/svgb/new?v='+encodeURIComponent((function(){var e=document.createElementNS('http://www.w3.org/2"
    "000/svg','rect');e.setAttribute('width',5);e.setAttribute('height',5);return R(e)})()));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
