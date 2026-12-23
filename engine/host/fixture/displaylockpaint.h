/* css-contain-2 §4's skipped contents as they are painted: text, a positioned box, an svg, a table cell and an outline in them are not, and
 * the element's own background, border and outline are. Pixels of the page's last frame, Chrome 159.0.8154.112's.
 * One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines
 * before including it. */
#ifndef ENGINE_HOST_FIXTURE_DISPLAYLOCKPAINT_H
#define ENGINE_HOST_FIXTURE_DISPLAYLOCKPAINT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_DISPLAYLOCKPAINT[] =
    "<!doctype html><html><head><style>html{background:#fff!important}body{margin:0;font:20px/20px \"DejaVu Sans Mono\";color:#000}.p"
    "{position:absolute}.r{background:#f00}</style></head><body><div class=p style=\"left:0;top:0;content-visibility:hidden"
    ";width:60px;height:60px;background:#00f\"><div class=r style=\"width:40px;height:30px\">&#9608;&#9608;</div><div class"
    "=\"p r\" style=\"left:30px;top:30px;width:20px;height:20px;z-index:3\"></div></div><div class=p style=\"left:100px;top"
    ":0;content-visibility:hidden;width:60px;height:60px;border:5px solid #0f0\">&#9608;<svg width=40 height=40><rect width"
    "=40 height=40 fill=red /></svg></div><svg class=p style=\"left:200px;top:0;content-visibility:hidden;background:#0ff\""
    " width=40 height=40><rect width=40 height=40 fill=red /></svg><div class=p style=\"left:300px;top:0;content-visibility"
    ":auto;width:60px;height:60px;background:#00f\"><div style=\"width:90px;height:30px;background:#ff0\"></div></div><div "
    "class=p style=\"left:400px;top:0;content-visibility:auto;contain-intrinsic-size:40px 200px;background:#00f\"><div styl"
    "e=\"width:30px;height:30px;background:#ff0\"></div></div><div class=p style=\"left:500px;top:0;width:60px\"><div hidde"
    "n=until-found style=\"background:#0f0;padding:10px\">&#9608;</div><div style=\"height:10px;background:#00f\"></div></d"
    "iv><table class=p style=\"left:600px;top:0;border-spacing:0\"><tr><td style=\"content-visibility:hidden;width:40px;hei"
    "ght:40px;padding:0;background:#f0f\">&#9608;<td style=\"padding:0;background:#0f0\">&#9608;</table><div class=p style="
    "\"left:700px;top:0\"><div style=\"content-visibility:hidden;outline:4px solid #00f;width:40px;height:40px;margin:10px"
    "\"><p style=\"margin:0;outline:4px solid red;height:20px\"></div></div>"
    "<script>"
    "var P={h:[[10,10],[35,35],[55,55]],b:[[102,2],[110,10],[140,40]],s:[[10,10].map(function(v,i){return i?v:210})],a:[[31"
    "0,10],[355,10],[370,10],[310,50]],i:[[410,10],[435,10],[410,40],[410,150]],u:[[505,5],[515,15],[505,25],[505,35]],t:[["
    "610,10],[645,10]],o:[[708,12],[720,20],[752,30],[758,30]]};onload=function(){requestAnimationFrame(function(){requestA"
    "nimationFrame(function(){setTimeout(function(){for(var k in P)fetch('/api/dlockpaint/'+k+'?v='+encodeURIComponent(P[k]"
    ".map(function(p){return paintedFramePixel(p[0],p[1])}).join(' ')))},0)})})};"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
